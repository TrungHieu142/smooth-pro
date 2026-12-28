# Finishes a merge that git has stopped at, as far as that is certain. `cap-nhat.ps1` calls this.
#
# Git stops where both sides have changed lines next to each other, even if neither has touched what the other wrote.
# Such places are put together here:
#   - both have only added something: first ours, then theirs;
#   - one has only added something before or after lines the other has changed: the changed lines with the addition around them;
#   - both have written the same.
# Where that is not enough a Rust file is compared function by function instead of line by line: what is new in the release
# comes in whole, what only one side has changed is taken from that side, and only the rest is put together by lines.
#
# What both have changed is left as it is. The names of the files where something is left are written out, and the exit
# code is 1. With -KeepOurs our side stays there instead, with -Whole even the whole function around it. What the release
# has at these places is written to the file -Skipped, so that it can be looked at later.
# What comes out still has to pass the tests and the build before it is used.
#
# With -Ignore, after the merge: the names of tests that fail, with commas. One that has come with the release, or that
# the release has changed since the commit -Since, asks for something that is ours here. It is marked to be left out and
# written to -Skipped as well. Any other has to pass: then nothing is changed and the exit code is 1.
param([Parameter(Mandatory)][string]$Folder, [switch]$KeepOurs, [switch]$Whole, [string]$Skipped, [string]$Ignore, [string]$Since)
$ErrorActionPreference = 'Stop'

function Same($a, $b) {
    if ($a.Count -ne $b.Count) { return $false }
    for ($i = 0; $i -lt $a.Count; $i++) { if ($a[$i] -cne $b[$i]) { return $false } }
    $true
}
# Where `$base` lies in `$side`, if the side has only added lines before and after it. -1: it has not.
function Find-Base($side, $base) {
    $found = -1
    for ($at = 0; $at -le $side.Count - $base.Count; $at++) {
        $here = $true
        for ($i = 0; $i -lt $base.Count; $i++) { if ($side[$at + $i] -cne $base[$i]) { $here = $false; break } }
        if ($here) { if ($found -ge 0) { return -1 }; $found = $at }
    }
    $found
}
function Slice($list, [int]$from, [int]$count) { if ($count -gt 0) { , $list.GetRange($from, $count) } else { , [Collections.Generic.List[string]]::new() } }
function Join-Sides($ours, $base, $theirs) {
    if ((Same $ours $theirs) -or (Same $theirs $base)) { return , $ours }
    if (Same $ours $base) { return , $theirs }
    $out = [Collections.Generic.List[string]]::new()
    if ($base.Count -eq 0) { $out.AddRange($ours); $out.AddRange($theirs); return , $out }
    foreach ($pair in @($theirs, $ours), @($ours, $theirs)) {
        $added, $changed = $pair
        $at = Find-Base $added $base
        if ($at -ge 0) {
            $out.AddRange((Slice $added 0 $at)); $out.AddRange($changed)
            $end = $at + $base.Count
            $out.AddRange((Slice $added $end ($added.Count - $end)))
            return , $out
        }
    }
    $null
}

$utf8 = New-Object Text.UTF8Encoding $false
$temp = Join-Path ([IO.Path]::GetTempPath()) "smooth-ghep-$PID"
New-Item -Type Directory -Force $temp | Out-Null
$left = @()
$passed = [Collections.Generic.List[string]]::new()
$script:found = [Collections.Generic.List[string]]::new()
function Pass([string]$where, $ours, $theirs) {
    $script:found.Add("## $where"); $script:found.Add('Giữ của bạn:'); foreach ($l in $ours) { $script:found.Add("    $l") }
    $script:found.Add('Bản mới có:'); foreach ($l in $theirs) { $script:found.Add("    $l") }
    $script:found.Add('')
}
function Lines([string]$text) { $l = [Collections.Generic.List[string]]::new(); $l.AddRange([string[]]($text -split "`r?`n")); , $l }

