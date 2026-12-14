#[cfg(windows)]
use sp04_pty_host::PaneJobObject;
#[cfg(unix)]
use sp04_pty_host::PosixProcessGroup;
use sp04_pty_host::{decode_utf8_stream_incremental, PtyHostManager, RingStreamBuffer};
#[cfg(any(windows, unix))]
use std::process::Command;
#[cfg(any(windows, unix))]
use std::time::Duration;

#[cfg(windows)]
#[test]
fn multi_pane_concurrent_conpty_korean_utf8_and_ansi_sgr() {
    let mgr = PtyHostManager::new(64 * 1024);
    let mut panes = Vec::new();
    for idx in 0..4usize {
        let p = mgr
            .spawn_pane("cmd.exe", &["/Q"], None, 80, 24, &[], "ctrl-a")
            .expect("spawn conpty pane");
        panes.push((idx, p));
    }
    assert_eq!(mgr.pane_count(), 4);

    for (idx, pane) in &panes {
        let cmd = format!(
            "chcp 65001 >nul && powershell -NoProfile -Command \"$esc=[char]27; Write-Host ($esc+'[32m'+'OUT_'+[string]{}+'_한글출력'+'[END]'+$esc+'[0m')\"\r\n",
            idx
        );
        mgr.write_input(pane, "ctrl-a", cmd.as_bytes()).unwrap();
    }

    for (idx, pane) in &panes {
        let expected = format!("OUT_{}_한글출력[END]", idx);
        let snap = mgr
            .wait_for_output_containing(pane, &expected, Duration::from_secs(12))
            .expect("pane output with Korean UTF-8 + ANSI");
        assert!(snap.text_tail.contains('\x1b'));
        mgr.kill_pane(pane).unwrap();
        mgr.remove_pane(pane).unwrap();
    }
    assert_eq!(mgr.pane_count(), 0);
}

#[cfg(windows)]
#[test]
fn conpty_dynamic_resize_detach_reattach_and_remote_lease_revoke() {
    let mgr = PtyHostManager::new(512 * 1024);
    let pane = mgr
        .spawn_pane(
            "powershell.exe",
            &["-NoLogo", "-NoProfile"],
            None,
            80,
            24,
            &[],
            "host-desktop",
        )
        .expect("spawn pwsh conpty");

    mgr.wait_for_output_containing(&pane, "PS ", Duration::from_secs(12))
        .unwrap();

    mgr.resize(&pane, "host-desktop", 110, 35).unwrap();
    mgr.write_input(
        &pane,
        "host-desktop",
        b"$s=$Host.UI.RawUI.WindowSize; Write-Output \"SIZE=$($s.Width)x$($s.Height)\"\r\n",
    )
    .unwrap();
    mgr.wait_for_output_containing(&pane, "SIZE=110x35", Duration::from_secs(10))
        .unwrap();

    assert!(mgr.write_input(&pane, "unauthorized-phone", b"echo PWN\r\n").is_err());
    assert!(mgr.acquire_control_lease(&pane, "unauthorized-phone").is_err());
    assert!(mgr.revoke_control_lease(&pane, "unauthorized-phone", Some("pwn")).is_err());
    mgr.revoke_control_lease(&pane, "host-desktop", Some("remote-mac"))
        .unwrap();
    assert!(mgr.write_input(&pane, "host-desktop", b"echo OLD\r\n").is_err());

    let before_detach = mgr.snapshot_from_seq(&pane, 0).unwrap();
    mgr.write_input(&pane, "remote-mac", b"Write-Output ('DETACH_' + 'TOKEN_88')\r\n")
        .unwrap();
    std::thread::sleep(Duration::from_millis(800));

    let reattached = mgr.snapshot_from_seq(&pane, before_detach.latest_seq).unwrap();
    assert!(reattached.text_tail.contains("DETACH_TOKEN_88"));
    assert!(!reattached.exited);

    mgr.revoke_control_lease(&pane, "remote-mac", None).unwrap();
    assert!(mgr.write_input(&pane, "remote-mac", b"echo REVOKED\r\n").is_err());

    mgr.kill_pane(&pane).unwrap();
    assert!(mgr.kill_pane(&pane).is_err());
    mgr.remove_pane(&pane).unwrap();
}

