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

# ---- does the firewall really block? Judged without a firewall. ----

. (Join-Path $PSScriptRoot 'way-out.ps1')

# FFmpeg itself, against a door on this PC that opens and one that does not.
$engines = if ($env:QUINTRAY_ENGINES) { $env:QUINTRAY_ENGINES } else { Join-Path $PSScriptRoot '..\..\tools\engines' }
$ffmpeg = Join-Path $engines 'ffmpeg\ffmpeg.exe'
$door = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 0
$door.Start()
$port = $door.LocalEndpoint.Port
Assert-That 'FFmpeg gets through an open door' (Test-FFmpegOut $ffmpeg '127.0.0.1' $port)
Assert-That 'PowerShell gets through an open door' (Test-PowerShellOut '127.0.0.1' $port)
$door.Stop()
Assert-That 'FFmpeg does not get through a closed door' (-not (Test-FFmpegOut $ffmpeg '127.0.0.1' $port))
Assert-That 'PowerShell does not get through a closed door' (-not (Test-PowerShellOut '127.0.0.1' $port))

$good = @{ Rules = 5; Expected = 5; Before = $true; During = $false; Others = $true }
function Get-Judged($Change) { $all = $good.Clone(); foreach ($key in $Change.Keys) { $all[$key] = $Change[$key] }; Get-WayOutTrouble @all }
Assert-That 'open before and closed now: it blocks' (-not (Get-Judged @{}))
Assert-That 'FFmpeg still gets out: a failure' ((Get-Judged @{ During = $true }) -like 'FAILED*')
Assert-That 'a rule is missing: a failure' ((Get-Judged @{ Rules = 4 }) -like 'FAILED*')
Assert-That 'never an answer, as on 30 December: not judged' ((Get-Judged @{ Before = $false }) -like 'not run:*')
Assert-That 'the router went quiet meanwhile: not judged' ((Get-Judged @{ Others = $false }) -like 'not run:*')
Assert-That 'FFmpeg gets out and the router is odd: still a failure' ((Get-Judged @{ Before = $false; During = $true }) -like 'FAILED*')

if ($failed) { Write-Host "$failed failed"; exit 1 }