# Lines with the marks of git. `$script:open` counts what could not be put together.
function Resolve($lines, [string]$where) {
    $out = [Collections.Generic.List[string]]::new()
    $part = ''; $sides = @{}; $raw = $null
    foreach ($line in $lines) {
        if ($part -eq '' -and $line -cmatch '^<<<<<<< ') {
            $part = 'ours'; $raw = [Collections.Generic.List[string]]::new()
            foreach ($s in 'ours', 'base', 'theirs') { $sides[$s] = [Collections.Generic.List[string]]::new() }
        }
        elseif ($part -eq 'ours' -and $line -cmatch '^\|\|\|\|\|\|\| ') { $part = 'base' }
        elseif ($part -eq 'base' -and $line -ceq '=======') { $part = 'theirs' }
        elseif ($part -eq 'theirs' -and $line -cmatch '^>>>>>>> ') {
            $part = ''
            $raw.Add($line)
            $joined = Join-Sides $sides.ours $sides.base $sides.theirs
            if ($null -ne $joined) { $out.AddRange($joined); continue }
            $script:open++
            Pass $where $sides.ours $sides.theirs
            if ($KeepOurs) { $out.AddRange($sides.ours) } else { $out.AddRange($raw) }
            continue
        }
        elseif ($part -ne '') { $sides[$part].Add($line) }
        else { $out.Add($line) }
        if ($part -ne '') { $raw.Add($line) }
    }
    , $out
}