#[cfg(windows)]
#[test]
fn ring_buffer_scrollback_bounds_memory_and_reports_truncation() {
    let mgr = PtyHostManager::new(2048);
    let pane = mgr
        .spawn_pane("cmd.exe", &["/Q"], None, 80, 24, &[], "ctrl")
        .unwrap();

    mgr.write_input(
        &pane,
        "ctrl",
        b"for /L %i in (1,1,120) do @echo SCROLLBACK_LINE_PAYLOAD_0123456789_%i\r\n",
    )
    .unwrap();

    let snap = mgr
        .wait_for_output_containing(&pane, "SCROLLBACK_LINE_PAYLOAD_0123456789_120", Duration::from_secs(12))
        .unwrap();
    assert!(snap.buffered_bytes <= 2048);
    assert!(snap.dropped_bytes > 0);
    assert!(snap.truncated, "overflow from seq=0 must mark truncated=true");
    assert!(snap.total_bytes_emitted > snap.buffered_bytes as u64);

    mgr.kill_pane(&pane).unwrap();
    mgr.remove_pane(&pane).unwrap();
}

#[test]
fn consecutive_snapshots_preserve_split_hangul_and_oversized_chunk_truncates() {
    // Helper test
    let mut pending = Vec::new();
    let p1 = decode_utf8_stream_incremental(&[0xED, 0x95], &mut pending);
    let p2 = decode_utf8_stream_incremental(&[0x9C, 0xEA], &mut pending);
    let p3 = decode_utf8_stream_incremental(&[0xB8, 0x80], &mut pending);
    assert_eq!(format!("{}{}{}", p1, p2, p3), "한글");
    assert!(pending.is_empty());

    // CDX-W2-012: Two consecutive cursor snapshots across one split "한" (ED 95 | 9C)
    let mut ring = RingStreamBuffer::new(2048);
    ring.push_bytes(&[0xED, 0x95]);
    let snap1 = ring.snapshot("p1", 0, None, false);
    assert_eq!(snap1.latest_seq, 1);
    assert!(!snap1.text_tail.contains('\u{FFFD}'));

    ring.push_bytes(&[0x9C]);
    let snap2 = ring.snapshot("p1", snap1.latest_seq, None, false);
    assert_eq!(snap2.latest_seq, 2);
    assert_eq!(format!("{}{}", snap1.text_tail, snap2.text_tail), "한");
    assert!(!snap2.text_tail.contains('\u{FFFD}'));

    // CDX-W2-014: Single 4096-byte read exceeding 2048-byte buffer retains bounded tail & sets truncated=true
    let mut big_ring = RingStreamBuffer::new(2048);
    let payload = vec![b'A'; 4096];
    big_ring.push_bytes(&payload);
    let snap_big = big_ring.snapshot("p2", 0, None, false);
    assert_eq!(snap_big.buffered_bytes, 2048);
    assert_eq!(snap_big.dropped_bytes, 2048);
    assert!(snap_big.truncated, "oversized single chunk MUST set truncated=true");
    assert_eq!(snap_big.latest_seq, 1);
    assert_eq!(snap_big.earliest_seq, 1);
}

#[cfg(windows)]
#[test]
fn job_fail_closed_exited_parent_grandchild_cleanup_and_natural_exit() {
    // 1. Fail-closed on Job assignment failure (invalid PID)
    assert!(
        PaneJobObject::create_and_assign(u32::MAX).is_err(),
        "invalid PID MUST fail Job assignment"
    );

    let mgr = PtyHostManager::new(32 * 1024);

    // 2. Natural exit flips exited=true and rejects subsequent write_input
    let short_pane = mgr
        .spawn_pane("cmd.exe", &["/C", "echo", "BYE_FAST"], None, 80, 24, &[], "c")
        .unwrap();
    mgr.wait_for_output_containing(&short_pane, "BYE_FAST", Duration::from_secs(6))
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let st = mgr.snapshot_from_seq(&short_pane, 0).unwrap();
    assert!(st.exited, "natural exit must update exited=true promptly");
    assert!(mgr.write_input(&short_pane, "c", b"x").is_err());
    // First kill still succeeds via active Job drop (or cleans up), second errors
    mgr.kill_pane(&short_pane).unwrap();
    assert!(mgr.kill_pane(&short_pane).is_err());
    mgr.remove_pane(&short_pane).unwrap();

    // 3. Parent exits FIRST while sleeping grandchild remains alive; kill_pane MUST drop Job and kill grandchild
    let tmp_dir = std::env::current_dir().unwrap().join("tmp").join("sp04_gc");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let pid_file = tmp_dir.join("gc.pid");

    let ps_cmd = format!(
        "$p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-Command','Start-Sleep -Seconds 30') -PassThru -WindowStyle Hidden; [System.IO.File]::WriteAllText('{}', [string]$p.Id); Write-Output ('GC_PID='+$p.Id); Start-Sleep -Milliseconds 150",
        pid_file.display().to_string().replace('\'', "''")
    );
    let pane = mgr
        .spawn_pane("powershell.exe", &["-NoProfile", "-Command", &ps_cmd], None, 80, 24, &[], "c")
        .unwrap();

    mgr.wait_for_output_containing(&pane, "GC_PID=", Duration::from_secs(12))
        .unwrap();
    let gc_pid: u32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();

    // Wait until parent has naturally exited while grandchild is STILL alive
    let wait_start = std::time::Instant::now();
    loop {
        let s = mgr.snapshot_from_seq(&pane, 0).unwrap();
        if s.exited {
            break;
        }
        assert!(wait_start.elapsed() < Duration::from_secs(8), "parent did not exit in time");
        std::thread::sleep(Duration::from_millis(50));
    }

    let before_kill = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &format!("if (Get-Process -Id {} -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}", gc_pid)])
        .output()
        .unwrap();
    assert!(before_kill.status.success(), "grandchild should still be alive right after parent exit");

    // kill_pane MUST succeed once to drop Job & kill surviving grandchild, then fail on second call
    mgr.kill_pane(&pane).unwrap();
    assert!(mgr.kill_pane(&pane).is_err());

    std::thread::sleep(Duration::from_millis(300));
    let after_kill = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &format!("if (Get-Process -Id {} -ErrorAction SilentlyContinue) {{ exit 1 }} else {{ exit 0 }}", gc_pid)])
        .output()
        .unwrap();
    assert!(after_kill.status.success(), "ConPTY kill_pane left grandchild alive after parent exited!");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    mgr.remove_pane(&pane).unwrap();
}

