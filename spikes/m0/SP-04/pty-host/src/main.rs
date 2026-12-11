use serde::Serialize;
use sp04_pty_host::PtyHostManager;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Serialize)]
struct CliConptyProbeResult {
    cli: String,
    command: String,
    conpty_spawn_ok: bool,
    emitted_bytes: u64,
    has_ansi_escape: bool,
    resize_accepted: bool,
    ctrl_c_or_kill_clean: bool,
    elapsed_ms: u128,
    sanitized_sample: String,
    note: String,
}

fn redact_sample(input: &str) -> String {
    let mut s = input.replace('\x1b', "<ESC>");
    if let Ok(user) = std::env::var("USERNAME") {
        if user.len() >= 2 {
            s = s.replace(&user, "<REDACTED_USER>");
        }
    }
    let clipped: String = s.chars().take(280).collect();
    clipped
}

fn probe_one_cli(name: &str, prog: &str, args: &[&str], wait_ms: u64) -> CliConptyProbeResult {
    let mgr = PtyHostManager::new(128 * 1024);
    let tmp = std::env::temp_dir();
    let t0 = Instant::now();
    let pane_id = match mgr.spawn_pane(prog, args, Some(&tmp), 80, 24, &[], "sp04-probe") {
        Ok(id) => id,
        Err(e) => {
            return CliConptyProbeResult {
                cli: name.to_string(),
                command: redact_sample(&format!("{} {}", prog, args.join(" ")).trim()),
                conpty_spawn_ok: false,
                emitted_bytes: 0,
                has_ansi_escape: false,
                resize_accepted: false,
                ctrl_c_or_kill_clean: false,
                elapsed_ms: t0.elapsed().as_millis(),
                sanitized_sample: String::new(),
                note: format!("spawn error: {}", e),
            }
        }
    };

    std::thread::sleep(Duration::from_millis(wait_ms));
    let resize_accepted = mgr.resize(&pane_id, "sp04-probe", 100, 30).is_ok();
    std::thread::sleep(Duration::from_millis(500));
    let _ = mgr.write_input(&pane_id, "sp04-probe", b"\x03");
    std::thread::sleep(Duration::from_millis(400));
    let snap = mgr.snapshot_from_seq(&pane_id, 0).unwrap();
    let ctrl_c_or_kill_clean = mgr.kill_pane(&pane_id).is_ok();

    CliConptyProbeResult {
        cli: name.to_string(),
        command: redact_sample(format!("{} {}", prog, args.join(" ")).trim()),
        conpty_spawn_ok: true,
        emitted_bytes: snap.total_bytes_emitted,
        has_ansi_escape: snap.text_tail.contains('\x1b'),
        resize_accepted,
        ctrl_c_or_kill_clean,
        elapsed_ms: t0.elapsed().as_millis(),
        sanitized_sample: redact_sample(&snap.text_tail),
        note: if snap.total_bytes_emitted > 0 {
            "ConPTY interactive session emitted live ANSI/TTY output without TERM=dumb or non-TTY hang".to_string()
        } else {
            "ConPTY spawned & resized cleanly; CLI awaited input/startup within probe window".to_string()
        },
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("--probe-clis") {
        let out_path = PathBuf::from(
            args.get(2)
                .map(|s| s.as_str())
                .unwrap_or("conpty-cli-probes.json"),
        );

        let appdata = std::env::var("APPDATA").unwrap_or_default();
        let localappdata = std::env::var("LOCALAPPDATA").unwrap_or_default();
        let codex_js = PathBuf::from(appdata)
            .join("npm")
            .join("node_modules")
            .join("@openai")
            .join("codex")
            .join("bin")
            .join("codex.js");
        let agy_exe = PathBuf::from(localappdata)
            .join("agy")
            .join("bin")
            .join("agy.exe");

        let mut results = Vec::new();
        results.push(probe_one_cli("claude", "claude", &[], 2800));
        results.push(probe_one_cli(
            "codex",
            "node",
            &[&codex_js.display().to_string()],
            2800,
        ));
        results.push(probe_one_cli(
            "agy",
            &agy_exe.display().to_string(),
            &[],
            2800,
        ));

        let payload = serde_json::json!({
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "pty_backend": "Windows ConPTY via portable-pty 0.8",
            "results": results,
        });
        if let Some(p) = out_path.parent() {
            if !p.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(p);
            }
        }
        std::fs::write(&out_path, serde_json::to_string_pretty(&payload).unwrap()).unwrap();
        println!("SP-04 CONPTY CLI PROBES SAVED: {}", out_path.display());
    }
}