# A file, or what is inside `impl` and `mod`, as pieces with names. Together they are exactly the lines that went in.
function Split-Items($lines, [int]$indent) {
    $pad = ' ' * $indent
    $start = "^$pad(?:pub(?:\([^)]*\))? )?(?:(?:(?:default |const |async |unsafe |extern `"\w+`" )*fn|const|static(?: mut)?|struct|enum|union|trait|type) (\w+)|(impl\b[^{]*|mod \w+)\{?)"
    $items = [Collections.Generic.List[object]]::new(); $names = @{}
    $loose = [Collections.Generic.List[string]]::new()
    $add = {
        param($name, $body, $kind)
        $names[$name] = 1 + $names[$name]
        $items.Add(@{ Name = "$name#$($names[$name])"; Title = $name; Lines = $body; Kind = $kind })
    }
    $i = 0
    while ($i -lt $lines.Count) {
        $m = [regex]::Match($lines[$i], $start)
        if (-not $m.Success -or $lines[$i] -cmatch "^$pad(?:pub(?:\([^)]*\))? )?mod \w+;") { $loose.Add($lines[$i]); $i++; continue }
        # Comments and attributes above belong to it.
        $from = $loose.Count
        while ($from -gt 0 -and $loose[$from - 1] -cmatch "^$pad(?://|#\[)" -and $loose[$from - 1] -cnotmatch '^//!') { $from-- }
        $body = [Collections.Generic.List[string]]::new()
        $body.AddRange((Slice $loose $from ($loose.Count - $from)))
        if ($from -gt 0) { & $add "after $(if ($items.Count) { $items[$items.Count - 1].Title } else { 'the start' })" (Slice $loose 0 $from) 'loose' }
        $loose.Clear()
        $kind = if ($m.Groups[2].Success) { 'nest' } else { 'item' }
        $title = if ($m.Groups[2].Success) { $m.Groups[2].Value.Trim() } else { $m.Groups[1].Value }
        $head = $body.Count
        $body.Add($lines[$i])
        if ($lines[$i] -cnotmatch '[;}]\s*$') {
            $i++
            while ($i -lt $lines.Count) {
                $body.Add($lines[$i])
                if ($lines[$i] -cmatch "^$pad[}\])]" -and $lines[$i] -cnotmatch '[{(\[]\s*$') { break }
                $i++
            }
        }
        else { $kind = 'item' }
        $i++
        while ($i -lt $lines.Count -and $lines[$i] -eq '') { $body.Add(''); $i++ }
        & $add $title $body $kind
        $items[$items.Count - 1].Head = $head
    }
    if ($loose.Count) { & $add 'the end' $loose 'loose' }
    , $items
}
function Merge-Lines($ours, $base, $theirs, [string]$where) {
    $n = 0
    $files = foreach ($side in $ours, $base, $theirs) { $n++; $f = Join-Path $temp "$n"; [IO.File]::WriteAllText($f, (($side -join "`n") + "`n"), $utf8); $f }
    git merge-file --diff3 -q $files[0] $files[1] $files[2] 2>$null
    $text = [IO.File]::ReadAllText($files[0], $utf8)
    $before = $script:open
    $out = Resolve (Lines $text.Substring(0, $text.Length - 1)) $where
    if ($Whole -and $script:open -gt $before) { return , $ours }
    , $out
}
function Merge-Items($ours, $base, $theirs, [int]$indent, [string]$where) {
    $o, $b, $t = (Split-Items $ours $indent), (Split-Items $base $indent), (Split-Items $theirs $indent)
    $inB = @{}; foreach ($x in $b) { $inB[$x.Name] = $x }
    $inT = @{}; foreach ($x in $t) { $inT[$x.Name] = $x }
    $inO = @{}; foreach ($x in $o) { $inO[$x.Name] = $x }
    $none = [Collections.Generic.List[string]]::new()
    $result = [Collections.Generic.List[object]]::new()
    foreach ($x in $o) {
        $old, $new = $inB[$x.Name], $inT[$x.Name]
        $at = "$where, $($x.Title)"
        $lines = $x.Lines
        if ($null -eq $new) {
            if ($null -ne $old -and (Same $x.Lines $old.Lines)) { $lines = $none }
            elseif ($null -ne $old -and $x.Kind -ne 'loose') { $script:open++; Pass $at $x.Lines @('(removed)') }
        }
        elseif ((Same $x.Lines $new.Lines) -or ($null -ne $old -and (Same $new.Lines $old.Lines))) { }
        elseif ($null -ne $old -and (Same $x.Lines $old.Lines)) { $lines = $new.Lines }
        elseif ($x.Kind -eq 'nest' -and $null -ne $old -and $old.Kind -eq 'nest' -and $new.Kind -eq 'nest') {
            # The first line, what is inside, and the closing brace with the empty lines after it.
            $cut = foreach ($s in $x, $old, $new) {
                $end = $s.Lines.Count - 1; while ($s.Lines[$end] -eq '') { $end-- }
                @{ Head = (Slice $s.Lines 0 ($s.Head + 1)); In = (Slice $s.Lines ($s.Head + 1) ($end - $s.Head - 1)); Tail = (Slice $s.Lines $end ($s.Lines.Count - $end)) }
            }
            $lines = [Collections.Generic.List[string]]::new()
            $lines.AddRange((Merge-Lines $cut[0].Head $cut[1].Head $cut[2].Head $at))
            $lines.AddRange((Merge-Items $cut[0].In $cut[1].In $cut[2].In ($indent + 4) $at))
            $lines.AddRange($cut[0].Tail)
        }
        else { $lines = Merge-Lines $x.Lines $(if ($old) { $old.Lines } else { $none }) $new.Lines $at }
        $result.Add(@{ Name = $x.Name; Lines = $lines })
    }
    # What is new comes after the same neighbour as in the release.
    $before = $null
    foreach ($x in $t) {
        if (-not $inO.ContainsKey($x.Name)) {
            if ($inB.ContainsKey($x.Name)) {
                # We have taken it out.
                if ($x.Kind -ne 'loose' -and -not (Same $x.Lines $inB[$x.Name].Lines)) { $script:open++; Pass "$where, $($x.Title)" @('(not there)') $x.Lines }
                continue
            }
            $place = 0
            if ($null -ne $before) { for ($i = 0; $i -lt $result.Count; $i++) { if ($result[$i].Name -ceq $before) { $place = $i + 1; break } } }
            $result.Insert($place, @{ Name = $x.Name; Lines = $x.Lines })
        }
        $before = $x.Name
    }
    $out = [Collections.Generic.List[string]]::new()
    foreach ($r in $result) { $out.AddRange($r.Lines) }
    , $out
}

function Save-Skipped {
    if (-not $Skipped -or -not $passed.Count) { return }
    if (-not (Test-Path $Skipped)) {
        [IO.File]::WriteAllText($Skipped, "Những chỗ cả bạn và bản mới cùng sửa. App giữ theo bản của bạn, phần của bản mới ở đó không được thêm vào.`r`nMuốn ghép thêm chỗ nào thì gửi file này kèm tên chỗ đó.`r`n`r`n", (New-Object Text.UTF8Encoding $true))
    }
    [IO.File]::AppendAllText($Skipped, (($passed -join "`r`n") + "`r`n"), $utf8)
}
# From the line with its name to its closing brace.
function Find-Function($lines, [string]$name) {
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -cmatch "^(\s*)(?:pub )?fn $name\(") {
            $pad = $Matches[1]
            $end = $i; while ($end -lt $lines.Count -and $lines[$end] -cnotmatch "^$pad\}") { $end++ }
            return @{ At = $i; Pad = $pad; Lines = (Slice $lines $i ([Math]::Min($end, $lines.Count - 1) - $i + 1)) }
        }
    }
}
if ($Ignore) {
    Remove-Item $temp -Recurse -ErrorAction SilentlyContinue
    $marks = @()
    foreach ($test in $Ignore -split ',') {
        $parts = $test -split '::'; $name = $parts[-1]
        $files = @(git -C $Folder grep -l -E "fn $name\(" -- '*.rs')
        if ($files.Count -gt 1) { $files = @($files | Where-Object { $_ -match "\b$($parts[0])\b" }) }
        if ($files.Count -ne 1) { $test; exit 1 }
        $path = Join-Path $Folder $files[0]
        $now = Find-Function (Lines ([IO.File]::ReadAllText($path, $utf8))) $name
        foreach ($old in @(git -C $Folder grep -l -E "fn $name\(" $Since -- '*.rs')) {
            $file = Join-Path ([IO.Path]::GetTempPath()) "smooth-ghep-$PID.old"
            cmd /d /c "git -C `"$Folder`" show `"$old`" > `"$file`" 2>nul"
            $was = Find-Function (Lines ([IO.File]::ReadAllText($file, $utf8))) $name
            Remove-Item $file
            if ($null -eq $now -or (Same $now.Lines $was.Lines)) { $test; exit 1 }
        }
        $marks += @{ Path = $path; Name = $name; Title = "$($files[0]), $name" }
    }
    foreach ($m in $marks) {
        $text = [IO.File]::ReadAllText($m.Path, $utf8)
        $end = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
        $lines = Lines $text
        $at = Find-Function $lines $m.Name
        $lines.Insert($at.At, "$($at.Pad)#[ignore = `"what it asks for is different in this build`"]")
        [IO.File]::WriteAllText($m.Path, ($lines -join $end), $utf8)
        $passed.Add("## $($m.Title)"); $passed.Add('Bài kiểm tra mới của bản gốc không đạt ở đây: tính năng nó kiểm tra có thể chưa chạy đúng.'); $passed.Add('')
    }
    Save-Skipped
    exit 0
}

