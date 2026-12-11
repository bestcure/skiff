use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, State, Url, WebviewBuilder, WebviewUrl,
    WebviewWindowBuilder,
};

struct Sp09State {
    probe_mode: bool,
    out_dir: Option<PathBuf>,
    preview_url: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sp09ProbePayload {
    panel_count_before: usize,
    panel_count_restored: usize,
    layout_json_bytes: usize,
    roundtrip_equal: bool,
    structural_layout_roundtrip_ok: bool,
    hidden_git_tick_before: usize,
    hidden_git_tick_after: usize,
    hidden_git_tick_progressed_while_inactive: bool,
    resize_observer_move_count: usize,
    child_webview_attach_ok: bool,
    child_webview_move_ok: bool,
    child_webview_hide_show_overlay_workaround_ok: bool,
    fallback_window_visible_ok: bool,
    fallback_window_close_ok: bool,
    airspace_constraint_note: String,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FallbackWindowResult {
    visible_ok: bool,
    close_ok: bool,
}

fn start_embedded_preview_http() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind preview http");
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let mut buf = [0u8; 512];
            let _ = s.read(&mut buf);
            let body = "<html><body style='background:#17171c;color:#c5c8ed;font-family:sans-serif'><h3>SP-09 Native Child WebView2 Origin</h3></body></html>";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    format!("http://127.0.0.1:{}/", port)
}

#[tauri::command]
async fn attach_child_preview(
    app: AppHandle,
    state: State<'_, Sp09State>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    log_probe_line(&state.out_dir, "IPC attach_child_preview entered");
    if let Some(existing) = app.get_webview("child-preview") {
        existing
            .set_position(LogicalPosition::new(x, y))
            .map_err(|e| e.to_string())?;
        existing
            .set_size(LogicalSize::new(width, height))
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    let main_win = app
        .get_window("main")
        .ok_or_else(|| "main window not found".to_string())?;
    let url: Url = state
        .preview_url
        .parse()
        .map_err(|e| format!("{}", e))?;
    let builder = WebviewBuilder::new("child-preview", WebviewUrl::External(url));
    main_win
        .add_child(
            builder,
            LogicalPosition::new(x, y),
            LogicalSize::new(width, height),
        )
        .map_err(|e| e.to_string())?;
    log_probe_line(&state.out_dir, "IPC attach_child_preview succeeded");
    Ok(())
}

#[tauri::command]
async fn move_child_preview(
    app: AppHandle,
    state: State<'_, Sp09State>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    log_probe_line(&state.out_dir, "IPC move_child_preview entered");
    let wv = app
        .get_webview("child-preview")
        .ok_or_else(|| "child-preview not attached".to_string())?;
    wv.set_position(LogicalPosition::new(x, y))
        .map_err(|e| e.to_string())?;
    wv.set_size(LogicalSize::new(width, height))
        .map_err(|e| e.to_string())?;
    log_probe_line(&state.out_dir, "IPC move_child_preview succeeded");
    Ok(())
}

#[tauri::command]
async fn set_child_preview_visible(
    app: AppHandle,
    state: State<'_, Sp09State>,
    visible: bool,
) -> Result<(), String> {
    log_probe_line(&state.out_dir, &format!("IPC set_child_preview_visible({})", visible));
    let wv = app
        .get_webview("child-preview")
        .ok_or_else(|| "child-preview not attached".to_string())?;
    if visible {
        wv.show().map_err(|e| e.to_string())
    } else {
        wv.hide().map_err(|e| e.to_string())
    }
}

#[tauri::command]
async fn open_fallback_preview_window(
    app: AppHandle,
    state: State<'_, Sp09State>,
) -> Result<FallbackWindowResult, String> {
    log_probe_line(&state.out_dir, "IPC open_fallback_preview_window entered");
    if let Some(w) = app.get_webview_window("fallback-preview") {
        w.close().map_err(|e| e.to_string())?;
    }
    let url: Url = state
        .preview_url
        .parse()
        .map_err(|e| format!("{}", e))?;
    let win = WebviewWindowBuilder::new(
        &app,
        "fallback-preview",
        WebviewUrl::External(url),
    )
    .title("Skiff Fallback Preview Window")
    .inner_size(480.0, 320.0)
    .visible(true)
    .build()
    .map_err(|e| e.to_string())?;

    let visible_ok = win.is_visible().map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(80));
    win.close().map_err(|e| e.to_string())?;
    log_probe_line(&state.out_dir, "IPC open_fallback_preview_window visible+close succeeded");
    Ok(FallbackWindowResult {
        visible_ok,
        close_ok: true,
    })
}

#[tauri::command]
async fn report_sp09_probe(
    app: AppHandle,
    state: State<'_, Sp09State>,
    payload: Sp09ProbePayload,
) -> Result<(), String> {
    log_probe_line(&state.out_dir, "IPC report_sp09_probe entered");
    if state.probe_mode {
        if let Some(ref out_dir) = state.out_dir {
            std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
            let out_json = serde_json::json!({
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
                "probe": payload,
                "macos_status": "Blocked (untested on Apple Silicon host; see docs/verification/macos-platform-repro.md)"
            });
            std::fs::write(
                out_dir.join("sp09-probe.json"),
                serde_json::to_string_pretty(&out_json).unwrap(),
            )
            .map_err(|e| e.to_string())?;
            log_probe_line(&state.out_dir, "sp09-probe.json written; exiting cleanly");
        }
        app.exit(0);
    }
    Ok(())
}

fn log_probe_line(out_dir: &Option<PathBuf>, msg: &str) {
    if let Some(ref d) = out_dir {
        let _ = std::fs::create_dir_all(d);
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(d.join("sp09-rust.log"))
        {
            let _ = writeln!(f, "{}", msg);
        }
    }
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let probe_mode = args.iter().any(|a| a == "--sp09-probe");
    let out_dir = args
        .windows(2)
        .find(|w| w[0] == "--out-dir")
        .map(|w| PathBuf::from(&w[1]));

    if probe_mode {
        if let Some(ref d) = out_dir {
            let _ = std::fs::create_dir_all(d);
            let _ = std::fs::remove_file(d.join("sp09-rust.log"));
        }
        log_probe_line(&out_dir, "sp09 run() entered in probe_mode");
    }

    let preview_url = start_embedded_preview_http();
    log_probe_line(&out_dir, &format!("preview server started at {}", preview_url));

    let watchdog_out = out_dir.clone();
    tauri::Builder::default()
        .manage(Sp09State {
            probe_mode,
            out_dir,
            preview_url,
        })
        .setup(move |app| {
            if probe_mode {
                let handle = app.handle().clone();
                let out_d = watchdog_out.clone();
                log_probe_line(&out_d, "tauri setup() reached; arming 15s fail-fast watchdog");
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(15));
                    log_probe_line(&out_d, "WATCHDOG EXPIRED after 15s without report_sp09_probe");
                    if let Some(ref d) = out_d {
                        let _ = std::fs::write(
                            d.join("sp09-probe-timeout.json"),
                            "{\"status\":\"timeout\",\"note\":\"report_sp09_probe not invoked within 15s\"}",
                        );
                    }
                    let _ = handle;
                    std::process::exit(2);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            attach_child_preview,
            move_child_preview,
            set_child_preview_visible,
            open_fallback_preview_window,
            report_sp09_probe
        ])
        .run(tauri::generate_context!())
        .expect("error while running sp09 tauri application");
}
