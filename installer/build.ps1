param([string]$Compiler = (Join-Path $PSScriptRoot 'tools/compiler/ISCC.exe'))
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot)
try {
    cargo build --release --target-dir build-output
    if($LASTEXITCODE -ne 0){throw 'Rust release build failed. Exit PulsePanel first.'}
    dotnet publish sensor-helper/SensorHelper.csproj -c Release -r win-x64 --self-contained true -o installer/payload
    if($LASTEXITCODE -ne 0){throw 'Self-contained sensor publish failed'}
    Copy-Item build-output/release/pulse-panel.exe installer/payload/pulse-panel.exe -Force
    Copy-Item third-party/PresentMon.exe,third-party/PresentMon-LICENSE.txt installer/payload/ -Force
    & $Compiler installer/PulsePanel.iss
    if($LASTEXITCODE -ne 0){throw 'Installer compilation failed'}
} finally {Pop-Location}
