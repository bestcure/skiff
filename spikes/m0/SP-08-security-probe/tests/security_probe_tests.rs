#![cfg(windows)]

use sp08_security_probe::{
    check_secret_or_ads_component, open_confined_write_nt_relative_with_hook,
    open_write_pathname_with_hook_for_repro, set_dir_junction_in_place, share_read_only_flag,
    share_read_write_flag,
};
use std::io::Write;
use std::path::Path;

#[test]
fn cdx_w2_030_deterministic_repro_vs_ntcreatefile_and_share_mode_guards() {
    let base = std::env::current_dir()
        .unwrap()
        .join("tmp")
        .join("cdx030_probe");
    let _ = std::fs::remove_dir_all(&base);
    let wt = base.join("worktree");
    let outside = base.join("outside");
    let sub_buggy = wt.join("sub_buggy");
    let sub_nt = wt.join("sub_nt");
    let sub_ro_share = wt.join("sub_ro_share");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(&sub_buggy).unwrap();
    std::fs::create_dir_all(&sub_nt).unwrap();
    std::fs::create_dir_all(&sub_ro_share).unwrap();

    // 1. DETERMINISTIC CDX-W2-030 REPRODUCTION:
    //    Holding parent with FILE_SHARE_WRITE + opening leaf by pathname allows in-place
    //    FSCTL_SET_REPARSE_POINT to create an outside file before post-check catches it!
    let escaped_by_repro = outside.join("leaked_by_cdx030.txt");
    let buggy_res = open_write_pathname_with_hook_for_repro(
        &wt,
        Path::new("sub_buggy\\leaked_by_cdx030.txt"),
        |pinned| {
            set_dir_junction_in_place(pinned, &outside)
                .expect("in-place FSCTL_SET_REPARSE_POINT succeeds under FILE_SHARE_WRITE");
        },
    );
    assert!(
        buggy_res.is_err() && buggy_res.unwrap_err().contains("post_open_escaped_created_file"),
        "pathname-based fallback only detected escape AFTER creating outside file"
    );
    assert!(
        escaped_by_repro.exists(),
        "CDX-W2-030 reproduced deterministically: outside file was created!"
    );

    // 2. APPROACH A (NtCreateFile RootDirectory relative open + handle revalidate):
    //    Even when parent handle had FILE_SHARE_WRITE and attacker runs FSCTL_SET_REPARSE_POINT
    //    in-place, ZERO outside file is created!
    let nt_out_file = outside.join("blocked_by_nt.txt");
    let mut hook_err: Option<String> = None;
    let nt_res = open_confined_write_nt_relative_with_hook(
        &wt,
        Path::new("sub_nt\\blocked_by_nt.txt"),
        false,
        share_read_write_flag(),
        |pinned| {
            hook_err = set_dir_junction_in_place(pinned, &outside).err();
        },
    );
    assert!(hook_err.is_none(), "in-place FSCTL ran against FILE_SHARE_WRITE dir");
    assert!(nt_res.is_err(), "NtCreateFile path MUST fail closed on reparse mutation");
    assert!(
        !nt_out_file.exists(),
        "CRITICAL: Approach A MUST NOT create any outside file!"
    );

    // 3. APPROACH B (Omitting FILE_SHARE_WRITE -> share_mode(FILE_SHARE_READ)):
    //    a) In-place FSCTL_SET_REPARSE_POINT is blocked upfront at Open(parent) with ERROR_SHARING_VIOLATION (32)!
    let ro_out_file = outside.join("blocked_by_ro_share.txt");
    let mut ro_hook_err: Option<String> = None;
    let ro_res = open_confined_write_nt_relative_with_hook(
        &wt,
        Path::new("sub_ro_share\\blocked_by_ro_share.txt"),
        false,
        share_read_only_flag(),
        |pinned| {
            ro_hook_err = set_dir_junction_in_place(pinned, &outside).err();
        },
    );
    let err_txt = ro_hook_err.expect("FSCTL_SET_REPARSE_POINT handle open MUST be denied under FILE_SHARE_READ-only parent pin");
    assert!(
        err_txt.contains("32") || err_txt.to_ascii_lowercase().contains("used by another process"),
        "expected ERROR_SHARING_VIOLATION (32), got: {}",
        err_txt
    );
    assert!(ro_res.is_ok(), "sub_ro_share stayed untouched so legitimate write inside worktree succeeded: {:?}", ro_res);
    assert!(!ro_out_file.exists());

    //    b) Compatibility check for Approach B: while parent is pinned with FILE_SHARE_READ only,
    //       can a concurrent reader/writer still create or open sibling regular files inside sub_ro_share?
    let sub_compat = wt.join("sub_compat");
    std::fs::create_dir_all(&sub_compat).unwrap();
    let mut sibling_write_err: Option<String> = None;
    let compat_res = open_confined_write_nt_relative_with_hook(
        &wt,
        Path::new("sub_compat\\target.txt"),
        true,
        share_read_only_flag(),
        |pinned| {
            sibling_write_err = std::fs::write(pinned.join("sibling.txt"), b"ok")
                .err()
                .map(|e| e.to_string());
        },
    );
    assert!(compat_res.is_ok());
    assert!(
        sibling_write_err.is_none(),
        "sibling regular file creation MUST still coexist while dir handle uses FILE_SHARE_READ: {:?}",
        sibling_write_err
    );

    // Cleanup reparse points safely before deleting tree
    let _ = std::process::Command::new("cmd")
        .args(["/C", "rmdir", &sub_buggy.display().to_string()])
        .output();
    let _ = std::process::Command::new("cmd")
        .args(["/C", "rmdir", &sub_nt.display().to_string()])
        .output();
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn cld_w2_028_ads_hardlink_dangling_symlink_and_safe_overwrite_via_ntcreatefile() {
    let base = std::env::current_dir()
        .unwrap()
        .join("tmp")
        .join("ads_nt_probe");
    let _ = std::fs::remove_dir_all(&base);
    let wt = base.join("worktree");
    let outside = base.join("outside");
    std::fs::create_dir_all(&wt).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), b"OUTSIDE_UNTOUCHED").unwrap();

    // 1. CLD-W2-028: Block ALL NTFS Alternate Data Streams (`:stream`) upfront
    for ads in [".env:x", ".env::$DATA", "allowed.txt:hidden", "sub\\file.txt:stream"] {
        let e = check_secret_or_ads_component(Path::new(ads)).unwrap_err();
        assert!(e.contains("ntfs_ads_blocked"), "expected ADS block for {}: {}", ads, e);
        assert!(
            open_confined_write_nt_relative_with_hook(
                &wt,
                Path::new(ads),
                false,
                share_read_only_flag(),
                |_| {}
            )
            .is_err()
        );
    }

    // 2. Hardlink overwrite fails BEFORE truncation (outside content preserved!)
    let hl_path = wt.join("hardlinked.txt");
    assert!(std::process::Command::new("cmd")
        .args([
            "/C",
            "mklink",
            "/H",
            &hl_path.display().to_string(),
            &outside.join("secret.txt").display().to_string(),
        ])
        .output()
        .unwrap()
        .status
        .success());
    let hl_err = open_confined_write_nt_relative_with_hook(
        &wt,
        Path::new("hardlinked.txt"),
        false,
        share_read_only_flag(),
        |_| {},
    )
    .unwrap_err();
    assert!(hl_err.contains("hardlink_escape_blocked"), "got {}", hl_err);
    assert_eq!(
        std::fs::read_to_string(outside.join("secret.txt")).unwrap(),
        "OUTSIDE_UNTOUCHED"
    );

    // 3. Dangling symlink rejected via FILE_OPEN_REPARSE_POINT_NT & zero outside creation
    let dang = wt.join("dangling.txt");
    let dang_target = outside.join("must_not_exist.txt");
    let symlink_created = std::os::windows::fs::symlink_file(&dang_target, &dang).is_ok();
    assert!(symlink_created, "Developer Mode/symlink permission present in SP-08 verification env");
    let sym_err = open_confined_write_nt_relative_with_hook(
        &wt,
        Path::new("dangling.txt"),
        false,
        share_read_only_flag(),
        |_| {},
    )
    .unwrap_err();
    assert!(sym_err.contains("reparse_point_blocked"), "got {}", sym_err);
    assert!(!dang_target.exists());

    // 4. Legitimate create_new + shorter overwrite inside worktree
    {
        let (mut f1, _) = open_confined_write_nt_relative_with_hook(
            &wt,
            Path::new("safe.txt"),
            true,
            share_read_only_flag(),
            |_| {},
        )
        .unwrap();
        f1.write_all(b"LONG_INITIAL_CONTENT").unwrap();
    }
    {
        let (mut f2, _) = open_confined_write_nt_relative_with_hook(
            &wt,
            Path::new("safe.txt"),
            false,
            share_read_only_flag(),
            |_| {},
        )
        .unwrap();
        f2.write_all(b"OK").unwrap();
    }
    assert_eq!(std::fs::read_to_string(wt.join("safe.txt")).unwrap(), "OK");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn empirical_ntcreatefile_after_reparse_vs_share_read_watcher_coexistence() {
    use sp08_security_probe::raw_nt_create_relative_for_probe;
    use std::ffi::OsStr;
    use std::os::windows::fs::OpenOptionsExt;

    let base = std::env::current_dir()
        .unwrap()
        .join("tmp")
        .join("kernel_check");
    let _ = std::fs::remove_dir_all(&base);
    let outside = base.join("outside");
    let dir_a = base.join("dir_a");
    let dir_w = base.join("dir_w");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_w).unwrap();

    // 1. Check whether `NtCreateFile(RootDirectory = open_parent_handle, "leaf.txt")`
    //    WITHOUT share protection resolves through an in-place FSCTL mount point!
    let p_rw = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0x0200_0000 | 0x0020_0000)
        .share_mode(1 | 2)
        .open(&dir_a)
        .unwrap();
    set_dir_junction_in_place(&dir_a, &outside).unwrap();
    let probe_res = raw_nt_create_relative_for_probe(&p_rw, OsStr::new("direct_nt.txt"), false);
    let nt_escaped_when_share_write = outside.join("direct_nt.txt").exists();
    let nt_status = match &probe_res {
        Ok((_, info)) => format!("Ok(iosb_info={})", info),
        Err(e) => e.clone(),
    };
    assert!(!nt_escaped_when_share_write);
    drop(probe_res);
    drop(p_rw);
    println!(
        "EMPIRICAL_NT_AFTER_FSCTL_UNDER_SHARE_WRITE: escaped_created={} nt_status={}",
        nt_escaped_when_share_write, nt_status
    );

    // 2. Check compatibility: can we open `dir_w` with `share_mode(FILE_SHARE_READ)` while
    //    a simulated directory watcher holds a read-only handle (`share_mode(1|2|4)`)?
    let watcher_h = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0x0200_0000)
        .share_mode(1 | 2 | 4)
        .open(&dir_w)
        .unwrap();
    let pin_ro = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(0x0200_0000 | 0x0020_0000)
        .share_mode(1)
        .open(&dir_w);
    assert!(
        pin_ro.is_ok(),
        "pinning parent with FILE_SHARE_READ MUST coexist with read-only dir watchers: {:?}",
        pin_ro.err()
    );
    drop(pin_ro);
    drop(watcher_h);

    let _ = std::process::Command::new("cmd")
        .args(["/C", "rmdir", &dir_a.display().to_string()])
        .output();
    let _ = std::fs::remove_dir_all(&base);
}
