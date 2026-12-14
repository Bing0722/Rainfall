[CmdletBinding()]
param([switch]$Unlimited)
$ErrorActionPreference = 'Stop'
function Wait-FixtureMarker($Process, $Marker) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while (-not [IO.File]::Exists((Join-Path $dir $Marker))) {
        if ($Process.HasExited -or $timer.Elapsed.TotalSeconds -gt 60) {
            throw "Missing $Marker. See $dir"
        }
        Start-Sleep -Milliseconds 10
    }
}
Push-Location (Split-Path -Parent $PSScriptRoot)
$client = $server = $null
try {
    if ([Environment]::ProcessorCount -lt 4) { throw 'Requires four logical processors' }
    cargo build --locked --release --features desktop-test --example desktop_cpu
    if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
    $target = (cargo metadata --format-version 1 --no-deps | ConvertFrom-Json).target_directory
    $dir = Join-Path $target ('desktop-cpu/' + [guid]::NewGuid())
    New-Item -Path $dir -ItemType Directory | Out-Null
    $options = @{
        FilePath = Join-Path $target 'release/examples/desktop_cpu.exe'
        PassThru = $true
        WindowStyle = 'Hidden'
        WorkingDirectory = $dir
    }
    $mode = if ($Unlimited) { 'unlimited' } else { 'limited' }
    $server = Start-Process @options -ArgumentList $mode -RedirectStandardError (Join-Path $dir 'server.log')
    Wait-FixtureMarker $server port
    $client = Start-Process @options -ArgumentList client -RedirectStandardError (Join-Path $dir 'client.log')
    $client.ProcessorAffinity = [IntPtr]15
    Start-Sleep -Seconds 2
    $client.Refresh()
    if ($client.ProcessorAffinity.ToInt64() -ne 15) { throw 'Affinity mismatch' }
    $baseline = $client.TotalProcessorTime.TotalSeconds
    $timer = [Diagnostics.Stopwatch]::StartNew()
    [IO.File]::WriteAllText((Join-Path $dir 'go'), '')
    Wait-FixtureMarker $client done
    $seconds = $timer.Elapsed.TotalSeconds
    $client.Refresh()
    $cpu = $client.TotalProcessorTime.TotalSeconds - $baseline
    [IO.File]::WriteAllText((Join-Path $dir 'verify'), '')
    if (-not $client.WaitForExit(60000) -or $client.ExitCode -ne 0) { throw "Verification failed. See $dir" }
    [pscustomobject]@{
        Version = Get-Content VERSION
        OS = [Environment]::OSVersion.VersionString
        HostProcessors = [Environment]::ProcessorCount
        Mode = $mode
        ElapsedSeconds = $seconds
        MBps = 1GB / 1e6 / $seconds
        CpuSeconds = $cpu
        FourLogicalCpuPercent = 100 * $cpu / (4 * $seconds)
        Output = $dir
    } | Tee-Object -FilePath (Join-Path $dir 'summary.log')
} finally {
    foreach ($child in @($client,$server)) {
        if ($child -and -not $child.HasExited) { $child.Kill() }
    }
    Pop-Location
}
