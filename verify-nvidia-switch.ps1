$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $ErrorActionPreference = 'Continue'
    & cargo test live_nvidia_round_trip -- --ignored --nocapture *> (Join-Path $PSScriptRoot 'nvidia-switch-test.log')
    exit $LASTEXITCODE
} finally { Pop-Location }
