# Read-only, operator-run resource sampler. No elevation, process changes,
# personal file paths, telemetry, or automatic pass/fail claims.
[CmdletBinding()]
param(
    [ValidateRange(10, 1800)][int]$Seconds = 120,
    [ValidateRange(1, 10)][int]$Interval = 2
)

$ErrorActionPreference = 'Stop'
$cores = [Math]::Max(1, [Environment]::ProcessorCount)
$clock = [System.Diagnostics.Stopwatch]::StartNew()
$previous = @{}
$previousAt = $null
$rows = [System.Collections.Generic.List[object]]::new()
Write-Host "Sampling DesktopUI and same-name helpers for $Seconds seconds. Exercise the dock or leave it idle."
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    $at = $clock.Elapsed.TotalSeconds
    $processes = @(Get-Process -Name DesktopUI -ErrorAction SilentlyContinue)
    $current = @{}
    $cpuDelta = 0.0
    $working = 0L
    $private = 0L
    $handles = 0L
    foreach ($process in $processes) {
        try {
            # PID + start time prevents a restarted process being interpreted
            # as the previous CPU counter. Do not record either identifier.
            $key = "$($process.Id):$($process.StartTime.Ticks)"
            $used = [double]$process.TotalProcessorTime.TotalSeconds
            $current[$key] = $used
            if ($previous.ContainsKey($key)) {
                $cpuDelta += [Math]::Max(0, ($used - $previous[$key]))
            }
            $working += [long]$process.WorkingSet64
            $private += [long]$process.PrivateMemorySize64
            $handles += [long]$process.HandleCount
        } catch {
            # Process exited while sampling or could not be read.
            continue
        }
    }
    if ($null -ne $previousAt -and $at -gt $previousAt) {
        $rows.Add([pscustomobject]@{
            Second = [Math]::Round($at, 1)
            CpuPercent = [Math]::Round(100 * $cpuDelta / ($at - $previousAt) / $cores, 2)
            WorkingSetMiB = [Math]::Round($working / 1MB, 1)
            PrivateMiB = [Math]::Round($private / 1MB, 1)
            Handles = $handles
            Processes = $current.Count
        })
    }
    $previous = $current
    $previousAt = $at
    $remaining = $Seconds - $clock.Elapsed.TotalSeconds
    if ($remaining -gt 0) {
        Start-Sleep -Milliseconds ([int]([Math]::Min($Interval, $remaining) * 1000))
    }
}
$rows | Format-Table -AutoSize
if ($rows.Count -gt 0) {
    $first = $rows[0]
    $last = $rows[$rows.Count - 1]
    $cpu = $rows | Measure-Object -Property CpuPercent -Average -Maximum
    Write-Host ("Mean CPU: {0:N2}% | Peak sampled CPU: {1:N2}%" -f $cpu.Average, $cpu.Maximum)
    Write-Host ("Private memory change: {0:N1} MiB | Handle change: {1}" -f ($last.PrivateMiB - $first.PrivateMiB), ($last.Handles - $first.Handles))
    if (@($rows | Where-Object Processes -eq 0).Count -gt 0) {
        Write-Warning "DesktopUI was absent in some samples. Restarted or unreadable processes can undercount CPU."
    }
    Write-Host "Resource samples are not FPS or GPU measurements. Compare equivalent before/after runs after warm-up."
}
