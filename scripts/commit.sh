#!/bin/sh
# Runs every check and commits only if all of them pass. The message comes from standard input.
set -e
cd "$(dirname "$0")/.."
message=$(cat)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1
git add -A
printf '%s\n' "$message" | git commit -q -F -
git log --oneline -1
