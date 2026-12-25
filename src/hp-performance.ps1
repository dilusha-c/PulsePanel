param([bool]$Performance = $false)
$ErrorActionPreference='Stop'
try {
    $boards=@(Get-WmiObject Win32_BaseBoard)
    if (-not ($boards | Where-Object {$_.Product -eq '8DCD'})) {throw 'HP mode control is only validated for board 8DCD.'}
    $interface=Get-WmiObject -Namespace root\wmi -Class hpqBIntM | Where-Object {$_.InstanceName -like 'ACPI\PNP0C14*'} | Select-Object -First 1
    if (-not $interface){throw 'HP firmware interface unavailable'}
    $inputClass=[wmiclass]'\\.\root\wmi:hpqBDataIn'
    $data=$inputClass.CreateInstance()
    $data.Sign=[byte[]](0x53,0x45,0x43,0x55)
    $data.Command=[uint32]0x20008
    $data.CommandType=[uint32]0x1A
    $data.Size=[uint32]4
    $mode=if($Performance){0x31}else{0x30}
    $data.hpqBData=[byte[]](0xFF,$mode,0,0)
    $parameters=$interface.psbase.GetMethodParameters('hpqBIOSInt4')
    $parameters.InData=$data
    $output=$interface.psbase.InvokeMethod('hpqBIOSInt4',$parameters,$null)
    if($output.OutData.rwReturnCode -ne 0){throw ('HP firmware rejected mode: '+$output.OutData.rwReturnCode)}
    Write-Output ('HP firmware accepted '+$(if($Performance){'Performance'}else{'Default/Balanced'})+' request; independent mode readback unavailable')
} catch {[Console]::Error.WriteLine($_.Exception.Message);exit 1}
