# Puts Anki's own library in <dev>\tools\anki-check, beside this repository. Only a test uses it, to
# prove that Anki accepts our files. It is no part of Quintray and nothing of it is ever committed.
# pip refuses every file whose SHA-256 is not in the list.
param([string]$Tools = (Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) 'tools'))
$ErrorActionPreference = 'Stop'
$folder = Join-Path $Tools 'anki-check\env'
$python = Join-Path $folder 'Scripts\python.exe'
if (-not (Test-Path $python)) {
    python -m venv $folder
    if ($LASTEXITCODE -ne 0) { throw 'This needs Python 3.12 or newer.' }
}
& $python -m pip install --quiet --disable-pip-version-check --require-hashes --only-binary :all: -r (Join-Path $PSScriptRoot 'anki-requirements.txt')
if ($LASTEXITCODE -ne 0) { throw 'The library could not be installed.' }
& $python -m pip show anki | Select-Object -First 2
