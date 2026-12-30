<#
Can a program get out to the network? Used by admin-checks.ps1, and tested by test-admin-checks.ps1.

The door that is tried is the router of this home network, because it answers. An address that never
answers looks the same with a firewall and without one. Nothing leaves the home network.
#>

# FFmpeg says so itself when it gets through. Its words for a failure are the same for every reason.
function Test-FFmpegOut($Program, $Address, $Port) {
    $said = cmd /d /c """$Program"" -hide_banner -v debug -timeout 3000000 -rw_timeout 3000000 -i tcp://${Address}:$Port 2>&1"
    if (-not ($said -match 'Starting connection attempt')) { throw "FFmpeg did not even try: $($said -join ' ')" }
    return [bool]($said -match 'Successfully connected to')
}

# The same door for a program that no rule names.
function Test-PowerShellOut($Address, $Port) {
    $client = New-Object Net.Sockets.TcpClient
    try { return $client.ConnectAsync($Address, $Port).Wait(3000) -and $client.Connected }
    catch { return $false }
    finally { $client.Dispose() }
}

# A door of the router that opens, or nothing.
function Find-Door($Program) {
    $routers = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric
    foreach ($router in @($routers.NextHop | Where-Object { $_ -and $_ -ne '0.0.0.0' } | Select-Object -Unique)) {
        foreach ($port in 80, 443, 53) {
            if ((Test-PowerShellOut $router $port) -and (Test-FFmpegOut $Program $router $port)) {
                return @{ address = $router; port = $port }
            }
        }
    }
}

# Nothing if the firewall surely blocks. Otherwise what is wrong, and never a pass.
function Get-WayOutTrouble([int]$Rules, [int]$Expected, [bool]$Before, [bool]$During, [bool]$Others) {
    if ($Rules -ne $Expected) { return "FAILED: $Rules of $Expected firewall rules are there" }
    if ($During) { return 'FAILED: the firewall lets it out' }
    if (-not $Before) { return 'not run: the router does not answer, so nobody can tell whether the firewall blocks' }
    if (-not $Others) { return 'not run: the router stopped answering, so nobody can tell whether the firewall blocks' }
}
