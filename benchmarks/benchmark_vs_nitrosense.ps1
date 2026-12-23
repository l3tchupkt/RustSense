<#
.SYNOPSIS
    Benchmarks actual live resource usage of RustSense vs Acer NitroSense.
    Does not fabricate numbers; reports only currently running processes.
#>
param(
    [int]$SampleSeconds = 5
)

function Measure-ProcessGroup {
    param([string]$Label, [string]$Pattern)
    $p1 = Get-Process | Where-Object { $_.ProcessName -match $Pattern }
    if (-not $p1) {
        return [pscustomobject]@{
            Group = $Label; Processes = 0; WorkingSetMB = 0; PrivateMB = 0; CpuDeltaSec = 0; Threads = 0
        }
    }
    $cpuStart = ($p1 | Measure-Object -Property CPU -Sum).Sum
    Start-Sleep -Seconds $SampleSeconds
    $p2 = Get-Process | Where-Object { $_.ProcessName -match $Pattern }
    $cpuEnd = ($p2 | Measure-Object -Property CPU -Sum).Sum
    [pscustomobject]@{
        Group        = $Label
        Processes    = $p2.Count
        WorkingSetMB = [math]::Round((($p2 | Measure-Object -Property WorkingSet64 -Sum).Sum / 1MB), 1)
        PrivateMB    = [math]::Round((($p2 | Measure-Object -Property PrivateMemorySize64 -Sum).Sum / 1MB), 1)
        CpuDeltaSec  = [math]::Round(($cpuEnd - $cpuStart), 3)
        Threads      = ($p2 | ForEach-Object { $_.Threads.Count } | Measure-Object -Sum).Sum
    }
}

Write-Host "Sampling each process group for $SampleSeconds seconds..."
$results = @(
    Measure-ProcessGroup -Label "RustSense UI" -Pattern "^rustsense$"
    Measure-ProcessGroup -Label "RustSense Service" -Pattern "^rustsense-service$"
    Measure-ProcessGroup -Label "NitroSense UI" -Pattern "^NitroSense$"
    Measure-ProcessGroup -Label "Full Acer Stack" -Pattern "^(NitroSense|AcerAgent|AcerCentral|AcerHardware|AcerLighting|AcerSysMonitor|AcerSysHardware|AcerSystemCentral|AcerQAAgent|AcerCCAgent|AcerDIAgent|AQAUserPS|ACCUserPS|AcerService|AcerEZ)"
)
$results | Format-Table -AutoSize

