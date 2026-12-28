# Updates a personal build: merges a release of Smooth Pro into the branch with your own changes,
# tests and builds the result and installs it. Smooth starts this from its Update button; by hand:
#   powershell -ExecutionPolicy Bypass -File cap-nhat.ps1 -Version 1.0.6
# Everything happens in a separate worktree. Your files, your branch and the installed program change
# only after the merge, the tests and the build have all worked. Details are in out\cap-nhat.log.
#
# What is new in the release comes in, and where it has changed the same as you, yours stays (ghep.ps1). Those places are
# listed in out\bo-qua-<version>.txt, which Smooth offers after the update.
#
# One line of output for each step, for the program: "40", "ready" or "stop <why> <what>".
# After "ready" nothing may be written any more, because the reader is gone by then.
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    # Where the release comes from, and stopping before anything is installed: for trying this script.
    [string]$From = 'origin',
    [switch]$NoInstall
)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
$work = Join-Path $root 'target\cap-nhat'
$out = Join-Path $root 'out'
$log = Join-Path $out 'cap-nhat.log'
$data = Join-Path $env:LOCALAPPDATA 'Smooth Pro'
$app = Join-Path $env:LOCALAPPDATA 'Programs\Smooth Pro\smooth.exe'
New-Item -Type Directory -Force $out | Out-Null
# Git tidies up in the background after a merge, which would outlive the step and keep its files in use.
$env:GIT_CONFIG_COUNT = '2'
$env:GIT_CONFIG_KEY_0 = 'gc.auto'; $env:GIT_CONFIG_VALUE_0 = '0'
$env:GIT_CONFIG_KEY_1 = 'maintenance.auto'; $env:GIT_CONFIG_VALUE_1 = 'false'
if (Test-Path $log) { Move-Item $log "$log.truoc" -Force -ErrorAction SilentlyContinue }

