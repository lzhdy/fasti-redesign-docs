param(
    [int]$Seconds = 60,
    [int]$BusCapacity = 1024,
    [string]$OutputPath = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root

cargo build --release -p fasti-bench
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exe = Join-Path $root "target\release\fasti-bench.exe"
$startInfo = [System.Diagnostics.ProcessStartInfo]::new()
$startInfo.FileName = $exe
$startInfo.Arguments = "--mode soak --soak-seconds $Seconds --bus-capacity $BusCapacity"
$startInfo.WorkingDirectory = $root
$startInfo.UseShellExecute = $false
$startInfo.RedirectStandardOutput = $true
$startInfo.RedirectStandardError = $true
$startInfo.CreateNoWindow = $true

$process = [System.Diagnostics.Process]::new()
$process.StartInfo = $startInfo
if (-not $process.Start()) { throw "Failed to start soak benchmark." }
# Drain pipes continuously; otherwise long soak progress output can fill the buffer and block the child.
$stdoutTask = $process.StandardOutput.ReadToEndAsync()
$stderrTask = $process.StandardError.ReadToEndAsync()

$maxWorkingSet = [int64]0
$maxPrivateMemory = [int64]0
$samples = 0
$startedAt = Get-Date

while (-not $process.HasExited) {
    $process.Refresh()
    try {
        $maxWorkingSet = [Math]::Max($maxWorkingSet, $process.WorkingSet64)
        $maxPrivateMemory = [Math]::Max($maxPrivateMemory, $process.PrivateMemorySize64)
        $samples += 1
    } catch {
        # Process may exit between Refresh and property reads.
    }
    Start-Sleep -Milliseconds 250
}

$process.WaitForExit()
$stdout = $stdoutTask.GetAwaiter().GetResult()
$stderr = $stderrTask.GetAwaiter().GetResult()
if ($process.ExitCode -ne 0) {
    throw "Soak benchmark failed with exit code $($process.ExitCode): $stderr"
}

if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    $stamp = Get-Date -Format "yyyy-MM-dd-HHmmss"
    $OutputPath = Join-Path $root "benchmarks\soak-$stamp.txt"
}
$reportDir = Split-Path -Parent $OutputPath
New-Item -ItemType Directory -Force -Path $reportDir | Out-Null

$lines = @(
    "FasTI M3 soak report",
    "started_at=$($startedAt.ToString('o'))",
    "finished_at=$((Get-Date).ToString('o'))",
    "seconds=$Seconds",
    "bus_capacity=$BusCapacity",
    "memory_samples=$samples",
    "max_working_set_bytes=$maxWorkingSet",
    "max_private_memory_bytes=$maxPrivateMemory",
    "--- benchmark stdout ---",
    $stdout.TrimEnd(),
    "--- benchmark stderr ---"
)
if (-not [string]::IsNullOrWhiteSpace($stderr)) {
    $lines += $stderr.TrimEnd()
}
$lines | Set-Content -LiteralPath $OutputPath -Encoding utf8

Write-Output $OutputPath
Write-Output "max_working_set_bytes=$maxWorkingSet"
Write-Output "max_private_memory_bytes=$maxPrivateMemory"
exit 0
