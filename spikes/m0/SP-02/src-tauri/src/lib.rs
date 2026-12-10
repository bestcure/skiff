use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Manager, State};

struct ProbeState {
    started_at: Instant,
    setup_elapsed_ms: Mutex<f64>,
    probe_mode: bool,
    out_dir: Option<PathBuf>,
    run_label: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeReportPayload {
    dom_loaded_ms: f64,
    first_paint_ms: f64,
    inner_width: u32,
    inner_height: u32,
    device_pixel_ratio: f64,
    clipboard_roundtrip_ok: bool,
    clipboard_error: Option<String>,
    intercepted_shortcuts: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProbeResponse {
    probe_mode: bool,
    setup_elapsed_ms: f64,
    total_startup_ms: f64,
    platform: String,
}

#[tauri::command]
fn diag_log(state: State<'_, ProbeState>, msg: String) {
    if let Some(out_dir) = &state.out_dir {
        let _ = std::fs::create_dir_all(out_dir);
        let p = out_dir.join("sp02-diag.log");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            use std::io::Write;
            let _ = writeln!(f, "[{:.2}ms] {}", state.started_at.elapsed().as_secs_f64() * 1000.0, msg);
        }
    }
}

#[tauri::command]
fn report_probe_ready(
    app: AppHandle,
    state: State<'_, ProbeState>,
    payload: ProbeReportPayload,
) -> Result<ProbeResponse, String> {
    let total_startup_ms = state.started_at.elapsed().as_secs_f64() * 1000.0;
    let setup_elapsed_ms = *state.setup_elapsed_ms.lock().unwrap();
    let platform = std::env::consts::OS.to_string();

    if state.probe_mode {
        if let Some(out_dir) = &state.out_dir {
            std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;

            let csv_path = out_dir.join("startup-timings.csv");
            let write_header = !csv_path.exists();
            let mut csv_line = String::new();
            if write_header {
                csv_line.push_str(
                    "run_label,platform,setup_elapsed_ms,dom_loaded_ms,first_paint_ms,total_startup_ms\n",
                );
            }
            csv_line.push_str(&format!(
                "{},{},{:.2},{:.2},{:.2},{:.2}\n",
                state.run_label,
                platform,
                setup_elapsed_ms,
                payload.dom_loaded_ms,
                payload.first_paint_ms,
                total_startup_ms
            ));
            use std::io::Write;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&csv_path)
                .map_err(|e| e.to_string())?;
            f.write_all(csv_line.as_bytes()).map_err(|e| e.to_string())?;

            let cap_json = serde_json::json!({
                "platform": platform,
                "arch": std::env::consts::ARCH,
                "run_label": state.run_label,
                "setup_elapsed_ms": (setup_elapsed_ms * 100.0).round() / 100.0,
                "dom_loaded_ms": payload.dom_loaded_ms,
                "first_paint_ms": payload.first_paint_ms,
                "total_startup_ms": (total_startup_ms * 100.0).round() / 100.0,
                "window_inner_width": payload.inner_width,
                "window_inner_height": payload.inner_height,
                "device_pixel_ratio": payload.device_pixel_ratio,
                "clipboard_roundtrip_ok": payload.clipboard_roundtrip_ok,
                "clipboard_error": payload.clipboard_error,
                "intercepted_shortcuts_js": payload.intercepted_shortcuts,
            });
            std::fs::write(
                out_dir.join("platform-capabilities.json"),
                serde_json::to_string_pretty(&cap_json).unwrap(),
            )
            .map_err(|e| e.to_string())?;
        }

        let app_clone = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            app_clone.exit(0);
        });
    }

    Ok(ProbeResponse {
        probe_mode: state.probe_mode,
        setup_elapsed_ms,
        total_startup_ms,
        platform,
    })
}

pub fn run() {
    let started_at = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let mut probe_mode = false;
    let mut out_dir: Option<PathBuf> = None;
    let mut run_label = "run".to_string();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--sp02-probe" => {
                probe_mode = true;
                i += 1;
            }
            "--out-dir" if i + 1 < args.len() => {
                out_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--run-label" if i + 1 < args.len() => {
                run_label = args[i + 1].clone();
                i += 2;
            }
            _ => i += 1,
        }
    }

    let state = ProbeState {
        started_at,
        setup_elapsed_ms: Mutex::new(0.0),
        probe_mode,
        out_dir,
        run_label,
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(state)
        .setup(|app| {
            let st = app.state::<ProbeState>();
            let elapsed = st.started_at.elapsed().as_secs_f64() * 1000.0;
            *st.setup_elapsed_ms.lock().unwrap() = elapsed;
            if let Some(out_dir) = &st.out_dir {
                let _ = std::fs::create_dir_all(out_dir);
                let _ = std::fs::write(
                    out_dir.join("sp02-diag.log"),
                    format!("[{:.2}ms] RUST_SETUP_OK\n", elapsed),
                );
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![diag_log, report_probe_ready])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
