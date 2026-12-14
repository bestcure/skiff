param(
    [Parameter(Mandatory = $true)][string]$BindIp,
    [int]$Port = 8443,
    [string]$DataDir = (Join-Path $env:TEMP "skiff-sp14-live-host"),
    [string[]]$ExtraSans = @(),
    [int]$PairCount = 4,
    [switch]$SelfTestExitAfterHealthCheck
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..\..")).Path
$envScript = Join-Path $repoRoot "scripts\env-msvc.ps1"
if (Test-Path -LiteralPath $envScript) { . $envScript }

function Quote-Win32Arg([string]$Arg) {
    if ($null -eq $Arg) { return '""' }
    if ($Arg.Length -gt 0 -and $Arg -notmatch '[\s"]') { return $Arg }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('"')
    $bsCount = 0
    for ($i = 0; $i -lt $Arg.Length; $i++) {
        $ch = $Arg[$i]
        if ($ch -eq '\') {
            $bsCount++
        } elseif ($ch -eq '"') {
            [void]$sb.Append(('\' * ($bsCount * 2 + 1)))
            [void]$sb.Append('"')
            $bsCount = 0
        } else {
            if ($bsCount -gt 0) {
                [void]$sb.Append(('\' * $bsCount))
                $bsCount = 0
            }
            [void]$sb.Append($ch)
        }
    }
    if ($bsCount -gt 0) { [void]$sb.Append(('\' * ($bsCount * 2))) }
    [void]$sb.Append('"')
    return $sb.ToString()
}

# 1. Port conflict check BEFORE touching owned run directory
$tcpProps = [System.Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties()
$inUse = $tcpProps.GetActiveTcpListeners() | Where-Object {
    $_.Port -eq $Port -and ($_.Address.ToString() -eq $BindIp -or $_.Address.ToString() -eq "0.0.0.0" -or $_.Address.ToString() -eq "::")
}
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
if (-not (Test-Path -LiteralPath $exe)) { throw "sp14_host.exe not found at $exe" }

# 3. Create uniquely owned disposable run subdirectory (NEVER delete caller-supplied $DataDir directly!)
if (-not (Test-Path -LiteralPath $DataDir)) {
    New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
}
$baseFull = (Resolve-Path -LiteralPath $DataDir).Path
$runTag = "skiff-run-" + [Guid]::NewGuid().ToString("N").Substring(0, 12)
$runDir = Join-Path $baseFull $runTag
if (Test-Path -LiteralPath $runDir) {
    throw "Owned run directory already existed unexpectedly: $runDir"
}
New-Item -ItemType Directory -Force -Path $runDir | Out-Null

$argsList = @("--remote-bind", $BindIp, "--port", $Port.ToString(), "--data-dir", $runDir, "--pair-count", $PairCount.ToString())
foreach ($san in $ExtraSans) { $argsList += @("--san", $san) }
$argLine = ($argsList | ForEach-Object { Quote-Win32Arg $_ }) -join ' '

Write-Host ""
Write-Host "Launching Skiff SP-14 Windows Host (Explicit Private/Tailnet Bind ONLY; Public Funnel DISABLED)..."
Write-Host "Owned disposable workspace: $runDir"
Write-Host "Target URL for MacBook / iPhone: https://${BindIp}:${Port}"
if (-not $SelfTestExitAfterHealthCheck) {
    Write-Host "Stop with Ctrl+C when finished."
}
Write-Host ""

$stdoutLog = Join-Path $runDir "host-stdout.log"
$stderrLog = Join-Path $runDir "host-stderr.log"
$proc = Start-Process -FilePath $exe -ArgumentList $argLine -NoNewWindow -PassThru -RedirectStandardOutput $stdoutLog -RedirectStandardError $stderrLog

try {
    # 4. Wait for startup & verify TCP listener endpoint health check
    $ready = $false
    for ($i = 0; $i -lt 40; $i++) {
        if ($proc.HasExited) {
            if (Test-Path -LiteralPath $stderrLog) { Get-Content -LiteralPath $stderrLog -Encoding UTF8 -ErrorAction SilentlyContinue }
            throw "sp14_host exited prematurely (exit=$($proc.ExitCode))"
        }
        Start-Sleep -Milliseconds 250
        if (Test-Path -LiteralPath $stdoutLog) {
            $txt = Get-Content -Raw -LiteralPath $stdoutLog -Encoding UTF8 -ErrorAction SilentlyContinue
            if ($txt -match "Press Ctrl\+C to stop host cleanly") {
                $ready = $true
                break
            }
        }
    }
    if (-not $ready) { throw "Timed out waiting for sp14_host startup banner" }

    $tcpCheck = New-Object System.Net.Sockets.TcpClient
    try {
        $tcpCheck.Connect($BindIp, $Port)
        $tcpCheck.Close()
        Write-Host "[HEALTHCHECK] TCP endpoint ${BindIp}:${Port} reachable."
    } catch {
        throw "Health check failed connecting to ${BindIp}:${Port}: $_"
    }

    Get-Content -LiteralPath $stdoutLog -Encoding UTF8
    if ($SelfTestExitAfterHealthCheck) {
        Write-Host "[SELF-TEST] Health check passed; stopping sp14_host cleanly..."
    } else {
        Write-Host ""
        Write-Host "Host active (PID=$($proc.Id)). Press Ctrl+C in this window or close when done..."
        Wait-Process -Id $proc.Id
    }
} finally {
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        try { $proc.WaitForExit(3000) | Out-Null } catch {}
    }
    $resolvedRun = (Resolve-Path -LiteralPath $runDir -ErrorAction SilentlyContinue)
    if ($resolvedRun) {
        $resolvedPath = $resolvedRun.Path
        $leaf = Split-Path -Leaf $resolvedPath
        if ((Split-Path -Parent $resolvedPath) -eq $baseFull -and $leaf -eq $runTag -and $leaf.StartsWith("skiff-run-")) {
            Write-Host ""
            Write-Host "Host stopped. Removing owned disposable directory $resolvedPath (caller $baseFull preserved)..."
            try {
                Remove-Item -LiteralPath $resolvedPath -Recurse -Force -ErrorAction Stop
            } catch {
                Write-Warning "Failed removing owned disposable directory ${resolvedPath}: $_"
            }
        } else {
            Write-Warning "Refused cleanup: ownership guard mismatch for $resolvedPath"
        }
    }
}
