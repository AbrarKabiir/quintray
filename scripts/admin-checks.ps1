<#
Runs the two checks of a release that need administrator rights:

  1. Quintray works while Windows lets none of its programs out to the network.
  2. A really full drive ends in a clear message, and nothing half-made stays.

Start it from a normal window, not from one with administrator rights:

    powershell -ExecutionPolicy Bypass -File scripts\admin-checks.ps1

Windows asks once. The part with administrator rights only does three things: it adds the firewall
rules, makes a drive of 64 MB in a file, and takes both away again. It does the last one always: when
a test fails, when this window is closed, and after 60 minutes. The tests run without the rights.

While it runs, other programs that show their windows with WebView2 have no network either.

  -OnlyFullDrive  runs only the second check, and adds no firewall rules.
  -Rehearse   tries the script itself. No rights are needed and nothing in Windows is changed.
  -CleanUp    only takes away what may be left, for example after a power cut.
#>
param([switch]$Rehearse, [switch]$CleanUp, [switch]$OnlyFullDrive, [string]$Encoded)
$ErrorActionPreference = 'Stop'

$GROUP = 'Quintray admin checks'
$LABEL = 'QUINTRAY64'
$SIZE = 64MB
$PATIENCE = [timespan]::FromMinutes(60)

$root = Split-Path $PSScriptRoot -Parent
$place = Join-Path $root 'target\admin-checks'
$image = Join-Path $place 'small.vhd'
$drive = Join-Path $place 'drive'

function Write-Note($Name, $What) {
    # In one step, so that nobody reads half of it.
    $file = Join-Path $place "$Name.json"
    ConvertTo-Json $What -Depth 4 | Set-Content "$file.new" -Encoding UTF8
    Move-Item "$file.new" $file -Force
}
function Read-Note($Name) { Get-Content (Join-Path $place "$Name.json") -Raw -Encoding UTF8 | ConvertFrom-Json }
function Test-Note($Name) { Test-Path (Join-Path $place "$Name.json") }
function Test-Admin {
    $me = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    return $me.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

# ---- what is changed in Windows, and how it goes away ----

function Add-Rules($Programs) {
    foreach ($program in $Programs) {
        $name = "Quintray check: no way out for $(Split-Path $program -Leaf)"
        if ($Rehearse) { Add-Content (Join-Path $place 'rehearsed-rules.txt') $name; continue }
        [void](New-NetFirewallRule -DisplayName $name -Group $GROUP -Direction Outbound -Action Block -Profile Any -Program $program)
    }
}

function Add-Drive {
    if ($Rehearse) { [void](New-Item -ItemType Directory $drive); Set-Content $image 'rehearsal'; return }
    $said = "create vdisk file=""$image"" maximum=$($SIZE / 1MB) type=fixed" | diskpart
    if (-not (Test-Path $image)) { throw "diskpart did not make the drive: $($said -join ' ')" }
    [void](Mount-DiskImage -ImagePath $image -NoDriveLetter)
    $disk = Get-DiskImage -ImagePath $image | Get-Disk
    # Whatever happens, never touch a disk that is not the one from this file.
    if (@($disk).Count -ne 1 -or $disk.Location -ne $image -or $disk.Size -ne $SIZE -or $disk.PartitionStyle -ne 'RAW') {
        throw "this is not the new empty drive: $($disk | Out-String)"
    }
    [void]($disk | Initialize-Disk -PartitionStyle MBR)
    $part = New-Partition -DiskNumber $disk.Number -UseMaximumSize
    [void]($part | Format-Volume -FileSystem NTFS -NewFileSystemLabel $LABEL -Confirm:$false)
    [void](New-Item -ItemType Directory $drive)
    $part | Add-PartitionAccessPath -AccessPath $drive
}

# Each part is tried, also when the one before has failed.
function Remove-Everything {
    $trouble = @()
    $steps = @(
        { if (-not $Rehearse) { Get-NetFirewallRule -Group $GROUP -ErrorAction SilentlyContinue | Remove-NetFirewallRule } }
        { Remove-Item (Join-Path $place 'rehearsed-rules.txt') -ErrorAction SilentlyContinue }
        {
            if (-not $Rehearse -and (Test-Path $image)) {
                $attached = Get-DiskImage -ImagePath $image -ErrorAction SilentlyContinue
                if ($attached.Attached) { [void](Dismount-DiskImage -ImagePath $image) }
            }
        }
        # Only the folder itself. Without the drive it is empty, and with it this must not go inside.
        { if (Test-Path $drive) { if ($Rehearse) { Get-ChildItem $drive | Remove-Item }; [IO.Directory]::Delete($drive) } }
        { if (Test-Path $image) { [IO.File]::Delete($image) } }
    )
    foreach ($step in $steps) { try { & $step } catch { $trouble += "$_" } }
    return , $trouble
}

# What is really there, seen from outside. It needs no administrator rights.
function Get-Left {
    $left = @()
    $rules = if ($Rehearse) { @(Get-Content (Join-Path $place 'rehearsed-rules.txt') -ErrorAction SilentlyContinue) }
             else { @(Get-NetFirewallRule -Group $GROUP -ErrorAction SilentlyContinue) }
    if ($rules.Count) { $left += "$($rules.Count) firewall rules" }
    if (@(Get-Volume | Where-Object FileSystemLabel -eq $LABEL).Count) { $left += 'the drive' }
    if (Test-Path $image) { $left += $image }
    if (Test-Path $drive) { $left += $drive }
    return , $left
}

# ---- the part with administrator rights ----

if ($Encoded) {
    $order = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($Encoded)) | ConvertFrom-Json
    $Rehearse = $order.rehearse
    $until = (Get-Date) + $PATIENCE
    try {
        $before = Remove-Everything
        if ($before.Count) { throw "something from an earlier run stays: $($before -join '; ')" }
        if (-not $order.cleanUp) {
            Add-Rules $order.programs
            Add-Drive
            Write-Note 'ready' @{ drive = $drive }
            # The other window says when it is done. If it is gone, that is an answer too.
            while (-not (Test-Note 'done') -and (Get-Date) -lt $until -and (Get-Process -Id $order.parent -ErrorAction SilentlyContinue)) {
                Start-Sleep -Milliseconds 300
            }
        }
    }
    catch { Write-Note 'failed' @{ why = "$_" } }
    finally {
        $trouble = Remove-Everything
        Write-Note 'gone' @{ trouble = $trouble; left = (Get-Left) }
    }
    exit
}

