<#
Tests scripts\admin-checks.ps1 without administrator rights and without changing Windows. Its
rehearsal takes the same way as the real run, with a list in a file instead of the firewall rules and
an empty folder instead of the drive.
#>
$ErrorActionPreference = 'Stop'
$script = Join-Path $PSScriptRoot 'admin-checks.ps1'
$place = Join-Path (Split-Path $PSScriptRoot -Parent) 'target\admin-checks'
$things = 'rehearsed-rules.txt', 'small.vhd', 'drive' | ForEach-Object { Join-Path $place $_ }
$failed = 0

function Assert-That($What, $Holds) {
    Write-Host "$(if ($Holds) { 'ok    ' } else { 'FAILED' }) $What"
    if (-not $Holds) { $script:failed++ }
}
function Get-Things { @($things | Where-Object { Test-Path $_ }) }
function Wait-Until($What, $Seconds) {
    $until = (Get-Date).AddSeconds($Seconds)
    while (-not (& $What) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 100 }
    return [bool](& $What)
}
function Start-Rehearsal($More) {
    $file = Join-Path $place 'rehearsal.log'
    Start-Process powershell "-NoProfile -ExecutionPolicy Bypass -File ""$script"" -Rehearse $More" -WindowStyle Hidden -PassThru -RedirectStandardOutput $file
}

[void](New-Item -ItemType Directory -Force $place)

# One of the two rehearsed checks always fails.
$run = Start-Rehearsal
[void]$run.Handle
$run.WaitForExit()
$said = Get-Content (Join-Path $place 'rehearsal.txt')
Assert-That 'a check that passes is reported' ($said -match 'network blocked\s+passed')
Assert-That 'a check that fails is reported' ($said -match 'full drive\s+FAILED')
Assert-That 'a failed check ends in a failure' ($run.ExitCode -eq 1)
Assert-That 'after a failed check everything is taken away' ((Get-Things).Count -eq 0 -and $said -match 'taken away again\s+passed')

# Somebody closes the window in the middle.
$run = Start-Rehearsal
Assert-That 'the changes are made' (Wait-Until { (Get-Things).Count -eq 3 } 20)
Stop-Process -Id $run.Id -Force
Assert-That 'a closed window takes everything away too' (Wait-Until { (Get-Things).Count -eq 0 } 20)

# The power went off, and the changes are still there.
Set-Content $things[0] 'Quintray check: no way out for left-over.exe'
Set-Content $things[1] 'left over'
[void](New-Item -ItemType Directory $things[2])
$run = Start-Rehearsal '-CleanUp'
$run.WaitForExit()
Assert-That '-CleanUp takes away what an earlier run has left' ((Get-Things).Count -eq 0)

if ($failed) { Write-Host "$failed failed"; exit 1 }
