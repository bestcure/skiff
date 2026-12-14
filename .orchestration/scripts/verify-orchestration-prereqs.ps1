param(
    [string]$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path,
    [string]$CandidateSha = "abd7f23eb4db8a357cadc08b76ab62e4e765296a",
    [string]$OutDir = (Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..")).Path "reports\wave1-abd7f23")
)

$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "common.ps1")

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$tmpPreflight = Join-Path $OutDir "_preflight_tmp"
New-Item -ItemType Directory -Force -Path $tmpPreflight | Out-Null

$checks = @()
$logLines = @()

function Add-Check($name, $passed, $detail) {
    $script:checks += [ordered]@{
        name = $name
        passed = [bool]$passed
        detail = $detail
    }
    $script:logLines += "[$name] passed=$passed | $detail"
}

$worktreePath = Join-Path $RepoRoot ".orchestration\worktrees\preflight-test"
try {
    # 1. Verify Candidate SHA exists in Git
    $catOut = & git -C $RepoRoot cat-file -t $CandidateSha 2>&1
    $shaOk = ($LASTEXITCODE -eq 0) -and (($catOut | Out-String).Trim() -eq "commit")
    Add-Check "git_candidate_sha" $shaOk "SHA=$CandidateSha type=$(($catOut | Out-String).Trim())"
    if (-not $shaOk) { throw "Candidate SHA not found: $CandidateSha" }

    # 2. Verify CLI paths & versions
    $nodeExe = Resolve-NodeExe
    $codexJs = Resolve-CodexNodeEntry
    $claudeExe = Resolve-ClaudeExe

    $codexVer = Invoke-ProcessWithTimeout -FilePath $nodeExe -ArgumentList @($codexJs, "--version") -WorkingDirectory $RepoRoot -TimeoutSeconds 15 `
        -StdoutFile (Join-Path $tmpPreflight "codex-ver.out.txt") -StderrFile (Join-Path $tmpPreflight "codex-ver.err.txt")
    $codexVerTxt = ([System.IO.File]::ReadAllText((Join-Path $tmpPreflight "codex-ver.out.txt"))).Trim()
    Add-Check "codex_cli" ($codexVer.Status -eq "COMPLETED") "status=$($codexVer.Status) ver=$codexVerTxt"

    $claudeVer = Invoke-ProcessWithTimeout -FilePath $claudeExe -ArgumentList @("--version") -WorkingDirectory $RepoRoot -TimeoutSeconds 15 `
        -StdoutFile (Join-Path $tmpPreflight "claude-ver.out.txt") -StderrFile (Join-Path $tmpPreflight "claude-ver.err.txt")
    $claudeVerTxt = ([System.IO.File]::ReadAllText((Join-Path $tmpPreflight "claude-ver.out.txt"))).Trim()
    Add-Check "claude_cli" ($claudeVer.Status -eq "COMPLETED") "status=$($claudeVer.Status) ver=$claudeVerTxt"

    # 3. Verify detached isolated worktree creation & cleanup
    $actualSha = New-IsolatedWorktree -RepoRoot $RepoRoot -Sha $CandidateSha -WorktreePath $worktreePath
    Add-Check "isolated_worktree" ($actualSha -eq $CandidateSha) "worktree=$worktreePath head=$actualSha"

    # 4a. Verify Codex read-only non-bypass headless execution
    $codexProbe = Invoke-ProcessWithTimeout `
        -FilePath $nodeExe `
        -ArgumentList @($codexJs, "exec", "--ephemeral", "-s", "read-only", "-C", $worktreePath, "--json", "-") `
        -WorkingDirectory $worktreePath `
        -TimeoutSeconds 45 `
        -StdinText "Read SKIFF_FINAL_DESIGN/README.md and reply with exactly: PREFLIGHT_CODEX_OK" `
        -StdoutFile (Join-Path $tmpPreflight "codex-probe.out.txt") `
        -StderrFile (Join-Path $tmpPreflight "codex-probe.err.txt")
    $codexProbeOut = [System.IO.File]::ReadAllText((Join-Path $tmpPreflight "codex-probe.out.txt"))
    $codexClean = ((& git -C $worktreePath status --porcelain) | Out-String).Trim()
    $codexOk = ($codexProbe.Status -eq "COMPLETED") -and ($codexProbeOut -match "PREFLIGHT_CODEX_OK") -and ($codexClean -eq "")
    Add-Check "codex_non_bypass_readonly" $codexOk "status=$($codexProbe.Status) elapsedMs=$($codexProbe.ElapsedMs) worktreeClean=$($codexClean -eq '')"

    # 4b. Verify Claude Code non-bypass read-only headless execution
    $claudeProbe = Invoke-ProcessWithTimeout `
        -FilePath $claudeExe `
        -ArgumentList @(
            "-p",
            "--output-format", "json",
            "--no-session-persistence",
            "--permission-mode", "dontAsk",
            "--permission-prompts", "none",
            "--disallowedTools", "Edit,Write,NotebookEdit",
            "--allowedTools", "Read,Glob,Grep,Bash,PowerShell"
        ) `
        -WorkingDirectory $worktreePath `
        -TimeoutSeconds 45 `
        -StdinText "Read SKIFF_FINAL_DESIGN/README.md using Read and reply with exactly: PREFLIGHT_CLAUDE_OK" `
        -StdoutFile (Join-Path $tmpPreflight "claude-probe.out.txt") `
        -StderrFile (Join-Path $tmpPreflight "claude-probe.err.txt")
    $claudeProbeOut = [System.IO.File]::ReadAllText((Join-Path $tmpPreflight "claude-probe.out.txt"))
    $claudeClean = ((& git -C $worktreePath status --porcelain) | Out-String).Trim()
    $claudeOk = ($claudeProbe.Status -eq "COMPLETED") -and ($claudeProbeOut -match "PREFLIGHT_CLAUDE_OK") -and ($claudeClean -eq "")
    Add-Check "claude_non_bypass_readonly" $claudeOk "status=$($claudeProbe.Status) elapsedMs=$($claudeProbe.ElapsedMs) worktreeClean=$($claudeClean -eq '')"

    # 5. Verify timeout & failure capture
    $timeoutProbe = Invoke-ProcessWithTimeout `
        -FilePath "powershell.exe" `
        -ArgumentList @("-NoProfile", "-Command", "Start-Sleep -Seconds 10") `
        -WorkingDirectory $RepoRoot `
        -TimeoutSeconds 2 `
        -StdoutFile (Join-Path $tmpPreflight "timeout.out.txt") `
        -StderrFile (Join-Path $tmpPreflight "timeout.err.txt")
    Add-Check "timeout_handling" ($timeoutProbe.Status -eq "TIMEOUT" -and $timeoutProbe.TimedOut) "status=$($timeoutProbe.Status) elapsedMs=$($timeoutProbe.ElapsedMs)"

    $failProbe = Invoke-ProcessWithTimeout `
        -FilePath "powershell.exe" `
        -ArgumentList @("-NoProfile", "-Command", "exit 7") `
        -WorkingDirectory $RepoRoot `
        -TimeoutSeconds 10 `
        -StdoutFile (Join-Path $tmpPreflight "fail.out.txt") `
        -StderrFile (Join-Path $tmpPreflight "fail.err.txt")
    Add-Check "failure_handling" ($failProbe.Status -eq "FAILED" -and $failProbe.ExitCode -eq 7) "status=$($failProbe.Status) exitCode=$($failProbe.ExitCode)"
}
finally {
    Remove-IsolatedWorktree -RepoRoot $RepoRoot -WorktreePath $worktreePath
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $tmpPreflight
}

$allPassed = (@($checks | Where-Object { -not $_.passed })).Count -eq 0
$result = [ordered]@{
    executed_at = (Get-Date).ToString("o")
    candidate_sha = $CandidateSha
    all_passed = $allPassed
    checks = $checks
}

Write-Utf8NoBom -Path (Join-Path $OutDir "preflight.json") -Content ($result | ConvertTo-Json -Depth 6)
Write-Utf8NoBom -Path (Join-Path $OutDir "preflight.log") -Content ($logLines -join "`n")

Write-Output ("PREFLIGHT_ALL_PASSED=" + $allPassed)
if (-not $allPassed) { exit 1 }