#[cfg(windows)]
#[test]
fn manager_drop_terminates_live_shell_and_grandchild() {
    let tmp_dir = std::env::temp_dir().join(format!("skiff_sp04_drop_win_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let pid_file = tmp_dir.join("gc_drop.pid");

    let gc_pid: u32;
    {
        let mgr = PtyHostManager::new(32 * 1024);
        let ps_cmd = format!(
            "$p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-Command','Start-Sleep -Seconds 30') -PassThru -WindowStyle Hidden; [System.IO.File]::WriteAllText('{}', [string]$p.Id); Write-Output (('GC_DROP_' + 'READY=')+$p.Id)",
            pid_file.display().to_string().replace('\'', "''")
        );
        let pane = mgr
            .spawn_pane("powershell.exe", &["-NoLogo", "-NoProfile"], None, 80, 24, &[], "c")
            .unwrap();
        mgr.wait_for_output_containing(&pane, "PS ", Duration::from_secs(12))
            .unwrap();
        mgr.write_input(&pane, "c", format!("{}\r\n", ps_cmd).as_bytes()).unwrap();
        mgr.wait_for_output_containing(&pane, "GC_DROP_READY=", Duration::from_secs(12))
            .unwrap();
        gc_pid = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();

        let before_drop = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &format!("if (Get-Process -Id {} -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}", gc_pid)])
            .output()
            .unwrap();
        assert!(before_drop.status.success(), "grandchild must be alive before dropping PtyHostManager");
        // Drop mgr WITHOUT calling kill_pane or remove_pane
    }

    let deadline = std::time::Instant::now() + Duration::from_secs(4);
    loop {
        let after_drop = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &format!("if (Get-Process -Id {} -ErrorAction SilentlyContinue) {{ exit 1 }} else {{ exit 0 }}", gc_pid)])
            .output()
            .unwrap();
        if after_drop.status.success() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "dropping PtyHostManager left live shell grandchild PID {} running",
            gc_pid
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[cfg(unix)]
mod posix_pty_tests {
    use super::*;

    #[test]
    fn multi_pane_concurrent_posix_pty_korean_utf8_and_ansi_sgr() {
        let mgr = PtyHostManager::new(64 * 1024);
        let mut panes = Vec::new();
        for idx in 0..4usize {
            let p = mgr
                .spawn_pane("/bin/sh", &[], None, 80, 24, &[("LC_ALL", "en_US.UTF-8")], "ctrl-a")
                .expect("spawn posix pty pane");
            panes.push((idx, p));
        }
        assert_eq!(mgr.pane_count(), 4);

        for (idx, pane) in &panes {
            let cmd = format!(
                "printf '\\033[32mOUT_%s_한글출력[END]\\033[0m\\n' \"{}\"\n",
                idx
            );
            mgr.write_input(pane, "ctrl-a", cmd.as_bytes()).unwrap();
        }

        for (idx, pane) in &panes {
            let expected = format!("OUT_{}_한글출력[END]", idx);
            let snap = mgr
                .wait_for_output_containing(pane, &expected, Duration::from_secs(10))
                .expect("posix pane output with Korean UTF-8 + ANSI");
            assert!(snap.text_tail.contains('\x1b'));
            mgr.kill_pane(pane).unwrap();
            mgr.remove_pane(pane).unwrap();
        }
        assert_eq!(mgr.pane_count(), 0);
    }

