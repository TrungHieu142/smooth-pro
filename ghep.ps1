# Finishes a merge that git has stopped at, as far as that is certain. `cap-nhat.ps1` calls this.
#
# Git stops where both sides have changed lines next to each other, even if neither has touched what the other wrote.
# Such places are put together here:
#   - both have only added something: first ours, then theirs;
#   - one has only added something before or after lines the other has changed: the changed lines with the addition around them;
#   - both have written the same.
# Anything else is left as it is. The names of the files where something is left are written out, and the exit code is 1.
# What comes out still has to pass the tests and the build before it is used.
param([Parameter(Mandatory)][string]$Folder)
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
$left = @()
foreach ($name in @(git -C $Folder -c core.quotepath=off diff --name-only --diff-filter=U)) {
    $path = Join-Path $Folder $name
    # Deleted by one side, or not text: for somebody to decide.
    $stages = @(git -C $Folder ls-files -u -- $name).Count
    if ($stages -ne 3 -or -not (Test-Path $path)) { $left += $name; continue }
    git -C $Folder checkout --conflict=diff3 -- $name 2>$null
    $text = [IO.File]::ReadAllText($path, $utf8)
    $end = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
    $out = [Collections.Generic.List[string]]::new()
    $part = ''; $open = 0; $raw = $null
    $sides = @{}
    foreach ($line in $text -split "`r?`n") {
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
            if ($null -eq $joined) { $open++; $out.AddRange($raw) } else { $out.AddRange($joined) }
            continue
        }
        elseif ($part -ne '') { $sides[$part].Add($line) }
        else { $out.Add($line) }
        if ($part -ne '') { $raw.Add($line) }
    }
    if ($part -ne '') { $left += $name; continue }
    [IO.File]::WriteAllText($path, ($out -join $end), $utf8)
    if ($open) { $left += $name } else { git -C $Folder add -- $name }
}
$left
exit [int]($left.Count -gt 0)
