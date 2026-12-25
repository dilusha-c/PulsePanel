param([switch]$TestMax)
$ErrorActionPreference = 'Stop'
$report = Join-Path $PSScriptRoot 'fan-support-result.json'
try {
    $interface = Get-WmiObject -Namespace root\wmi -Class hpqBIntM | Where-Object { $_.InstanceName -like 'ACPI\PNP0C14*' } | Select-Object -First 1
    if (-not $interface) { throw 'HP BIOS interface unavailable' }
    $results = foreach ($query in @(@('FanCount',0x10,4),@('MaximumFanStatus',0x26,4),@('FanLevels',0x2D,128))) {
        $inputClass = [wmiclass]'\\.\root\wmi:hpqBDataIn'
        $data = $inputClass.CreateInstance()
        $data.Sign = [byte[]](0x53,0x45,0x43,0x55)
        $data.Command = [uint32]0x20008
        $data.CommandType = [uint32]$query[1]
        $data.Size = [uint32]4
        $data.hpqBData = [byte[]](0,0,0,0)
        $method = 'hpqBIOSInt' + $query[2]
        $parameters = $interface.psbase.GetMethodParameters($method)
        $parameters.InData = $data
        $output = $interface.psbase.InvokeMethod($method,$parameters,$null)
        [pscustomobject]@{Query=$query[0];ReturnCode=$output.OutData.rwReturnCode;Data=@($output.OutData.Data)}
    }
    if ($TestMax) {
        $originalMax = [byte]($results | Where-Object {$_.Query -eq 'MaximumFanStatus'}).Data[0]
        try {
            $data.CommandType = [uint32]0x27
            $data.hpqBData = [byte[]](1,0,0,0)
            $parameters = $interface.psbase.GetMethodParameters('hpqBIOSInt4')
            $parameters.InData = $data
            $setResult = $interface.psbase.InvokeMethod('hpqBIOSInt4',$parameters,$null)
            if ($setResult.OutData.rwReturnCode -ne 0) { throw ('Maximum-fan write rejected: ' + $setResult.OutData.rwReturnCode) }
            Start-Sleep -Seconds 4
            $data.CommandType = [uint32]0x26
            $data.hpqBData = [byte[]](0,0,0,0)
            $parameters.InData = $data
            $readResult = $interface.psbase.InvokeMethod('hpqBIOSInt4',$parameters,$null)
            $results += [pscustomobject]@{Query='MaxWriteReadback';ReturnCode=$readResult.OutData.rwReturnCode;Data=@($readResult.OutData.Data)}
        } finally {
            $data.CommandType = [uint32]0x27
            $data.hpqBData = [byte[]]($originalMax,0,0,0)
            $parameters.InData = $data
            $restore = $interface.psbase.InvokeMethod('hpqBIOSInt4',$parameters,$null)
            if ($restore.OutData.rwReturnCode -ne 0) { throw 'Cannot confirm restoration of original maximum-fan setting' }
            $data.CommandType = [uint32]0x26
            $data.hpqBData = [byte[]](0,0,0,0)
            $parameters.InData = $data
            $restored = $interface.psbase.InvokeMethod('hpqBIOSInt4',$parameters,$null)
            $results += [pscustomobject]@{Query='RestoredMaxStatus';ReturnCode=$restored.OutData.rwReturnCode;Data=@($restored.OutData.Data)}
        }
    }
    $results | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $report
} catch {
    @{Error=$_.Exception.Message} | ConvertTo-Json | Set-Content -LiteralPath $report
    exit 1
}