    #[test]
    fn posix_pty_dynamic_resize_detach_reattach_and_remote_lease_revoke() {
        let mgr = PtyHostManager::new(512 * 1024);
        let pane = mgr
            .spawn_pane("/bin/sh", &[], None, 80, 24, &[], "host-desktop")
            .expect("spawn posix shell");

        mgr.resize(&pane, "host-desktop", 110, 35).unwrap();
        mgr.write_input(&pane, "host-desktop", b"stty size\n").unwrap();
        mgr.wait_for_output_containing(&pane, "35 110", Duration::from_secs(10))
            .unwrap();

        assert!(mgr.write_input(&pane, "unauthorized-phone", b"echo PWN\n").is_err());
        assert!(mgr.acquire_control_lease(&pane, "unauthorized-phone").is_err());
        assert!(mgr.revoke_control_lease(&pane, "unauthorized-phone", Some("pwn")).is_err());
        mgr.revoke_control_lease(&pane, "host-desktop", Some("remote-mac")).unwrap();
        assert!(mgr.write_input(&pane, "host-desktop", b"echo OLD\n").is_err());

        let before_detach = mgr.snapshot_from_seq(&pane, 0).unwrap();
        mgr.write_input(&pane, "remote-mac", b"echo DETACH_TOKEN_88\n").unwrap();
        mgr.wait_for_output_containing(&pane, "DETACH_TOKEN_88", Duration::from_secs(10))
            .unwrap();

        let reattached = mgr.snapshot_from_seq(&pane, before_detach.latest_seq).unwrap();
        assert!(reattached.text_tail.contains("DETACH_TOKEN_88"));
        assert!(!reattached.exited);

        mgr.revoke_control_lease(&pane, "remote-mac", None).unwrap();
        assert!(mgr.write_input(&pane, "remote-mac", b"echo REVOKED\n").is_err());

        mgr.kill_pane(&pane).unwrap();
        assert!(mgr.kill_pane(&pane).is_err());
        mgr.remove_pane(&pane).unwrap();
    }

    #[test]
    fn posix_pty_ring_buffer_scrollback_bounds_memory_and_reports_truncation() {
        let mgr = PtyHostManager::new(2048);
        let pane = mgr
            .spawn_pane("/bin/sh", &[], None, 80, 24, &[], "ctrl")
            .unwrap();

        mgr.write_input(
            &pane,
            "ctrl",
            b"i=1; while [ $i -le 120 ]; do echo SCROLLBACK_LINE_PAYLOAD_0123456789_$i; i=$((i+1)); done\n",
        )
        .unwrap();

        let snap = mgr
            .wait_for_output_containing(&pane, "SCROLLBACK_LINE_PAYLOAD_0123456789_120", Duration::from_secs(12))
            .unwrap();
        assert!(snap.buffered_bytes <= 2048);
        assert!(snap.dropped_bytes > 0);
        assert!(snap.truncated, "overflow from seq=0 must mark truncated=true");
        assert!(snap.total_bytes_emitted > snap.buffered_bytes as u64);

        mgr.kill_pane(&pane).unwrap();
        mgr.remove_pane(&pane).unwrap();
    }