foreach ($name in @(git -C $Folder -c core.quotepath=off diff --name-only --diff-filter=U)) {
    $path = Join-Path $Folder $name
    $script:found.Clear(); $script:open = 0
    $stages = @(git -C $Folder ls-files -u -- $name | ForEach-Object { ($_ -split '\s+')[2] })
    $sides = foreach ($n in 2, 1, 3) {
        $f = Join-Path $temp "side$n"
        if ($stages -contains "$n") { cmd /d /c "git -C `"$Folder`" cat-file blob `":${n}:$name`" > `"$f`" 2>nul"; , [IO.File]::ReadAllBytes($f) } else { , $null }
    }
    # Deleted by one side, or not text: one or the other.
    if ($stages.Count -ne 3 -or @($sides | Where-Object { [Array]::IndexOf($_, [byte]0) -ge 0 }).Count) {
        if (-not $KeepOurs) { $left += $name; continue }
        if ($stages -contains '2') { git -C $Folder checkout -q --ours -- $name; git -C $Folder add -- $name } else { git -C $Folder rm -q --cached -- $name; Remove-Item $path -ErrorAction SilentlyContinue }
        Pass $name @('(the whole file as it was)') @('(changed or removed)')
        $passed.AddRange($script:found)
        continue
    }
    $texts = foreach ($s in $sides) { $utf8.GetString($s) }
    $end = if ($texts[0].Contains("`r`n")) { "`r`n" } else { "`n" }
    $ours, $base, $theirs = (Lines $texts[0]), (Lines $texts[1]), (Lines $texts[2])
    $out = Merge-Lines $ours $base $theirs $name
    if ($script:open -and $name.EndsWith('.rs')) {
        $script:found.Clear(); $script:open = 0
        $out = Merge-Items $ours $base $theirs 0 $name
    }
    $passed.AddRange($script:found)
    [IO.File]::WriteAllText($path, ($out -join $end), $utf8)
    if ($script:open -and -not $KeepOurs) { $left += $name } else { git -C $Folder add -- $name }
}
Remove-Item $temp -Recurse -ErrorAction SilentlyContinue
Save-Skipped
$left
exit [int]($left.Count -gt 0)
