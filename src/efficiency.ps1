param([switch]$Enable)
$ErrorActionPreference='Stop'
$path=Join-Path $env:APPDATA 'RustyMonitor/efficiency-original.json'
$processor='54533251-82be-4824-96c1-47b60b740d00'
$settings=@('bc5038f7-23e0-4960-96da-33abaf5935ec','36687f9e-e3a5-4dbf-b1dc-15eb381c6863')
if($Enable){
    if(!(Test-Path $path)){
        $scheme=([regex]::Match((powercfg /getactivescheme | Out-String),'[a-fA-F0-9-]{36}')).Value
        if(!$scheme){throw 'Cannot identify active power plan'}
        $entries=@()
        foreach($setting in $settings){
            $text=powercfg /query $scheme $processor $setting | Out-String
            $values=[regex]::Matches($text,'0x[0-9a-fA-F]{8}')
            if($LASTEXITCODE -ne 0 -or $values.Count -lt 2){continue}
            $entries+=@{setting=$setting;ac=[Convert]::ToUInt32($values[$values.Count-2].Value.Substring(2),16);dc=[Convert]::ToUInt32($values[$values.Count-1].Value.Substring(2),16)}
        }
        $brightness=Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | Select-Object -First 1
        @{scheme=$scheme;entries=$entries;brightness=$brightness.CurrentBrightness} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $path
    }
    $saved=Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    foreach($entry in $saved.entries){
        $value=if($entry.setting -eq $settings[0]){80}else{80}
        powercfg /setacvalueindex $saved.scheme $processor $entry.setting $value | Out-Null
        if($LASTEXITCODE -ne 0){throw 'Cannot apply CPU efficiency setting'}
        powercfg /setdcvalueindex $saved.scheme $processor $entry.setting $value | Out-Null
        if($LASTEXITCODE -ne 0){throw 'Cannot apply CPU efficiency setting'}
    }
    if($null -ne $saved.brightness){Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction SilentlyContinue | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{Timeout=[uint32]0;Brightness=[byte]([Math]::Min(40,[int]$saved.brightness))} | Out-Null}
}else{
    if(!(Test-Path $path)){return}
    $saved=Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    foreach($entry in $saved.entries){
        powercfg /setacvalueindex $saved.scheme $processor $entry.setting $entry.ac | Out-Null
        if($LASTEXITCODE -ne 0){throw 'Cannot restore CPU AC setting'}
        powercfg /setdcvalueindex $saved.scheme $processor $entry.setting $entry.dc | Out-Null
        if($LASTEXITCODE -ne 0){throw 'Cannot restore CPU battery setting'}
    }
    if($null -ne $saved.brightness){Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction SilentlyContinue | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{Timeout=[uint32]0;Brightness=[byte]$saved.brightness} | Out-Null}
}
powercfg /setactive $saved.scheme | Out-Null
if($LASTEXITCODE -ne 0){throw 'Cannot activate power settings'}
if(!$Enable){Remove-Item -LiteralPath $path}