function Note([string]$text) { [IO.File]::AppendAllText($log, "$text`r`n") }
Note "Update to $Version, $(Get-Date -Format s)"
function Say([string]$line) { Note "== $line"; [Console]::Out.WriteLine($line); [Console]::Out.Flush() }
# Through cmd, because Windows PowerShell takes what a program writes to stderr for an error.
# Into a file of its own each time: a helper that outlives its program for a moment keeps that one in use.
$steps = Join-Path $env:TEMP "smooth-cap-nhat-$PID"
$script:step = 0
function Run([string]$command) {
    Note "> $command"
    $script:step++
    $said = "$steps-$script:step.log"
    cmd /d /c "$command > `"$said`" 2>&1"
    $ok = $LASTEXITCODE -eq 0
    $script:output = ''
    try { $script:output = [IO.File]::ReadAllText($said); Note $script:output } catch { Note "(see $said)" }
    Remove-Item $said -ErrorAction SilentlyContinue
    $ok
}
function Step-Git([string]$arguments) { Run "git -C `"$root`" $arguments" }
function Remove-Work {
    if (Test-Path $work) { [void](Step-Git "worktree remove --force `"$work`"") }
    [void](Step-Git 'worktree prune')
}
$kept = Join-Path $out "bo-qua-$Version.txt"
function Stop-Update([string]$why, [string]$what = '') { Remove-Work; Remove-Item $kept -ErrorAction SilentlyContinue; Say "stop $why $what".Trim(); exit 1 }

try {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        foreach ($home_ in 'D:\Rust', "$env:USERPROFILE") {
            $cargo = if ($home_ -eq $env:USERPROFILE) { "$home_\.cargo" } else { "$home_\cargo" }
            if (Test-Path "$cargo\bin\cargo.exe") {
                if ($home_ -ne $env:USERPROFILE) { $env:CARGO_HOME = $cargo; $env:RUSTUP_HOME = "$home_\rustup" }
                $env:Path = "$cargo\bin;$env:Path"
                break
            }
        }
    }
    foreach ($tool in 'git', 'cargo', 'dotnet') { if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { Say "stop tools $tool"; exit 1 } }
    # The computer stays usable meanwhile.
    (Get-Process -Id $PID).PriorityClass = 'BelowNormal'
    if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = [string][Math]::Max(1, [int]([Environment]::ProcessorCount / 2)) }

    Say '1'
    $dirty = git -C $root status --porcelain --untracked-files=no
    $branch = git -C $root branch --show-current
    if ($dirty -or -not $branch) { Say 'stop unsaved'; exit 1 }
    Remove-Work
    if (-not (Step-Git "fetch --no-tags `"$From`" refs/tags/v$Version")) { Stop-Update 'fetch' }
    $release = git -C $root rev-parse 'FETCH_HEAD^{commit}'

    Say '4'
    if (-not (Step-Git "worktree add --detach `"$work`" $branch")) { Stop-Update 'merge' }
    $start = git -C $work rev-parse HEAD
    $env:CARGO_TARGET_DIR = Join-Path $root 'target\tests'
    $join = "powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$root\ghep.ps1`" -Folder `"$work`" -Skipped `"$kept`""
    function Merge-Release([string]$how) {
        Remove-Item $kept -ErrorAction SilentlyContinue
        [void](Run "git -C `"$work`" reset --hard $start")
        if (Run "git -C `"$work`" merge --no-ff --no-edit -m `"Merge Smooth Pro $Version into the personal build`" $release") { return $true }
        (Run "$join $how") -and (Run "git -C `"$work`" commit --no-edit")
    }
    function In-Work([string]$command) { Push-Location $work; try { Run $command } finally { Pop-Location } }
    # First everything that goes together. Then ours where it does not, line by line, and if that does not fit the whole
    # function. Only when nothing of that compiles is it for a human.
    $joined = Merge-Release ''
    if (-not $joined) {
        $files = @(git -C $work diff --name-only --diff-filter=U | ForEach-Object { Split-Path $_ -Leaf }) -join ', '
        foreach ($how in '-KeepOurs', '-KeepOurs -Whole') {
            $joined = (Merge-Release $how) -and (In-Work 'cargo test --workspace --locked --no-run')
            if ($joined) { break }
        }
    }
    if (-not $joined) { Stop-Update 'merge' $files }

    Say '8'
    if (-not (In-Work 'cargo test --workspace --locked --no-fail-fast')) {
        # A test that has come with the release may ask for something that stays ours. All others have to pass.
        $failed = @([regex]::Matches($script:output, '(?m)^test (\S+) \.\.\. FAILED') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique)
        $fine = $failed.Count -and (Run "$join -Since $start -Ignore $($failed -join ',')") -and
            (Run "git -C `"$work`" commit -a -m `"Leave out tests of $Version for what is different here`"") -and
            (In-Work 'cargo test --workspace --locked --no-fail-fast')
        if (-not $fine) { Stop-Update 'tests' }
    }
    $merged = git -C $work rev-parse HEAD
    Push-Location $work
    try {
        Say '45'
        $env:CARGO_TARGET_DIR = Join-Path $root 'target'
        $env:SMOOTH_SOURCE = $root
        if (-not (Run "powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$work\build-msi.ps1`"")) { Pop-Location; Stop-Update 'build' }
    }
    finally { if ((Get-Location).Path -eq $work) { Pop-Location } }
    $built = Join-Path $root 'target\release\smooth.exe'
    $package = Join-Path $work "out\Smooth-Pro-$Version-x64.msi"
    if (-not (Test-Path $package)) { Stop-Update 'build' }
    # A last look before anything is replaced: does it draw the bar?
    $picture = Join-Path $env:TEMP "smooth-cap-nhat-$PID.png"
    $drawn = (Run "`"$built`" --render taskbar `"$picture`"") -and (Test-Path $picture)
    Remove-Item $picture -ErrorAction SilentlyContinue
    if (-not $drawn) { Stop-Update 'build' }
    Copy-Item $package $out -Force
    $package = Join-Path $out "Smooth-Pro-$Version-x64.msi"
    Say '95'
    if ($NoInstall) { Note "merged as $merged"; Say "done $merged"; exit 0 }
    Say 'ready'
}
catch { Note "$_"; Note $_.ScriptStackTrace; Stop-Update 'halfway' }

# From here on Smooth is closing, and nobody listens.
try {
    $before = Join-Path $out 'truoc-cap-nhat'
    New-Item -Type Directory -Force $before | Out-Null
    Copy-Item $app "$before\smooth.exe" -Force
    Copy-Item "$data\config.toml" "$before\config.toml" -Force -ErrorAction SilentlyContinue
    function Running { @(Get-Process smooth -ErrorAction SilentlyContinue | Where-Object Path -eq $app) }
    for ($i = 0; (Running) -and $i -lt 40; $i++) { Start-Sleep -Milliseconds 500 }
    if (Running) { [void](Run "`"$app`" --quit"); Start-Sleep 1 }

    $setup = Start-Process msiexec.exe "/i `"$package`" /qn /norestart /l*v `"$out\cai-dat.log`"" -PassThru -Wait
    Note "msiexec: $($setup.ExitCode)"
    $installed = $setup.ExitCode -in 0, 3010 -and (Get-FileHash $app).Hash -eq (Get-FileHash $built).Hash
    # Through Explorer, so that it does not depend on this script.
    if ($installed) { explorer.exe $app; Start-Sleep 20 }
    if ($installed -and (Running)) {
        # Only now the merge becomes part of your branch.
        if (-not (Step-Git "merge --ff-only $merged")) { [void](Step-Git "branch -f cap-nhat-$Version $merged") }
        Note 'updated'
    }
    else {
        Note 'taken back'
        Running | Stop-Process -Force
        Copy-Item "$before\smooth.exe" $app -Force
        $file = "$data\update.json"
        $memory = if (Test-Path $file) { [IO.File]::ReadAllText($file) | ConvertFrom-Json } else { [pscustomobject]@{} }
        $memory | Add-Member -Force NoteProperty failed $Version
        [IO.File]::WriteAllText($file, ($memory | ConvertTo-Json))
        [void](Step-Git "branch -f cap-nhat-$Version $merged")
        explorer.exe $app
    }
}
catch { Note "$_"; Note $_.ScriptStackTrace; if (-not (Running)) { explorer.exe $app } }
Remove-Work
