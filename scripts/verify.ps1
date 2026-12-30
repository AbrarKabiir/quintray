# Runs the five checks from CLAUDE.md, side by side where they do not depend on each other.
# Usage: scripts\verify.ps1
$root = Split-Path $PSScriptRoot -Parent
$app = Join-Path $root 'apps\desktop'

# Clippy gets its own build folder. In a shared one it and `cargo test` wait for each other.
$lint = @(
    @('cargo fmt', 'cargo fmt --all -- --check'),
    @('cargo clippy', 'cargo clippy --workspace --all-targets --target-dir target/clippy -- -D warnings')
)

# Every test of `cargo test --workspace`, in three groups. A test that is in no list runs in the
# large group, so a new one cannot be forgotten.
# - Tests that start Office look at which programs are running, so they stay together. They mostly
#   wait, so they can run beside the others. Two groups that both keep the processor busy cannot.
# - Tests that measure a short time wait until everything else is done. Before that they would only
#   measure how busy the PC is.
# - The files that are made to do harm take several gigabytes, so they have the PC for themselves.
$waits = 'office_commands', 'office_found', 'office_pdf', 'office_safe', 'to_word'
$timed = 'pdf_check', 'pdf_pictures', 'process', 'queue'
$heavy = , 'attack_papers'
$all = (Get-ChildItem "$root\crates\*\tests\*.rs", "$root\apps\desktop\src-tauri\tests\*.rs" -ErrorAction SilentlyContinue).BaseName | Sort-Object -Unique
$pick = { param($tests) ($all | Where-Object { $_ -in $tests } | ForEach-Object { "--test $_" }) -join ' ' }
$others = $all | Where-Object { $_ -notin $waits + $timed + $heavy }
$rust = @(
    , @('cargo test', "cargo test --workspace --lib --bins $(& $pick $others) && cargo test --workspace --doc")
    , @('cargo test (Office)', "cargo test --workspace $(& $pick $waits)")
)
$quiet = @(
    @('cargo test (timed)', "cargo test --workspace $(& $pick $timed)"),
    @('cargo test (harmful)', "cargo test --workspace $(& $pick $heavy)")
)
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
    Start-Job -ScriptBlock $lane -ArgumentList $app, $web
)
# Built once and before the lanes, or they would wait for each other.
$build = & $lane $root @(, @('cargo build', 'cargo test --workspace --no-run'))
if ($build.Passed) {
    $jobs += $rust | ForEach-Object { Start-Job -ScriptBlock $lane -ArgumentList $root, @(, $_) }
}
$results = @($build) + @($jobs | Receive-Job -Wait -AutoRemoveJob)
if ($build.Passed) { $results += & $lane $root $quiet }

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

if ($results.Count -ne 9 -or $results.Passed -contains $false) { exit 1 }
