param(
    [string]$TargetDir = "",
    [string]$RawDir = "",
    [string]$TmpDir = ""
)

$ErrorActionPreference = "Stop"
$spRoot = $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $spRoot "..\..\..")).Path
$rawDir = if ($RawDir) { $RawDir } else { Join-Path $spRoot "raw" }
$tmpDir = if ($TmpDir) { $TmpDir } else { Join-Path $spRoot "tmp" }
New-Item -ItemType Directory -Force -Path $rawDir, $tmpDir | Out-Null

$msvcScript = Join-Path $repoRoot "scripts\env-msvc.ps1"
if (Test-Path $msvcScript) {
    . $msvcScript
}

$effectiveTarget = if ($TargetDir) { $TargetDir } elseif ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $spRoot "target" }
$runtimeExe = Join-Path $effectiveTarget "release\runtime.exe"
$clientExe = Join-Path $effectiveTarget "release\client.exe"
if (-not (Test-Path $runtimeExe) -or -not (Test-Path $clientExe)) {
    throw "Release binaries not found at $effectiveTarget\release\. Build with: cargo build --release --manifest-path $spRoot\Cargo.toml"
}

$lockFile = Join-Path $tmpDir "sp01-runtime.lock.json"
Remove-Item -Force -ErrorAction SilentlyContinue $lockFile, "$lockFile.exclusivelock"

$lifecycleLog = @()
$reattachLog = @()
$crashLog = @()
$ownedProcesses = @()

function Register-OwnedPid([int]$procId) {
    $p = Get-Process -Id $procId -ErrorAction SilentlyContinue
    if ($p) {
        $script:ownedProcesses += [pscustomobject]@{
            Pid = $procId
            StartTimeTicks = $p.StartTime.ToUniversalTime().Ticks
        }
    }
}

function Stop-OwnedProcesses {
    foreach ($item in $script:ownedProcesses) {
        $p = Get-Process -Id $item.Pid -ErrorAction SilentlyContinue
        if ($p -and $p.ProcessName -eq "runtime" -and $p.StartTime.ToUniversalTime().Ticks -eq $item.StartTimeTicks) {
            try {
                Stop-Process -Id $item.Pid -Force -ErrorAction SilentlyContinue
            } catch {}
        }
    }
}

