$ErrorActionPreference = "Stop"
$spRoot = "<REPO_ROOT>\spikes\m0\SP-01"
$rawDir = "$spRoot\raw"
$tmpDir = "$spRoot\tmp"
New-Item -ItemType Directory -Force -Path $rawDir, $tmpDir | Out-Null

. <REPO_ROOT>\scripts\env-msvc.ps1

$runtimeExe = "$spRoot\target\release\runtime.exe"
$clientExe = "$spRoot\target\release\client.exe"
$lockFile = "$tmpDir\sp01-runtime.lock.json"

# Clean any leftover test runtime from earlier aborted runs
Get-Process -Name runtime -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 200
Remove-Item -Force -ErrorAction SilentlyContinue $lockFile

$lifecycleLog = @()
$reattachLog = @()
$crashLog = @()

function Invoke-Captured([string]$exe, [string[]]$argList, [string]$tag) {
    $outFile = "$tmpDir\$tag.stdout.txt"
    $errFile = "$tmpDir\$tag.stderr.txt"
    Remove-Item -Force -ErrorAction SilentlyContinue $outFile, $errFile
    $proc = Start-Process -FilePath $exe -ArgumentList $argList -NoNewWindow -PassThru -RedirectStandardOutput $outFile -RedirectStandardError $errFile
    $null = $proc.Handle
    if (-not $proc.WaitForExit(10000)) {
        try { $proc.Kill() } catch {}
        throw "Process $tag timed out after 10s"
    }
    $proc.WaitForExit()
    $stdout = if (Test-Path $outFile) { (Get-Content $outFile -Raw) } else { "" }
    $stderr = if (Test-Path $errFile) { (Get-Content $errFile -Raw) } else { "" }
    return [pscustomobject]@{
        ExitCode = $proc.ExitCode
        Stdout = if ($stdout) { $stdout.Trim() } else { "" }
        Stderr = if ($stderr) { $stderr.Trim() } else { "" }
    }
}

try {
    # 1. Detached launch & single-instance lock
    $lifecycleLog += "=== TEST 1: DETACHED LAUNCH & SINGLE-INSTANCE LOCK ==="
    $r1 = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile, "--worker-interval-ms", "200") "launch1"
    $lifecycleLog += "Launch1 exit=$($r1.ExitCode) out=$($r1.Stdout)"
    if ($r1.ExitCode -ne 0) { throw "Detached launch failed: $($r1.Stdout) $($r1.Stderr)" }
    $startObj = $r1.Stdout | ConvertFrom-Json
    $pid1 = [int]$startObj.pid
    $iid1 = $startObj.runtime_instance_id

    $lockObj = Get-Content $lockFile -Raw | ConvertFrom-Json
    $redactedIdentity = [ordered]@{
        pid = $lockObj.pid
        process_start_time_100ns = $lockObj.process_start_time_100ns
        runtime_instance_id = $lockObj.runtime_instance_id
        ipc_addr = $lockObj.ipc_addr
        auth_token_present = ($lockObj.auth_token.Length -gt 0)
        started_at_epoch_ms = $lockObj.started_at_epoch_ms
    }
    $redactedIdentity | ConvertTo-Json | Out-File "$rawDir\process-identity.json" -Encoding utf8

    # Duplicate launch should refuse with exit code 2
    $rDup = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile) "dup"
    $lifecycleLog += "Duplicate launch exit=$($rDup.ExitCode) out=$($rDup.Stdout)"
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

    # Simulate UI closed while runtime continues working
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

    # 3. PID Reuse / Stale Lock Identity Protection
    $crashLog += "=== TEST 3: PID REUSE / STALE LOCK PROTECTION ==="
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
    $crashLog += "Recovered PID=$pid2 instance_id=$iid2 (shell PID=$myPid untouched)"

    # 4. Forced Crash (taskkill /F) & Clean Restart
    $crashLog += "=== TEST 4: FORCED CRASH & CLEAN RESTART ==="
    $killOut = taskkill /F /PID $pid2 2>&1
    $crashLog += "taskkill /F /PID $pid2 exit=$LASTEXITCODE out=$killOut"
    Start-Sleep -Milliseconds 300
    $rRestart = Invoke-Captured $runtimeExe @("--detached", "--lock-file", $lockFile, "--worker-interval-ms", "200") "restart"
    $crashLog += "Restart after crash exit=$($rRestart.ExitCode)"
    $crashLog += "Stderr: $($rRestart.Stderr)"
    $crashLog += "Stdout: $($rRestart.Stdout)"
    if ($rRestart.ExitCode -ne 0) { throw "Expected clean restart after forced crash: $($rRestart.Stderr)" }
    $restartJson = $rRestart.Stdout | ConvertFrom-Json
    $iid3 = $restartJson.runtime_instance_id
    if ($iid3 -eq $iid2) { throw "Expected new runtime_instance_id after restart" }

    # Final cleanup shutdown
    $finalSd = Invoke-Captured $clientExe @("--lock-file", $lockFile, "--shutdown") "shutdown2"
    $crashLog += "Final cleanup shutdown exit=$($finalSd.ExitCode) out=$($finalSd.Stdout)"
    Start-Sleep -Milliseconds 300
}
finally {
    Get-Process -Name runtime -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    $lifecycleLog | Out-File "$rawDir\lifecycle.log" -Encoding utf8
    $reattachLog | Out-File "$rawDir\reattach.log" -Encoding utf8
    $crashLog | Out-File "$rawDir\crash-restart.log" -Encoding utf8
}

Write-Output "SP-01 ALL SCENARIOS PASSED"