    #[test]
    fn posix_pty_process_group_cleanup_grandchild_and_natural_exit() {
        assert!(
            PosixProcessGroup::from_child_pid(u32::MAX).is_err(),
            "invalid PID MUST fail process group tracking"
        );
        assert!(
            PosixProcessGroup::from_child_pid(0).is_err(),
            "PID 0 MUST fail process group tracking"
        );
        let mut quick = Command::new("/bin/sh").args(["-c", "exit 0"]).spawn().unwrap();
        let dead_pid = quick.id();
        let _ = quick.wait();
        assert!(
            PosixProcessGroup::from_child_pid(dead_pid).is_err(),
            "dead/reaped PID {} MUST fail closed instead of falling back on ESRCH",
            dead_pid
        );
        // Also verify self PID shares caller's PGID/SID and fails isolation guard
        assert!(
            PosixProcessGroup::from_child_pid(std::process::id()).is_err(),
            "caller PID sharing caller PGID/SID MUST fail containment isolation check"
        );

        let mgr = PtyHostManager::new(32 * 1024);

        // 1. Natural exit flips exited=true and rejects subsequent write_input
        let short_pane = mgr
            .spawn_pane("/bin/sh", &["-c", "echo BYE_FAST"], None, 80, 24, &[], "c")
            .unwrap();
        mgr.wait_for_output_containing(&short_pane, "BYE_FAST", Duration::from_secs(6))
            .unwrap();
        let exit_deadline = std::time::Instant::now() + Duration::from_secs(4);
        loop {
            let st = mgr.snapshot_from_seq(&short_pane, 0).unwrap();
            if st.exited {
                break;
            }
            assert!(
                std::time::Instant::now() < exit_deadline,
                "natural exit did not flip exited=true in time"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(mgr.write_input(&short_pane, "c", b"x").is_err());
        mgr.kill_pane(&short_pane).unwrap();
        assert!(mgr.kill_pane(&short_pane).is_err());
        mgr.remove_pane(&short_pane).unwrap();

        // 2. Parent exits FIRST while backgrounded grandchild remains alive; kill_pane MUST kill process group
        let tmp_dir = std::env::temp_dir().join(format!("skiff_sp04_pg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let pid_file = tmp_dir.join("gc.pid");

        let sh_cmd = format!(
            "sleep 30 >/dev/null 2>&1 & GC=$!; echo \"$GC\" > '{}'; echo \"GC_PID=$GC\"; sleep 0.15",
            pid_file.display()
        );
        let pane = mgr
            .spawn_pane("/bin/sh", &["-c", &sh_cmd], None, 80, 24, &[], "c")
            .unwrap();

        mgr.wait_for_output_containing(&pane, "GC_PID=", Duration::from_secs(10))
            .unwrap();
        let gc_pid: i32 = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();

        let wait_start = std::time::Instant::now();
        loop {
            let s = mgr.snapshot_from_seq(&pane, 0).unwrap();
            if s.exited {
                break;
            }
            assert!(wait_start.elapsed() < Duration::from_secs(8), "parent did not exit in time");
            std::thread::sleep(Duration::from_millis(50));
        }

        let before_kill = Command::new("/bin/kill")
            .args(["-0", &gc_pid.to_string()])
            .status()
            .unwrap();
        assert!(
            before_kill.success(),
            "grandchild PID {} should still be alive after parent exit",
            gc_pid
        );

        mgr.kill_pane(&pane).unwrap();
        assert!(mgr.kill_pane(&pane).is_err());

        let gc_dead_deadline = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            let still_alive = Command::new("/bin/kill")
                .args(["-0", &gc_pid.to_string()])
                .status()
                .unwrap();
            if !still_alive.success() {
                break;
            }
            assert!(
                std::time::Instant::now() < gc_dead_deadline,
                "POSIX kill_pane left grandchild PID {} alive after parent exited!",
                gc_pid
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
        mgr.remove_pane(&pane).unwrap();
    }

    #[test]
    fn posix_manager_drop_terminates_live_shell_and_grandchild() {
        let tmp_dir = std::env::temp_dir().join(format!("skiff_sp04_drop_unix_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let pid_file = tmp_dir.join("gc_drop.pid");

        let gc_pid: i32;
        {
            let mgr = PtyHostManager::new(32 * 1024);
            let pane = mgr
                .spawn_pane("/bin/sh", &[], None, 80, 24, &[], "c")
                .unwrap();
            let cmd = format!(
                "sleep 30 >/dev/null 2>&1 & GC=$!; echo \"$GC\" > '{}'; printf 'GC_DROP_%s=%s\\n' 'READY' \"$GC\"\n",
                pid_file.display()
            );
            mgr.write_input(&pane, "c", cmd.as_bytes()).unwrap();
            mgr.wait_for_output_containing(&pane, "GC_DROP_READY=", Duration::from_secs(10))
                .unwrap();
            gc_pid = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();

            let before_drop = Command::new("/bin/kill")
                .args(["-0", &gc_pid.to_string()])
                .status()
                .unwrap();
            assert!(before_drop.success(), "grandchild must be alive before dropping PtyHostManager");
            // Drop mgr WITHOUT calling kill_pane
        }

        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            let still_alive = Command::new("/bin/kill")
                .args(["-0", &gc_pid.to_string()])
                .status()
                .unwrap();
            if !still_alive.success() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "dropping PtyHostManager left live Unix grandchild PID {} running",
                gc_pid
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