function Invoke-Captured([string]$exe, [string[]]$argList, [string]$tag) {
    $outFile = Join-Path $tmpDir "$tag.stdout.txt"
    $errFile = Join-Path $tmpDir "$tag.stderr.txt"
    Remove-Item -Force -ErrorAction SilentlyContinue $outFile, $errFile
    $proc = Start-Process -FilePath $exe -ArgumentList $argList -NoNewWindow -PassThru -RedirectStandardOutput $outFile -RedirectStandardError $errFile
    $null = $proc.Handle
    if (-not $proc.WaitForExit(10000)) {
        try { $proc.Kill() } catch {}
        throw "Process $tag timed out after 10s"
    }
    $proc.WaitForExit()
    Start-Sleep -Milliseconds 50
    $readShared = {
        param([string]$p)
        if (-not (Test-Path $p)) { return "" }
        $fs = [System.IO.FileStream]::new($p, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
        try {
            $sr = [System.IO.StreamReader]::new($fs, [System.Text.UTF8Encoding]::new($false))
            try { return $sr.ReadToEnd() } finally { $sr.Dispose() }
        } finally {
            $fs.Dispose()
        }
    }
    $stdout = & $readShared $outFile
    $stderr = & $readShared $errFile
    return [pscustomobject]@{
        ExitCode = $proc.ExitCode
        Stdout = if ($stdout) { $stdout.Trim() } else { "" }
        Stderr = if ($stderr) { $stderr.Trim() } else { "" }
    }
}

try {
    # 1. Detached launch & exclusive single-instance lock
    $lifecycleLog += "=== TEST 1: DETACHED LAUNCH & EXCLUSIVE SINGLE-INSTANCE LOCK ==="
    $r1 = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile, "--worker-interval-ms", "200") "launch1"
    $lifecycleLog += "Launch1 exit=$($r1.ExitCode) out=$($r1.Stdout)"
    if ($r1.ExitCode -ne 0) { throw "Detached launch failed: $($r1.Stdout) $($r1.Stderr)" }
    $startObj = $r1.Stdout | ConvertFrom-Json
    $pid1 = [int]$startObj.pid
    $iid1 = $startObj.runtime_instance_id
    Register-OwnedPid $pid1

    $lockObj = Get-Content $lockFile -Raw | ConvertFrom-Json
    $aclOut = ((& icacls $lockFile 2>&1 | Out-String).Trim()) -replace [regex]::Escape($lockFile), "<LOCK_FILE>" -replace 'AzureAD\\[^:]+:', 'AzureAD\<REDACTED_USER>:' -replace '[^\\\s]+\\[^:]+:', '<REDACTED_DOMAIN>\<REDACTED_USER>:'
    $redactedIdentity = [ordered]@{
        pid = $lockObj.pid
        process_start_time_100ns = $lockObj.process_start_time_100ns
        runtime_instance_id = $lockObj.runtime_instance_id
        ipc_addr = $lockObj.ipc_addr
        auth_token_present = ($lockObj.auth_token.Length -gt 0)
        started_at_epoch_ms = $lockObj.started_at_epoch_ms
        acl_summary = $aclOut
    }
    [System.IO.File]::WriteAllText((Join-Path $rawDir "process-identity.json"), ($redactedIdentity | ConvertTo-Json), [System.Text.UTF8Encoding]::new($false))

    # Duplicate launch should refuse with exit code 2
    $rDup = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile) "dup"
    $lifecycleLog += "Duplicate launch exit=$($rDup.ExitCode) out=$($rDup.Stdout) err=$($rDup.Stderr)"
    if ($rDup.ExitCode -ne 2) { throw "Expected exit code 2 on duplicate launch, got $($rDup.ExitCode)" }

    # 2. UI Close / Reopen Survival
    $reattachLog += "=== TEST 2: UI CLOSE / REOPEN SURVIVAL ==="
    $c1 = Invoke-Captured $clientExe @("--lock-file", $lockFile, "--test-unauth", "--poll-count", "2") "client1"
    $reattachLog += "Client1 (exit=$($c1.ExitCode)):"
    $reattachLog += $c1.Stdout
    if ($c1.ExitCode -ne 0) { throw "Client1 failed: $($c1.Stderr)" }
    $c1Lines = $c1.Stdout -split "`r?`n"
    $lastSeqLine = ($c1Lines | Where-Object { $_ -match "^LAST_SEQ=" } | Select-Object -Last 1)
    $seq1 = [int]($lastSeqLine -replace "^LAST_SEQ=", "")

    $reattachLog += "UI closed; sleeping 1.5s while runtime continues..."
    Start-Sleep -Milliseconds 1500

    $procCheck = Get-Process -Id $pid1 -ErrorAction Stop
    $reattachLog += "Runtime still alive: PID=$($procCheck.Id)"

    $c2 = Invoke-Captured $clientExe @("--lock-file", $lockFile, "--after-seq", "$seq1", "--poll-count", "2") "client2"
    $reattachLog += "Client2 reattach after_seq=$seq1 (exit=$($c2.ExitCode)):"
    $reattachLog += $c2.Stdout
    if ($c2.ExitCode -ne 0) { throw "Client2 failed: $($c2.Stderr)" }
    $c2Lines = $c2.Stdout -split "`r?`n"
    $healthLine2 = ($c2Lines | Where-Object { $_ -match "^HEALTH " } | Select-Object -First 1)
    if ($healthLine2 -notmatch "instance_id=$iid1") {
        throw "Reattach instance_id mismatch! Expected $iid1, got $healthLine2"
    }

    # Graceful shutdown via client
    $sd = Invoke-Captured $clientExe @("--lock-file", $lockFile, "--shutdown") "shutdown1"
    $lifecycleLog += "Graceful shutdown exit=$($sd.ExitCode) out=$($sd.Stdout)"
    Start-Sleep -Milliseconds 400
    if (Test-Path $lockFile) { throw "Lock file still exists after graceful shutdown" }

    # 3. Fail-closed on corrupt lockfile
    $crashLog += "=== TEST 3: FAIL-CLOSED ON CORRUPT LOCKFILE ==="
    [System.IO.File]::WriteAllText($lockFile, "{corrupt-json")
    $rCorrupt = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile) "corrupt"
    $crashLog += "Corrupt lock launch exit=$($rCorrupt.ExitCode) err=$($rCorrupt.Stderr)"
    if ($rCorrupt.ExitCode -ne 3) { throw "Expected exit code 3 (fail-closed) on corrupt lockfile, got $($rCorrupt.ExitCode)" }
    if (-not (Test-Path $lockFile)) { throw "Corrupt lockfile must NOT be deleted on fail-closed" }
    Remove-Item -Force $lockFile

    # 4. PID Reuse / Stale Lock Identity Protection
    $crashLog += "=== TEST 4: PID REUSE / STALE LOCK PROTECTION ==="
    $myPid = $PID
    $forgedLock = @{
        pid = $myPid
        process_start_time_100ns = 123456789
        runtime_instance_id = "01900000-0000-7000-8000-forged000001"
        ipc_addr = "127.0.0.1:59999"
        auth_token = "forged"
        started_at_epoch_ms = 1
    } | ConvertTo-Json
    [System.IO.File]::WriteAllText($lockFile, $forgedLock)
    $rReuse = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile, "--worker-interval-ms", "200") "reuse"
    $crashLog += "Launch over forged PID-reused lock exit=$($rReuse.ExitCode)"
    $crashLog += "Stderr: $($rReuse.Stderr)"
    $crashLog += "Stdout: $($rReuse.Stdout)"
    if ($rReuse.ExitCode -ne 0) { throw "Expected clean start over forged PID-reused lock: $($rReuse.Stderr)" }
    $reuseJson = $rReuse.Stdout | ConvertFrom-Json
    $pid2 = [int]$reuseJson.pid
    $iid2 = $reuseJson.runtime_instance_id
    Register-OwnedPid $pid2
    $crashLog += "Recovered PID=$pid2 instance_id=$iid2 (shell PID=$myPid untouched)"

    # 5. Forced Crash (taskkill /F) & Clean Restart
    $crashLog += "=== TEST 5: FORCED CRASH & CLEAN RESTART ==="
    $killOut = taskkill /F /PID $pid2 2>&1
    $crashLog += "taskkill /F /PID $pid2 exit=$LASTEXITCODE out=$killOut"
    Start-Sleep -Milliseconds 300
    $rRestart = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile, "--worker-interval-ms", "200") "restart"
    $crashLog += "Restart after crash exit=$($rRestart.ExitCode)"
    $crashLog += "Stderr: $($rRestart.Stderr)"
    $crashLog += "Stdout: $($rRestart.Stdout)"
    if ($rRestart.ExitCode -ne 0) { throw "Expected clean restart after forced crash: $($rRestart.Stderr)" }
    $restartJson = $rRestart.Stdout | ConvertFrom-Json
    $pid3 = [int]$restartJson.pid
    $iid3 = $restartJson.runtime_instance_id
    Register-OwnedPid $pid3
    if ($iid3 -eq $iid2) { throw "Expected new runtime_instance_id after restart" }

    # Final cleanup shutdown
    $finalSd = Invoke-Captured $clientExe @("--lock-file", $lockFile, "--shutdown") "shutdown2"
    $crashLog += "Final cleanup shutdown exit=$($finalSd.ExitCode) out=$($finalSd.Stdout)"
    Start-Sleep -Milliseconds 300
}
finally {
    Stop-OwnedProcesses
    $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
    [System.IO.File]::WriteAllText((Join-Path $rawDir "lifecycle.log"), (($lifecycleLog -join "`n") -replace "`r`n","`n"), $utf8NoBom)
    [System.IO.File]::WriteAllText((Join-Path $rawDir "reattach.log"), (($reattachLog -join "`n") -replace "`r`n","`n"), $utf8NoBom)
    [System.IO.File]::WriteAllText((Join-Path $rawDir "crash-restart.log"), (($crashLog -join "`n") -replace "`r`n","`n"), $utf8NoBom)
}

Write-Output "SP-01 ALL SCENARIOS PASSED"
