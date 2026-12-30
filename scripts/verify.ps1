# Runs the five checks from CLAUDE.md, side by side where they do not depend on each other.
# Usage: scripts\verify.ps1
$root = Split-Path $PSScriptRoot -Parent
$app = Join-Path $root 'apps\desktop'

# Clippy gets its own build folder. In a shared one it and `cargo test` wait for each other.
$lint = @(
    @('cargo fmt', 'cargo fmt --all -- --check'),
    @('cargo clippy', 'cargo clippy --workspace --all-targets --target-dir target/clippy -- -D warnings')
)
$rust = @(, @('cargo test', 'cargo test --workspace'))
$web = @(
    @('npm run check', 'npm run check'),
    @('npm test', 'npm test')
)

$lane = {
    param($folder, $checks)
    foreach ($check in $checks) {
        $clock = [Diagnostics.Stopwatch]::StartNew()
        # cmd joins the two output streams, which PowerShell 5 would turn into error records.
        $said = cmd /d /c "cd /d ""$folder"" && $($check[1]) 2>&1"
        [pscustomobject]@{
            Check   = $check[0]
            Passed  = $LASTEXITCODE -eq 0
            Seconds = [math]::Round($clock.Elapsed.TotalSeconds)
            Said    = $said -join "`n"
        }
    }
}

$jobs = @(
    Start-Job -ScriptBlock $lane -ArgumentList $root, $lint
    Start-Job -ScriptBlock $lane -ArgumentList $root, $rust
    Start-Job -ScriptBlock $lane -ArgumentList $app, $web
)
$results = $jobs | Receive-Job -Wait -AutoRemoveJob

foreach ($result in $results) {
    $lines = $result.Said -split "`n"
    # A pass needs only its summary lines. A failure is shown in full.
    if ($result.Passed) {
        $lines = $lines | Where-Object { $_ -match '^\s+Running |^test result: .* [1-9]\d* passed|^\s+Tests |^\s+\d+ (passed|skipped)|^Checked|^\s+Finished' }
    }
    Write-Output "`n--- $($result.Check) ---"
    Write-Output $lines
}
Write-Output ''
Write-Output ($results | Format-Table Check, Passed, Seconds -AutoSize | Out-String).Trim()

if ($results.Count -ne 5 -or $results.Passed -contains $false) { exit 1 }
