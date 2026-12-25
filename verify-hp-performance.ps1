$ErrorActionPreference='Continue'
$report=Join-Path $PSScriptRoot 'hp-performance-result.txt'
try {
    $results=@()
    try {
        $scriptPath=Join-Path $PSScriptRoot 'src/hp-performance.ps1'
        $results+=& powershell.exe -NoProfile -Command "& '$scriptPath' -Performance:`$true" 2>&1
    } finally {
        $results+=& powershell.exe -NoProfile -Command "& '$scriptPath' -Performance:`$false" 2>&1
    }
    $results | Set-Content -LiteralPath $report
} catch { $_.Exception.Message | Set-Content -LiteralPath $report;exit 1 }
