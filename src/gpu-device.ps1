param([bool]$Enable = $true)
$ErrorActionPreference = 'Stop'
try {
    $adapters = @(Get-PnpDevice -Class Display -PresentOnly | Where-Object { $_.InstanceId -like 'PCI\VEN_10DE*' })
    if ($adapters.Count -ne 1) { throw 'Automatic switching requires exactly one NVIDIA adapter.' }
    $device = $adapters[0]
    if (-not $Enable) {
        $intel = @(Get-PnpDevice -Class Display -PresentOnly | Where-Object { $_.InstanceId -like 'PCI\VEN_8086*' -and $_.Status -eq 'OK' })
        if ($intel.Count -eq 0) { throw 'Intel graphics is not ready. NVIDIA was left enabled.' }
    }
    $code = (Get-PnpDeviceProperty -InstanceId $device.InstanceId -KeyName DEVPKEY_Device_ProblemCode).Data
    $expected = if ($Enable) { 0 } else { 22 }
    if ($code -ne $expected) {
        $operation = if ($Enable) { '/enable-device' } else { '/disable-device' }
        $output = & pnputil.exe $operation $device.InstanceId 2>&1
        if ($LASTEXITCODE -ne 0) { throw ($output -join ' ') }
        for ($attempt = 0; $attempt -lt 20; $attempt++) {
            $code = (Get-PnpDeviceProperty -InstanceId $device.InstanceId -KeyName DEVPKEY_Device_ProblemCode).Data
            if ($code -eq $expected) { break }
            Start-Sleep -Milliseconds 250
        }
    }
    if ($code -ne $expected) { throw "Device state not confirmed (code $code). A restart may be required." }
    Write-Output ('NVIDIA ' + $(if ($Enable) { 'enabled' } else { 'disabled' }) + ' verified (code ' + $code + ')')
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
