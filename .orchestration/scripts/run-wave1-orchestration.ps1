param(
    [string]$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path,
    [string]$CandidateSha = "abd7f23eb4db8a357cadc08b76ab62e4e765296a",
    [string]$OutDir = (Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..")).Path "reports\wave1-abd7f23")
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Output "=== [1/3] PREFLIGHT ==="
& (Join-Path $PSScriptRoot "verify-orchestration-prereqs.ps1") -RepoRoot $RepoRoot -CandidateSha $CandidateSha -OutDir $OutDir
if ($LASTEXITCODE -ne 0) {
    throw "Preflight failed; aborting sequential orchestration."
}

Write-Output "=== [2/3] CODEX INDEPENDENT REVIEW (SEQUENTIAL) ==="
$ErrorActionPreference = "Continue"
& (Join-Path $PSScriptRoot "invoke-codex-review.ps1") -RepoRoot $RepoRoot -CandidateSha $CandidateSha -OutDir (Join-Path $OutDir "codex")
$codexExit = $LASTEXITCODE
$ErrorActionPreference = "Stop"

Write-Output "=== [3/3] CLAUDE CODE INDEPENDENT VERIFICATION (SEQUENTIAL) ==="
$ErrorActionPreference = "Continue"
& (Join-Path $PSScriptRoot "invoke-claude-verify.ps1") -RepoRoot $RepoRoot -CandidateSha $CandidateSha -OutDir (Join-Path $OutDir "claude")
$claudeExit = $LASTEXITCODE
$ErrorActionPreference = "Stop"

$runSummary = [ordered]@{
    executed_at = (Get-Date).ToString("o")
    candidate_sha = $CandidateSha
    preflight_path = (Join-Path $OutDir "preflight.json")
    codex_exit = $codexExit
    codex_meta_path = (Join-Path $OutDir "codex\meta.json")
    claude_exit = $claudeExit
    claude_meta_path = (Join-Path $OutDir "claude\meta.json")
}
Write-Utf8NoBom -Path (Join-Path $OutDir "orchestration-run.json") -Content ($runSummary | ConvertTo-Json -Depth 5)

Write-Output "ORCHESTRATION_COMPLETE codex_exit=$codexExit claude_exit=$claudeExit"