# ---- the part that you start ----

if (Test-Admin) { throw 'Start this from a normal window. Windows asks for the rights when they are needed.' }

$desktop = Join-Path $root 'apps\desktop'
$results = [ordered]@{
    'Works with the network blocked' = if ($OnlyFullDrive) { 'left out this time' } else { 'not run' }
    'A full drive'                   = 'not run'
    'Everything is taken away again' = 'not run'
}
function Invoke-Check($What, $Folder, $Command) {
    Write-Host "`n--- $What ---"
    Push-Location $Folder
    try { cmd /d /c $Command | Out-Host } finally { Pop-Location }
    return $LASTEXITCODE -eq 0
}

. (Join-Path $PSScriptRoot 'way-out.ps1')

[void](New-Item -ItemType Directory -Force $place)
foreach ($note in 'ready', 'done', 'failed', 'gone') { Remove-Item (Join-Path $place "$note.json") -ErrorAction SilentlyContinue }

if (-not $Rehearse -and -not $CleanUp) {
    # Before Windows is changed, so that the rules are there for minutes and not for longer.
    if (-not $OnlyFullDrive -and -not (Invoke-Check 'Building' $desktop 'npx tauri build --debug --no-bundle --ci 2>&1')) { throw 'the build failed' }
    if (-not (Invoke-Check 'Building the tests' $root 'cargo test -p quintray-core --test full_drive --no-run 2>&1')) { throw 'the build failed' }
}

$engines = if ($env:QUINTRAY_ENGINES) { $env:QUINTRAY_ENGINES } else { Join-Path $root '..\tools\engines' }
$runtime = 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$runtime = Get-ItemProperty $runtime
$programs = @(
    (Join-Path $root 'target\debug\quintray-desktop.exe')
    (Join-Path $engines 'ffmpeg\ffmpeg.exe')
    (Join-Path $engines 'ffmpeg\ffprobe.exe')
    (Join-Path $engines 'imagemagick\magick.exe')
    (Join-Path $engines 'qpdf\qpdf.exe')
    (Join-Path $engines 'tesseract\tesseract.exe')
    (Join-Path $root 'target\debug\quintray-pages.exe')
    (Join-Path $root 'target\debug\quintray-office.exe')
    (Join-Path $runtime.location "$($runtime.pv)\msedgewebview2.exe")
) | ForEach-Object { (Resolve-Path $_).Path }
if ($OnlyFullDrive) { $programs = @() }

