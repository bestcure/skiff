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

Write-Host "Building SP-14 host binary (Release)..."
$manifest = Join-Path $repoRoot "spikes\m0\SP-14\Cargo.toml"
cargo build --release --bin sp14_host --manifest-path $manifest
if ($LASTEXITCODE -ne 0) { throw "Failed building sp14_host" }

$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repoRoot "spikes\m0\SP-14\target" }
$exe = Join-Path $targetDir "release\sp14_host.exe"
if (-not (Test-Path $exe)) { throw "sp14_host.exe not found at $exe" }

New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
$argsList = @("--remote-bind", $BindIp, "--port", $Port.ToString(), "--data-dir", $DataDir, "--pair-count", $PairCount.ToString())
foreach ($san in $ExtraSans) { $argsList += @("--san", $san) }

Write-Host ""
Write-Host "Launching Skiff SP-14 Windows Host (Explicit Private/Tailnet Bind ONLY; Public Funnel DISABLED)..."
Write-Host "Target URL for MacBook / iPhone: https://${BindIp}:${Port}"
Write-Host "Stop with Ctrl+C when finished, then remove temp dir: Remove-Item -Recurse -Force '$DataDir'"
Write-Host ""

try {
    & $exe @argsList
} finally {
    Write-Host ""
    Write-Host "Host exited. To remove disposable DB/cert fixtures run:"
    Write-Host "  Remove-Item -Recurse -Force `"$DataDir`""
}
