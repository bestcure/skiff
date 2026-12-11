use sp04_pty_host::{decode_utf8_stream_incremental, PtyHostManager};
use std::process::Command;
use std::time::Duration;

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
    // Second kill on exited pane returns error (no silent fake-Ok)
    assert!(mgr.kill_pane(&pane).is_err());
    mgr.remove_pane(&pane).unwrap();
}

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
fn incremental_utf8_stream_decoder_preserves_split_korean_bytes() {
    // "한글" UTF-8 bytes: ED 95 9C | EA B8 80
    let mut pending = Vec::new();
    let part1 = decode_utf8_stream_incremental(&[0xED, 0x95], &mut pending);
    assert_eq!(part1, "");
    assert_eq!(pending.len(), 2);
    let part2 = decode_utf8_stream_incremental(&[0x9C, 0xEA], &mut pending);
    assert_eq!(part2, "한");
    assert_eq!(pending.len(), 1);
    let part3 = decode_utf8_stream_incremental(&[0xB8, 0x80], &mut pending);
    assert_eq!(part3, "글");
    assert!(pending.is_empty());
}

#[cfg(windows)]
#[test]
fn conpty_kill_pane_terminates_grandchild_and_natural_exit_updates_state() {
    let mgr = PtyHostManager::new(32 * 1024);

    // 1. Natural exit flips exited=true and rejects subsequent write_input
    let short_pane = mgr
        .spawn_pane("cmd.exe", &["/C", "echo", "BYE_FAST"], None, 80, 24, &[], "c")
        .unwrap();
    mgr.wait_for_output_containing(&short_pane, "BYE_FAST", Duration::from_secs(6))
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let st = mgr.snapshot_from_seq(&short_pane, 0).unwrap();
    assert!(st.exited, "natural exit must update exited=true promptly");
    assert!(mgr.write_input(&short_pane, "c", b"x").is_err());
    mgr.remove_pane(&short_pane).unwrap();

    // 2. Kill pane terminates spawned sleeping grandchild via Win32 Job Object
    let tmp_dir = std::env::current_dir().unwrap().join("tmp").join("sp04_gc");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let pid_file = tmp_dir.join("gc.pid");

    let ps_cmd = format!(
        "$p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-Command','Start-Sleep -Seconds 30') -PassThru -WindowStyle Hidden; [System.IO.File]::WriteAllText('{}', [string]$p.Id); Write-Output ('GC_PID='+$p.Id); Start-Sleep -Seconds 30",
        pid_file.display().to_string().replace('\'', "''")
    );
    let pane = mgr
        .spawn_pane("powershell.exe", &["-NoProfile", "-Command", &ps_cmd], None, 80, 24, &[], "c")
        .unwrap();
    mgr.wait_for_output_containing(&pane, "GC_PID=", Duration::from_secs(12))
        .unwrap();
    let gc_pid: u32 = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();

    mgr.kill_pane(&pane).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let alive = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &format!("if (Get-Process -Id {} -ErrorAction SilentlyContinue) {{ exit 1 }} else {{ exit 0 }}", gc_pid)])
        .output()
        .unwrap();
    assert!(alive.status.success(), "ConPTY kill_pane left grandchild alive!");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    mgr.remove_pane(&pane).unwrap();
}
