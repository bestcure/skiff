use sp04_pty_host::PtyHostManager;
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
            "chcp 65001 >nul && powershell -NoProfile -Command \"$esc=[char]27; Write-Host ($esc+'[32mPANE_{}_한글테스트'+$esc+'[0m')\"\r\n",
            idx
        );
        mgr.write_input(pane, "ctrl-a", cmd.as_bytes()).unwrap();
    }

    for (idx, pane) in &panes {
        let expected = format!("PANE_{}_한글테스트", idx);
        let snap = mgr
            .wait_for_output_containing(pane, &expected, Duration::from_secs(12))
            .expect("pane output with Korean UTF-8 + ANSI");
        assert!(
            snap.text_tail.contains('\x1b'),
            "ConPTY must emit ANSI VT sequences"
        );
        mgr.kill_pane(pane).unwrap();
    }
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

    // 1. Dynamic resize reflected inside live shell RawUI.WindowSize
    mgr.resize(&pane, "host-desktop", 110, 35).unwrap();
    mgr.write_input(
        &pane,
        "host-desktop",
        b"$s=$Host.UI.RawUI.WindowSize; Write-Output \"SIZE=$($s.Width)x$($s.Height)\"\r\n",
    )
    .unwrap();
    mgr.wait_for_output_containing(&pane, "SIZE=110x35", Duration::from_secs(10))
        .unwrap();

    // 2. Lease enforcement + remote takeover + revoke
    assert!(
        mgr.write_input(&pane, "unauthorized-phone", b"echo PWN\r\n")
            .is_err(),
        "unauthorized observer must be denied write access"
    );
    assert!(
        mgr.acquire_control_lease(&pane, "unauthorized-phone")
            .is_err(),
        "acquire must reject when another controller holds lease"
    );
    mgr.revoke_control_lease(&pane, Some("remote-mac"))
        .unwrap();
    assert!(mgr.write_input(&pane, "host-desktop", b"echo OLD\r\n").is_err());

    // 3. UI Detach -> process emits while detached -> UI Reattach from cursor recovers missed output
    let before_detach = mgr.snapshot_from_seq(&pane, 0).unwrap();
    mgr.write_input(&pane, "remote-mac", b"Write-Output 'WHILE_DETACHED_TOKEN_88'\r\n")
        .unwrap();
    std::thread::sleep(Duration::from_millis(800));

    let reattached = mgr.snapshot_from_seq(&pane, before_detach.latest_seq).unwrap();
    assert!(
        reattached.text_tail.contains("WHILE_DETACHED_TOKEN_88"),
        "reattach from last seq must recover output emitted while detached"
    );
    assert!(!reattached.exited, "detaching UI must NOT kill PTY child");

    // Revoke all control -> no client can write until re-acquired
    mgr.revoke_control_lease(&pane, None).unwrap();
    assert!(mgr.write_input(&pane, "remote-mac", b"echo REVOKED\r\n").is_err());

    mgr.kill_pane(&pane).unwrap();
}

#[test]
fn ring_buffer_scrollback_bounds_memory_on_high_volume_output() {
    let mgr = PtyHostManager::new(2048); // 2KB bounded cap for deterministic truncation check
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
    assert!(snap.buffered_bytes <= 2048, "ring buffer exceeded hard cap");
    assert!(snap.dropped_bytes > 0, "overflow must report dropped_bytes explicitly");
    assert!(snap.total_bytes_emitted > snap.buffered_bytes as u64);

    mgr.kill_pane(&pane).unwrap();
}