$told = @{ parent = $PID; programs = $programs; rehearse = [bool]$Rehearse; cleanUp = [bool]$CleanUp } | ConvertTo-Json -Compress
$told = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($told))
$start = @{
    FilePath     = 'powershell'
    ArgumentList = "-NoProfile -ExecutionPolicy Bypass -File ""$PSCommandPath"" -Encoded $told"
    WindowStyle  = 'Hidden'
    PassThru     = $true
}
if (-not $Rehearse) { $start.Verb = 'RunAs' }

$helper = $null
$door = if (-not $Rehearse -and -not $CleanUp -and -not $OnlyFullDrive) { Find-Door $programs[1] }
try {
    Write-Host "`nWindows asks now whether PowerShell may make changes. The changes are taken away at the end."
    $helper = Start-Process @start
    while (-not (Test-Note 'ready') -and -not (Test-Note 'gone')) {
        if ($helper.HasExited -and -not (Test-Note 'gone')) { throw 'the part with administrator rights ended without a word' }
        Start-Sleep -Milliseconds 200
    }
    if (Test-Note 'failed') { throw (Read-Note 'failed').why }
    if (-not $CleanUp) {
        if ($Rehearse) {
            if (-not $OnlyFullDrive) { $results['Works with the network blocked'] = if (Invoke-Check 'A check that passes' $root 'exit 0') { 'passed' } else { 'FAILED' } }
            $results['A full drive'] = if (Invoke-Check 'A check that fails' $root 'exit 1') { 'passed' } else { 'FAILED' }
        }
        else {
            if (-not $OnlyFullDrive) {
                # Are the rules at work at all? The same door, now with the rules.
                $rules = @(Get-NetFirewallRule -Group $GROUP | Where-Object Enabled -eq 'True').Count
                $seen = @{ Rules = $rules; Expected = $programs.Count; Before = [bool]$door; During = $false; Others = $false }
                if ($door) {
                    $seen.During = Test-FFmpegOut $programs[1] $door.address $door.port
                    $seen.Others = Test-PowerShellOut $door.address $door.port
                }
                $word = @{ $true = 'yes'; $false = 'no' }
                Write-Host "`nDoes it reach the router?"
                Write-Host "  FFmpeg before the rules:   $($word[$seen.Before])"
                Write-Host "  FFmpeg with the rules:     $($word[$seen.During])"
                Write-Host "  PowerShell with the rules: $($word[$seen.Others])   (no rule names it)"
                $trouble = Get-WayOutTrouble @seen
                if ($trouble) { $results['Works with the network blocked'] = $trouble }
                else {
                    $env:QUINTRAY_SKIP_BUILD = '1'
                    $passed = Invoke-Check 'The whole app suite, with the network blocked' $desktop 'npm run test:app 2>&1'
                    $results['Works with the network blocked'] = if ($passed) { 'passed' } else { 'FAILED' }
                }
            }
            $env:QUINTRAY_SMALL_DRIVE = $drive
            $passed = Invoke-Check 'A full drive' $root 'cargo test -p quintray-core --test full_drive -- --ignored --test-threads=1 2>&1'
            $results['A full drive'] = if ($passed) { 'passed' } else { 'FAILED' }
        }
    }
}
catch { Write-Host "`nIt stopped: $_" -ForegroundColor Red }
finally {
    Write-Note 'done' @{ at = "$(Get-Date)" }
    if ($helper) {
        $until = (Get-Date).AddSeconds(60)
        while (-not (Test-Note 'gone') -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 200 }
        [void]$helper.WaitForExit(5000)
    }
    # Looked at from here, not only believed.
    $left = Get-Left
    $trouble = if (Test-Note 'gone') { @((Read-Note 'gone').trouble) } else { @() }
    $results['Everything is taken away again'] = if ($left.Count) { "FAILED: still there: $($left -join ', ')" } else { 'passed' }

    Write-Host "`n=== Result ==="
    $table = $results.GetEnumerator() | ForEach-Object { '{0,-34} {1}' -f $_.Key, $_.Value }
    $table | ForEach-Object { Write-Host $_ }
    if ($trouble) { Write-Host "Trouble while taking it away: $($trouble -join '; ')" }
    if ($left.Count) { Write-Host 'Run it again with -CleanUp to take away the rest.' }
    $file = if ($Rehearse) { 'rehearsal.txt' } elseif ($OnlyFullDrive) { 'result-full-drive.txt' } else { 'result.txt' }
    @("$(Get-Date -Format 'yyyy-MM-dd HH:mm')", $table) | Set-Content (Join-Path $place $file) -Encoding UTF8
}
if (@($results.Values | Where-Object { $_ -like 'FAILED*' -or $_ -like 'not run:*' }).Count) { exit 1 }
