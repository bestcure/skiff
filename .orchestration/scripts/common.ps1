Set-StrictMode -Version Latest

function Get-Utf8NoBomEncoding {
    return [System.Text.UTF8Encoding]::new($false)
}

function Write-Utf8NoBom {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][AllowEmptyString()][string]$Content
    )
    $dir = Split-Path -Parent $Path
    if ($dir -and -not (Test-Path $dir)) {
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
    }
    [System.IO.File]::WriteAllText($Path, $Content, (Get-Utf8NoBomEncoding))
}

function Get-FileSha256Hex {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path $Path)) { return $null }
    return (Get-FileHash -Path $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Resolve-NodeExe {
    $cmd = Get-Command node -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $fallback = "C:\Program Files\nodejs\node.exe"
    if (Test-Path $fallback) { return $fallback }
    throw "node.exe not found"
}

function Resolve-CodexNodeEntry {
    $fallback = Join-Path $env:APPDATA "npm\node_modules\@openai\codex\bin\codex.js"
    if (Test-Path $fallback) { return $fallback }
    $cmd = Get-Command codex.cmd -ErrorAction SilentlyContinue
    if ($cmd) {
        $dir = Split-Path -Parent $cmd.Source
        $candidate = Join-Path $dir "node_modules\@openai\codex\bin\codex.js"
        if (Test-Path $candidate) { return $candidate }
    }
    throw "Codex CLI entry (codex.js) not found"
}

function Resolve-ClaudeExe {
    $cmd = Get-Command claude -ErrorAction SilentlyContinue
    if ($cmd -and ($cmd.Source -like "*.exe")) { return $cmd.Source }
    $fallback = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
    if (Test-Path $fallback) { return $fallback }
    throw "claude.exe not found"
}

function Format-ProcessArguments {
    param([string[]]$ArgList)
    $escaped = foreach ($a in $ArgList) {
        if ($null -eq $a) { '""'; continue }
        if ($a -eq '' -or $a -match '[\s"]') {
            '"' + ($a -replace '(\\*)"', '$1$1\"' -replace '(\\+)$', '$1$1') + '"'
        } else {
            $a
        }
    }
    return ($escaped -join ' ')
}

function Invoke-ProcessWithTimeout {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [Parameter(Mandatory = $true)][string[]]$ArgumentList,
        [Parameter(Mandatory = $true)][string]$WorkingDirectory,
        [int]$TimeoutSeconds = 300,
        [string]$StdinFile = $null,
        [string]$StdinText = $null,
        [hashtable]$EnvironmentVariables = $null,
        [Parameter(Mandatory = $true)][string]$StdoutFile,
        [Parameter(Mandatory = $true)][string]$StderrFile
    )

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FilePath
    $psi.Arguments = Format-ProcessArguments -ArgList $ArgumentList
    $psi.WorkingDirectory = $WorkingDirectory
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = Get-Utf8NoBomEncoding
    $psi.StandardErrorEncoding = Get-Utf8NoBomEncoding

    if ($EnvironmentVariables) {
        foreach ($key in $EnvironmentVariables.Keys) {
            $psi.EnvironmentVariables[$key] = [string]$EnvironmentVariables[$key]
        }
    }

    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    $null = $proc.Start()

    $stdoutTask = $proc.StandardOutput.ReadToEndAsync()
    $stderrTask = $proc.StandardError.ReadToEndAsync()

    if ($StdinFile) {
        $text = [System.IO.File]::ReadAllText($StdinFile, (Get-Utf8NoBomEncoding))
        $bytes = (Get-Utf8NoBomEncoding).GetBytes($text)
        $proc.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
        $proc.StandardInput.BaseStream.Flush()
    } elseif ($null -ne $StdinText) {
        $bytes = (Get-Utf8NoBomEncoding).GetBytes($StdinText)
        $proc.StandardInput.BaseStream.Write($bytes, 0, $bytes.Length)
        $proc.StandardInput.BaseStream.Flush()
    }
    $proc.StandardInput.Close()

    $timeoutMs = [Math]::Max(1, $TimeoutSeconds) * 1000
    $exited = $proc.WaitForExit($timeoutMs)
    $timedOut = -not $exited

    if ($timedOut) {
        $prevEap = $ErrorActionPreference
        $ErrorActionPreference = "Continue"
        try {
            & taskkill /F /T /PID $proc.Id 2>$null | Out-Null
        } catch {}
        $ErrorActionPreference = $prevEap
        try { $proc.WaitForExit(3000) | Out-Null } catch {}
    }

    $sw.Stop()

    $stdoutContent = ""
    $stderrContent = ""
    try {
        if ($stdoutTask.Wait(3000)) { $stdoutContent = $stdoutTask.Result }
    } catch {}
    try {
        if ($stderrTask.Wait(3000)) { $stderrContent = $stderrTask.Result }
    } catch {}

    Write-Utf8NoBom -Path $StdoutFile -Content $stdoutContent
    Write-Utf8NoBom -Path $StderrFile -Content $stderrContent

    $exitCode = if ($timedOut) { -1 } else { $proc.ExitCode }
    $status = if ($timedOut) { "TIMEOUT" } elseif ($exitCode -eq 0) { "COMPLETED" } else { "FAILED" }

    return [pscustomobject]@{
        Status = $status
        ExitCode = $exitCode
        TimedOut = $timedOut
        ElapsedMs = [Math]::Round($sw.Elapsed.TotalMilliseconds)
        Pid = $proc.Id
        StdoutFile = $StdoutFile
        StderrFile = $StderrFile
    }
}

function Remove-IsolatedWorktree {
    param(
        [Parameter(Mandatory = $true)][string]$RepoRoot,
        [Parameter(Mandatory = $true)][string]$WorktreePath
    )
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    if (Test-Path $WorktreePath) {
        & git -C $RepoRoot worktree remove --force $WorktreePath 2>$null | Out-Null
        if (Test-Path $WorktreePath) {
            Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $WorktreePath
        }
    }
    & git -C $RepoRoot worktree prune 2>$null | Out-Null
    $ErrorActionPreference = $prevEap
}

function New-IsolatedWorktree {
    param(
        [Parameter(Mandatory = $true)][string]$RepoRoot,
        [Parameter(Mandatory = $true)][string]$Sha,
        [Parameter(Mandatory = $true)][string]$WorktreePath
    )
    Remove-IsolatedWorktree -RepoRoot $RepoRoot -WorktreePath $WorktreePath
    $parent = Split-Path -Parent $WorktreePath
    if ($parent -and -not (Test-Path $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $addOut = & git -C $RepoRoot worktree add --detach $WorktreePath $Sha 2>&1
    $addExit = $LASTEXITCODE
    $ErrorActionPreference = $prevEap
    if ($addExit -ne 0) {
        throw "Failed to create detached worktree at $Sha : $($addOut | Out-String)"
    }
    $actualSha = (& git -C $WorktreePath rev-parse HEAD).Trim()
    if ($actualSha -ne $Sha) {
        throw "Worktree SHA mismatch: expected $Sha, got $actualSha"
    }
    return $actualSha
}
