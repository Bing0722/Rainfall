[CmdletBinding()]
param([ValidateRange(10,86400)][int]$Seconds=30)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo build --locked --release -p rainfall_ui --features desktop-test --example desktop_soak
    if ($LASTEXITCODE -ne 0) { throw "desktop_soak build failed" }
    $target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
    $dir = Join-Path $target ('desktop-soak/' + (Get-Date -Format yyyyMMdd-HHmmss-fff))
    New-Item -Path $dir -ItemType Directory | Out-Null
    $report = Join-Path $dir 'frames.log'
    $samples = Join-Path $dir 'samples.csv'
    $exe = Join-Path $target 'release/examples/desktop_soak.exe'
    $cores = [Environment]::ProcessorCount
    $os = [Environment]::OSVersion.VersionString
    "os=$os logical_processors=$cores seconds=$Seconds version=$(Get-Content VERSION)" | Tee-Object -FilePath (Join-Path $dir 'environment.log')
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $exe -ArgumentList "$Seconds" -PassThru -WindowStyle Hidden -RedirectStandardOutput $report -RedirectStandardError (Join-Path $dir 'errors.log')
    $lastTime = 0.0
    $lastCpu = 0.0
    while (-not $process.WaitForExit(1000)) {
        $process.Refresh()
        if ($process.HasExited) { break }
        $time = $clock.Elapsed.TotalSeconds
        $cpu = $process.TotalProcessorTime.TotalSeconds
        [pscustomobject]@{
            seconds = [math]::Round($time,3)
            working_bytes = $process.WorkingSet64
            handles = $process.HandleCount
            cpu_percent = [math]::Round(100*($cpu-$lastCpu)/($time-$lastTime)/$cores,2)
        } | Export-Csv -Path $samples -Append
        $lastTime = $time
        $lastCpu = $cpu
        if ($time -gt $Seconds+90) {
            $process.Kill()
            throw "Desktop test timed out. See $dir"
        }
    }
    $process.WaitForExit()
    if ($process.ExitCode -ne 0 -or !(Select-String -Path $report -Pattern 'fps=' -Quiet)) {
        throw "Desktop test failed. See $dir"
    }
    $rows = @(Import-Csv $samples | Where-Object { [double]$_.seconds -ge 5 })
    if ($rows.Count -lt 2) { throw 'Not enough samples' }
    $first = $rows[0]
    $last = $rows[-1]
    Get-Content $report
    [pscustomobject]@{
        PeakWorkingMB = ($rows | Measure-Object working_bytes -Maximum).Maximum/1e6
        GrowthMB = ([long]$last.working_bytes-[long]$first.working_bytes)/1e6
        FirstHandles = $first.handles
        LastHandles = $last.handles
        PeakHandles = ($rows | Measure-Object handles -Maximum).Maximum
        MeanCpuPercent = ($rows | Measure-Object cpu_percent -Average).Average
        PeakCpuPercent = ($rows | Measure-Object cpu_percent -Maximum).Maximum
        Output = $dir
    } | Tee-Object -FilePath (Join-Path $dir 'summary.log')
} finally {
    Pop-Location
}
