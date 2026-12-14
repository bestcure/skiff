param(
    [string]$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path,
    [Parameter(Mandatory = $true)][string]$CandidateSha,
    [string]$PromptFile = (Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..")).Path "prompts\claude-wave1-verify.md"),
    [Parameter(Mandatory = $true)][string]$OutDir,
    [int]$TimeoutSeconds = 1500,
    [switch]$KeepWorktree
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$shortSha = $CandidateSha.Substring(0, 7)
$worktreePath = Join-Path $RepoRoot ".orchestration\worktrees\claude-$shortSha"

$rawStream = Join-Path $OutDir "raw-stream.jsonl"
$rawReport = Join-Path $OutDir "raw-report.md"
$rawStderr = Join-Path $OutDir "raw-stderr.log"
$metaFile = Join-Path $OutDir "meta.json"

$actualSha = $null
$procRes = $null
$dirtyStatus = ""
$diffOut = ""

try {
    $actualSha = New-IsolatedWorktree -RepoRoot $RepoRoot -Sha $CandidateSha -WorktreePath $worktreePath
    $claudeExe = Resolve-ClaudeExe

    $promptText = [System.IO.File]::ReadAllText($PromptFile, (Get-Utf8NoBomEncoding))
    $promptText = $promptText.Replace("{{CANDIDATE_SHA}}", $CandidateSha)
    $sharedCargoTarget = Join-Path $env:TEMP "skiff-claude-cargo-target"
    if (-not (Test-Path $sharedCargoTarget)) {
        New-Item -ItemType Directory -Force -Path $sharedCargoTarget | Out-Null
    }

    # Non-bypass invocation: Read/Glob/Grep/Bash/PowerShell allowed; Edit/Write/NotebookEdit explicitly disallowed
    $procRes = Invoke-ProcessWithTimeout `
        -FilePath $claudeExe `
        -ArgumentList @(
            "-p",
            "--output-format", "stream-json",
            "--verbose",
            "--no-session-persistence",
            "--permission-mode", "dontAsk",
            "--permission-prompts", "none",
            "--disallowedTools", "Edit,Write,NotebookEdit",
            "--allowedTools", "Read,Glob,Grep,Bash,PowerShell"
        ) `
        -WorkingDirectory $worktreePath `
        -TimeoutSeconds $TimeoutSeconds `
        -StdinText $promptText `
        -EnvironmentVariables @{ "CARGO_TARGET_DIR" = $sharedCargoTarget } `
        -StdoutFile $rawStream `
        -StderrFile $rawStderr

    $dirtyStatus = ((& git -C $worktreePath status --porcelain) | Out-String).Trim()
    $diffOut = ((& git -C $worktreePath diff) | Out-String).Trim()
}
finally {
    if (-not $KeepWorktree) {
        Remove-IsolatedWorktree -RepoRoot $RepoRoot -WorktreePath $worktreePath
    }
}

$resultText = $null
$permissionDenialsCount = 0
$isError = $false
if (Test-Path $rawStream) {
    $lines = [System.IO.File]::ReadAllLines($rawStream, (Get-Utf8NoBomEncoding))
    for ($i = $lines.Count - 1; $i -ge 0; $i--) {
        $l = $lines[$i].Trim()
        if (-not $l.StartsWith("{")) { continue }
        try {
            $obj = $l | ConvertFrom-Json
            if ($obj.type -eq "result") {
                $resultText = $obj.result
                $isError = [bool]$obj.is_error
                if ($obj.permission_denials) {
                    $permissionDenialsCount = @($obj.permission_denials).Count
                }
                break
            }
        } catch {}
    }
}

if ($null -ne $resultText -and $resultText.Length -gt 0) {
    Write-Utf8NoBom -Path $rawReport -Content $resultText
}

$reportExists = Test-Path $rawReport
$meta = [ordered]@{
    agent = "claude"
    candidate_sha = $CandidateSha
    verified_worktree_sha = $actualSha
    worktree_clean = ($dirtyStatus -eq "")
    worktree_dirty_files = $dirtyStatus
    tracked_diff_empty = ($diffOut -eq "")
    bypass_flags_used = $false
    permission_mode = "dontAsk + permission-prompts=none + disallowedTools=Edit,Write,NotebookEdit"
    permission_denials_count = $permissionDenialsCount
    result_is_error = $isError
    status = if ($procRes) { $procRes.Status } else { "FAILED" }
    exit_code = if ($procRes) { $procRes.ExitCode } else { -1 }
    timed_out = if ($procRes) { $procRes.TimedOut } else { $false }
    elapsed_ms = if ($procRes) { $procRes.ElapsedMs } else { 0 }
    raw_report_exists = $reportExists
    raw_report_sha256 = Get-FileSha256Hex -Path $rawReport
    raw_stream_sha256 = Get-FileSha256Hex -Path $rawStream
    executed_at = (Get-Date).ToString("o")
}
Write-Utf8NoBom -Path $metaFile -Content ($meta | ConvertTo-Json -Depth 5)
Write-Output ("CLAUDE_STATUS=" + $meta.status + " EXIT=" + $meta.exit_code + " REPORT=" + $reportExists + " DENIALS=" + $permissionDenialsCount)
if ($meta.status -ne "COMPLETED" -or -not $reportExists -or $isError) { exit 1 }
