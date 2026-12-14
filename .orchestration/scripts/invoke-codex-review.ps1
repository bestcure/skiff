param(
    [string]$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path,
    [Parameter(Mandatory = $true)][string]$CandidateSha,
    [string]$PromptFile = (Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..")).Path "prompts\codex-wave1-review.md"),
    [Parameter(Mandatory = $true)][string]$OutDir,
    [int]$TimeoutSeconds = 600,
    [switch]$KeepWorktree
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$shortSha = $CandidateSha.Substring(0, 7)
$worktreePath = Join-Path $RepoRoot ".orchestration\worktrees\codex-$shortSha"

$rawReport = Join-Path $OutDir "raw-report.md"
$rawEvents = Join-Path $OutDir "raw-events.jsonl"
$rawStderr = Join-Path $OutDir "raw-stderr.log"
$metaFile = Join-Path $OutDir "meta.json"

$actualSha = $null
$procRes = $null
$dirtyStatus = ""

try {
    $actualSha = New-IsolatedWorktree -RepoRoot $RepoRoot -Sha $CandidateSha -WorktreePath $worktreePath
    $nodeExe = Resolve-NodeExe
    $codexJs = Resolve-CodexNodeEntry

    $promptText = [System.IO.File]::ReadAllText($PromptFile, (Get-Utf8NoBomEncoding))
    $promptText = $promptText.Replace("{{CANDIDATE_SHA}}", $CandidateSha)

    # Non-bypass read-only headless invocation; prompt via stdin
    $procRes = Invoke-ProcessWithTimeout `
        -FilePath $nodeExe `
        -ArgumentList @(
            $codexJs, "exec",
            "--ephemeral",
            "-s", "read-only",
            "-C", $worktreePath,
            "--json",
            "-o", $rawReport,
            "-"
        ) `
        -WorkingDirectory $worktreePath `
        -TimeoutSeconds $TimeoutSeconds `
        -StdinText $promptText `
        -StdoutFile $rawEvents `
        -StderrFile $rawStderr

    $dirtyStatus = ((& git -C $worktreePath status --porcelain) | Out-String).Trim()
}
finally {
    if (-not $KeepWorktree) {
        Remove-IsolatedWorktree -RepoRoot $RepoRoot -WorktreePath $worktreePath
    }
}

$reportExists = Test-Path $rawReport
$meta = [ordered]@{
    agent = "codex"
    candidate_sha = $CandidateSha
    verified_worktree_sha = $actualSha
    worktree_clean = ($dirtyStatus -eq "")
    worktree_dirty_files = $dirtyStatus
    bypass_flags_used = $false
    sandbox_mode = "read-only"
    status = if ($procRes) { $procRes.Status } else { "FAILED" }
    exit_code = if ($procRes) { $procRes.ExitCode } else { -1 }
    timed_out = if ($procRes) { $procRes.TimedOut } else { $false }
    elapsed_ms = if ($procRes) { $procRes.ElapsedMs } else { 0 }
    raw_report_exists = $reportExists
    raw_report_sha256 = Get-FileSha256Hex -Path $rawReport
    raw_events_sha256 = Get-FileSha256Hex -Path $rawEvents
    executed_at = (Get-Date).ToString("o")
}
Write-Utf8NoBom -Path $metaFile -Content ($meta | ConvertTo-Json -Depth 5)
Write-Output ("CODEX_STATUS=" + $meta.status + " EXIT=" + $meta.exit_code + " REPORT=" + $reportExists)
if ($meta.status -ne "COMPLETED" -or -not $reportExists) { exit 1 }
