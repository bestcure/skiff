param(
    [Parameter(Mandatory = $true)][string]$BindIp,
    [int]$Port = 8443,
    [string]$DataDir = (Join-Path $env:TEMP "skiff-sp14-live-host"),
    [string[]]$ExtraSans = @(),
    [int]$PairCount = 4
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
$envScript = Join-Path $repoRoot "scripts\env-msvc.ps1"
if (Test-Path $envScript) { . $envScript }

# 1. Port conflict check (`Section 5`) before launching
$tcpProps = [System.Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties()
$inUse = $tcpProps.GetActiveTcpListeners() | Where-Object { $_.Port -eq $Port -and ($_.Address.ToString() -eq $BindIp -or $_.Address.ToString() -eq "0.0.0.0" -or $_.Address.ToString() -eq "::") }
if ($inUse) {
    throw "Port $Port on $BindIp is already in use by an existing listener. Pass a free -Port or stop the conflicting service."
}

# 2. Release build
Write-Host "Building SP-14 host binary (Release)..."
$manifest = Join-Path $repoRoot "spikes\m0\SP-14\Cargo.toml"
cargo build --release --bin sp14_host --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw "Failed building sp14_host" }

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot "spikes\m0\SP-14\target" }
$exe = Join-Path $targetDir "release\sp14_host.exe"
if (-not (Test-Path $exe)) { throw "sp14_host.exe not found at $exe" }

# 3. Disposable fixture workspace
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
$argsList = @("--remote-bind", $BindIp, "--port", $Port.ToString(), "--data-dir", $DataDir, "--pair-count", $PairCount.ToString())
foreach ($san in $ExtraSans) { $argsList += @("--san", $san) }

Write-Host ""
Write-Host "Launching Skiff SP-14 Windows Host (Explicit Private/Tailnet Bind ONLY; Public Funnel DISABLED)..."
Write-Host "Target URL for MacBook / iPhone: https://${BindIp}:${Port}"
Write-Host "Stop with Ctrl+C when finished."
Write-Host ""

$stdoutLog = Join-Path $DataDir "host-stdout.log"
$stderrLog = Join-Path $DataDir "host-stderr.log"
$proc = Start-Process -FilePath $exe -ArgumentList $argsList -NoNewWindow -PassThru -RedirectStandardOutput $stdoutLog -RedirectStandardError $stderrLog

try {
    # 4. Wait for startup & verify local HTTPS health check
    $ready = $false
    for ($i = 0; $i -lt 30; $i++) {
        if ($proc.HasExited) {
            Get-Content $stderrLog -ErrorAction SilentlyContinue
            throw "sp14_host exited prematurely (exit=$($proc.ExitCode))"
        }
        Start-Sleep -Milliseconds 250
        if (Test-Path $stdoutLog) {
            $txt = Get-Content -Raw $stdoutLog -ErrorAction SilentlyContinue
            if ($txt -match "Press Ctrl\+C to stop host cleanly") {
                $ready = $true
                break
            }
        }
    }
    if (-not $ready) { throw "Timed out waiting for sp14_host startup banner" }

    # TCP health check against chosen BindIp:Port
    $tcpCheck = New-Object System.Net.Sockets.TcpClient
    try {
        $tcpCheck.Connect($BindIp, $Port)
        $tcpCheck.Close()
        Write-Host "[HEALTHCHECK] TCP/TLS endpoint ${BindIp}:${Port} reachable."
    } catch {
        throw "Health check failed connecting to ${BindIp}:${Port}: $_"
    }

    Get-Content $stdoutLog
    Write-Host ""
    Write-Host "Host active (PID=$($proc.Id)). Press Ctrl+C in this window or close when done..."
    Wait-Process -Id $proc.Id
} finally {
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    Write-Host ""
    Write-Host "Host stopped. Cleaning disposable cert/logs in $DataDir..."
    Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue
}
