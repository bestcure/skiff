$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

# Regression tests for start-windows-host.ps1 (`CDX-W4R4-003` & `CDX-W4R4-004`):
# - Caller -DataDir with spaces + Korean characters and pre-existing user files is preserved across BOTH normal exit and failure.
# - Process arguments survive spaces + Korean path quoting cleanly and pass healthcheck.
# - Port conflict fails before creating leftover run dirs and preserves caller files.

$kitDir = $PSScriptRoot
$launcher = Join-Path $kitDir "start-windows-host.ps1"
$baseDir = Join-Path $env:TEMP ("skiff launcher 테스트 dir " + [Guid]::NewGuid().ToString("N").Substring(0, 8))
$sentinel = Join-Path $baseDir "user-sentinel.txt"

New-Item -ItemType Directory -Force -Path $baseDir | Out-Null
[System.IO.File]::WriteAllText($sentinel, "MUST_BE_PRESERVED_USER_DATA_한국어`n", [System.Text.UTF8Encoding]::new($false))

try {
    # Pick an ephemeral free port then test normal startup + self-test cleanup
    $probeListener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
    $probeListener.Start()
    $freePort = ($probeListener.LocalEndpoint).Port
    $probeListener.Stop()

    Write-Host "1. Launching start-windows-host.ps1 with space+Korean DataDir on free port $freePort..."
    & powershell -ExecutionPolicy Bypass -File $launcher -BindIp 127.0.0.1 -Port $freePort -DataDir $baseDir -PairCount 2 -SelfTestExitAfterHealthCheck
    if ($LASTEXITCODE -ne 0) { throw "Launcher failed normal startup with space+Korean DataDir (exit=$LASTEXITCODE)" }

    if (-not (Test-Path -LiteralPath $sentinel)) { throw "Caller sentinel file was deleted on clean exit!" }
    $sentinelBody = Get-Content -Raw -LiteralPath $sentinel -Encoding UTF8
    if ($sentinelBody -notmatch "MUST_BE_PRESERVED_USER_DATA") { throw "Caller sentinel file content corrupted!" }
    $leftovers = @(Get-ChildItem -LiteralPath $baseDir -Directory -Filter "skiff-run-*" -ErrorAction SilentlyContinue)
    if ($leftovers.Count -ne 0) { throw "Owned skiff-run-* dir not cleaned up after normal exit: $($leftovers.Count)" }
    Write-Host "PASS: Space+Korean DataDir launched cleanly, preserved user-sentinel.txt, and removed owned skiff-run-* dir."

    # 2. Force port conflict failure while listener holds port -> verify error exit AND user-sentinel.txt preserved!
    $busyListener = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
    $busyListener.Start()
    $busyPort = ($busyListener.LocalEndpoint).Port
    Write-Host "2. Testing port conflict failure preservation on busy port $busyPort..."
    try {
        $failOut = cmd /c "powershell -ExecutionPolicy Bypass -File `"$launcher`" -BindIp 127.0.0.1 -Port $busyPort -DataDir `"$baseDir`" 2>&1"
        if ($LASTEXITCODE -eq 0) { throw "Expected launcher to fail on busy port $busyPort!" }
    } finally {
        $busyListener.Stop()
    }

    if (-not (Test-Path -LiteralPath $sentinel)) { throw "Caller sentinel file was deleted during error exit!" }
    $leftoversFail = @(Get-ChildItem -LiteralPath $baseDir -Directory -Filter "skiff-run-*" -ErrorAction SilentlyContinue)
    if ($leftoversFail.Count -ne 0) { throw "Owned skiff-run-* dir leaked after port conflict failure!" }
    Write-Host "PASS: Port conflict rejected without touching caller DataDir or sentinel file."
    Write-Host "SP14_WINDOWS_LAUNCHER_ALL_PASS"
} finally {
    if (Test-Path -LiteralPath $baseDir) {
        Remove-Item -LiteralPath $baseDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
