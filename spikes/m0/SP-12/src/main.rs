use bytes::Bytes;
use http_body_util::BodyExt;
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as RustlsError, SignatureScheme};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sp06_remote_protocol::{
    build_router, CommandEnvelope, DeviceRole, PairingCompleteRequest,
    PairingCompleteResponse, RemoteBindPolicy, RunningHttpsServer, PROTOCOL_VERSION,
};
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinSet;
use tokio_rustls::TlsConnector;
use tower::ServiceExt;

#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
#[cfg(windows)]
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Clone, Serialize)]
struct ProcMemorySample {
    platform_metric_basis: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    working_set_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    private_bytes_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resident_size_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    phys_footprint_mb: Option<f64>,
    cpu_pct_over_window: f64,
}

impl ProcMemorySample {
    fn footprint_or_private_mb(&self) -> f64 {
        self.phys_footprint_mb
            .or(self.private_bytes_mb)
            .expect("ProcMemorySample missing footprint/private metric")
    }

    fn resident_or_ws_mb(&self) -> f64 {
        self.resident_size_mb
            .or(self.working_set_mb)
            .expect("ProcMemorySample missing resident/working_set metric")
    }
}

#[derive(Serialize)]
struct LatencyStats {
    samples: usize,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
}

#[derive(Serialize)]
struct SchedulerGovernorResult {
    bounded_capacity: usize,
    background_flood_sent: usize,
    background_delivered_to_consumer: usize,
    explicit_drops_counted: usize,
    consumer_received_truncation_marker: bool,
    marker_reported_dropped_count: usize,
    critical_slot_reserved_and_dispatched: usize,
    critical_concurrent_dispatch_latency: LatencyStats,
    governor_normal_peak_workers: usize,
    governor_high_throttled_peak_workers: usize,
    governor_critical_blocks_new_bg_admission: bool,
    tasks_spawned: usize,
    tasks_joined: usize,
    agents_silently_killed_measured: usize,
}

#[derive(Serialize)]
struct MultiPtyResult {
    pty_count: usize,
    metric_basis: &'static str,
    runtime_before_mb: ProcMemorySample,
    runtime_during_4_ptys_mb: ProcMemorySample,
    runtime_delta_footprint_or_private_mb: f64,
    pty_children_resident_or_ws_total_mb: Option<f64>,
    pty_children_footprint_or_private_total_mb: Option<f64>,
    pty_children_verified_alive: usize,
    pty_children_sampled: usize,
    pty_child_sampling_errors: Vec<String>,
    runtime_after_close_mb: ProcMemorySample,
    pty_setup_total_ms: f64,
}

#[derive(Serialize)]
struct SoakResult {
    duration_secs: u64,
    metric_basis: &'static str,
    total_events_processed: usize,
    joinset_tasks_spawned: usize,
    joinset_tasks_joined: usize,
    orphan_tasks_remaining: usize,
    t0_footprint_or_private_mb: f64,
    mid_footprint_or_private_mb: f64,
    end_footprint_or_private_mb: f64,
    delta_end_minus_t0_mb: f64,
    note: &'static str,
}

#[derive(Serialize)]
struct RemoteVsAdeResult {
    samples: usize,
    direct_ade_in_process_handler: LatencyStats,
    loopback_e2e_https_command: LatencyStats,
    injected_60ms_relay_e2e_https_command: LatencyStats,
}

#[derive(Serialize)]
struct Sp12RustReport {
    os: &'static str,
    arch: &'static str,
    build_profile: &'static str,
    initial_targets_unchanged: serde_json::Value,
    runtime_idle_sp06_host: ProcMemorySample,
    multi_pty_4_concurrent: MultiPtyResult,
    scheduler_backpressure_governor: SchedulerGovernorResult,
    remote_vs_ade_separation: RemoteVsAdeResult,
    short_churn_soak: SoakResult,
}

#[derive(Debug)]
struct BenchCertVerifier {
    expected_sha256: String,
}

impl ServerCertVerifier for BenchCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        let mut h = Sha256::new();
        h.update(end_entity.as_ref());
        if format!("{:x}", h.finalize()) == self.expected_sha256 {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(RustlsError::General("cert fp mismatch".into()))
        }
    }

    #[allow(deprecated)]
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    #[allow(deprecated)]
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    #[allow(deprecated)]
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn calc_stats(mut vals: Vec<f64>) -> LatencyStats {
    if vals.is_empty() {
        return LatencyStats {
            samples: 0,
            p50_ms: 0.0,
            p95_ms: 0.0,
            p99_ms: 0.0,
            max_ms: 0.0,
        };
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = |p: f64| -> f64 {
        let i = ((vals.len() - 1) as f64 * p).round() as usize;
        round3(vals[i.min(vals.len() - 1)])
    };
    LatencyStats {
        samples: vals.len(),
        p50_ms: idx(0.50),
        p95_ms: idx(0.95),
        p99_ms: idx(0.99),
        max_ms: round3(*vals.last().unwrap()),
    }
}

#[cfg(windows)]
fn filetime_to_us(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32 | (ft.dwLowDateTime as u64)) / 10
}

#[cfg(windows)]
fn sample_process_by_pid(pid: Option<u32>, window: Duration) -> Result<ProcMemorySample, String> {
    unsafe {
        let (handle, owned) = match pid {
            Some(p) => (OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p), true),
            None => (GetCurrentProcess(), false),
        };
        if handle.is_null() {
            return Err(format!(
                "OpenProcess({:?}) failed: {}",
                pid,
                std::io::Error::last_os_error()
            ));
        }
        let mut c0: FILETIME = std::mem::zeroed();
        let mut e0: FILETIME = std::mem::zeroed();
        let mut k0: FILETIME = std::mem::zeroed();
        let mut u0: FILETIME = std::mem::zeroed();
        if GetProcessTimes(handle, &mut c0, &mut e0, &mut k0, &mut u0) == 0 {
            let err = std::io::Error::last_os_error();
            if owned {
                CloseHandle(handle);
            }
            return Err(format!("GetProcessTimes (t0) failed for {:?}: {}", pid, err));
        }
        let t0 = Instant::now();
        if !window.is_zero() {
            std::thread::sleep(window);
        }
        let mut c1: FILETIME = std::mem::zeroed();
        let mut e1: FILETIME = std::mem::zeroed();
        let mut k1: FILETIME = std::mem::zeroed();
        let mut u1: FILETIME = std::mem::zeroed();
        if GetProcessTimes(handle, &mut c1, &mut e1, &mut k1, &mut u1) == 0 {
            let err = std::io::Error::last_os_error();
            if owned {
                CloseHandle(handle);
            }
            return Err(format!("GetProcessTimes (t1) failed for {:?}: {}", pid, err));
        }
        let wall_us = t0.elapsed().as_micros().max(1) as f64;
        let cpu_us = (filetime_to_us(k1) + filetime_to_us(u1))
            .saturating_sub(filetime_to_us(k0) + filetime_to_us(u0)) as f64;

        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        if K32GetProcessMemoryInfo(handle, &mut pmc as *mut _ as *mut _, pmc.cb) == 0 {
            let err = std::io::Error::last_os_error();
            if owned {
                CloseHandle(handle);
            }
            return Err(format!("K32GetProcessMemoryInfo failed for {:?}: {}", pid, err));
        }
        if owned {
            CloseHandle(handle);
        }
        Ok(ProcMemorySample {
            platform_metric_basis: "windows_working_set_and_private_bytes",
            working_set_mb: Some(round3(pmc.WorkingSetSize as f64 / (1024.0 * 1024.0))),
            private_bytes_mb: Some(round3(pmc.PrivateUsage as f64 / (1024.0 * 1024.0))),
            resident_size_mb: None,
            phys_footprint_mb: None,
            cpu_pct_over_window: round3((cpu_us / wall_us) * 100.0),
        })
    }
}

#[cfg(target_os = "macos")]
fn sample_process_by_pid(pid: Option<u32>, window: Duration) -> Result<ProcMemorySample, String> {
    let target_pid = pid.unwrap_or_else(std::process::id);
    if target_pid == 0 || target_pid > i32::MAX as u32 {
        return Err(format!("invalid macOS target pid: {}", target_pid));
    }

    unsafe {
        #[allow(deprecated)]
        let mut tb = libc::mach_timebase_info { numer: 0, denom: 0 };
        #[allow(deprecated)]
        let kret = libc::mach_timebase_info(&mut tb);
        if kret != 0 || tb.denom == 0 {
            return Err(format!("mach_timebase_info failed (kern_return={})", kret));
        }

        let read_rusage = |p: u32| -> Result<libc::rusage_info_v4, String> {
            let mut info: libc::rusage_info_v4 = std::mem::zeroed();
            let rc = libc::proc_pid_rusage(
                p as libc::c_int,
                libc::RUSAGE_INFO_V4,
                (&mut info as *mut libc::rusage_info_v4).cast::<libc::rusage_info_t>(),
            );
            if rc != 0 {
                return Err(format!(
                    "proc_pid_rusage({}, RUSAGE_INFO_V4) failed: {}",
                    p,
                    std::io::Error::last_os_error()
                ));
            }
            Ok(info)
        };

        let r0 = read_rusage(target_pid)?;
        let t0 = Instant::now();
        if !window.is_zero() {
            std::thread::sleep(window);
        }
        let r1 = read_rusage(target_pid)?;
        let wall_ns = t0.elapsed().as_nanos().max(1) as f64;
        let ticks0 = (r0.ri_user_time as u128).saturating_add(r0.ri_system_time as u128);
        let ticks1 = (r1.ri_user_time as u128).saturating_add(r1.ri_system_time as u128);
        let delta_ticks = ticks1.saturating_sub(ticks0);
        let cpu_ns = delta_ticks
            .saturating_mul(tb.numer as u128)
            .checked_div(tb.denom as u128)
            .unwrap_or(0) as f64;

        Ok(ProcMemorySample {
            platform_metric_basis: "macos_rss_and_physical_footprint",
            working_set_mb: None,
            private_bytes_mb: None,
            resident_size_mb: Some(round3(r1.ri_resident_size as f64 / (1024.0 * 1024.0))),
            phys_footprint_mb: Some(round3(r1.ri_phys_footprint as f64 / (1024.0 * 1024.0))),
            cpu_pct_over_window: round3((cpu_ns / wall_ns) * 100.0),
        })
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn sample_process_by_pid(_pid: Option<u32>, _window: Duration) -> Result<ProcMemorySample, String> {
    Err(format!(
        "process sampler not implemented for platform '{}'",
        std::env::consts::OS
    ))
}

#[derive(Debug)]
enum BgQueueFrame {
    Data(usize),
    TruncationMarker { dropped: usize },
}

async fn run_concurrent_scheduler_and_governor() -> SchedulerGovernorResult {
    // 1. Live concurrent bounded queue + consumer-verified truncation marker + competing critical lane
    let bg_capacity = 256usize;
    let (bg_tx, mut bg_rx) = mpsc::channel::<BgQueueFrame>(bg_capacity);
    let (ctrl_tx, mut ctrl_rx) = mpsc::channel::<BgQueueFrame>(8);
    let (crit_tx, mut crit_rx) = mpsc::channel::<Instant>(128);

    let bg_delivered = Arc::new(AtomicUsize::new(0));
    let bg_dropped = Arc::new(AtomicUsize::new(0));
    let consumer_saw_marker = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let marker_dropped_val = Arc::new(AtomicUsize::new(0));

    let bg_delivered_c = bg_delivered.clone();
    let saw_marker_c = consumer_saw_marker.clone();
    let marker_val_c = marker_dropped_val.clone();

    let consumer_task = tokio::spawn(async move {
        let mut bg_open = true;
        let mut ctrl_open = true;
        while bg_open || ctrl_open {
            tokio::select! {
                maybe_ctrl = ctrl_rx.recv(), if ctrl_open => {
                    match maybe_ctrl {
                        Some(BgQueueFrame::TruncationMarker { dropped }) => {
                            saw_marker_c.store(true, Ordering::SeqCst);
                            marker_val_c.store(dropped, Ordering::SeqCst);
                        }
                        Some(BgQueueFrame::Data(_)) => {}
                        None => ctrl_open = false,
                    }
                }
                maybe_bg = bg_rx.recv(), if bg_open => {
                    match maybe_bg {
                        Some(BgQueueFrame::Data(id)) => {
                            let _ = id;
                            bg_delivered_c.fetch_add(1, Ordering::Relaxed);
                            if bg_delivered_c.load(Ordering::Relaxed) % 32 == 0 {
                                tokio::task::yield_now().await;
                            }
                        }
                        Some(BgQueueFrame::TruncationMarker { dropped }) => {
                            saw_marker_c.store(true, Ordering::SeqCst);
                            marker_val_c.store(dropped, Ordering::SeqCst);
                        }
                        None => bg_open = false,
                    }
                }
            }
        }
    });

    let bg_dropped_p = bg_dropped.clone();
    let flood_task = tokio::spawn(async move {
        let mut dropped_local = 0usize;
        for i in 0..20_000usize {
            if bg_tx.try_send(BgQueueFrame::Data(i)).is_err() {
                dropped_local += 1;
                bg_dropped_p.fetch_add(1, Ordering::Relaxed);
            }
            if i % 500 == 0 {
                tokio::task::yield_now().await;
            }
        }
        if dropped_local > 0 {
            ctrl_tx
                .send(BgQueueFrame::TruncationMarker {
                    dropped: dropped_local,
                })
                .await
                .unwrap();
        }
    });

    // Critical main-bot producer & receiver execute CONCURRENTLY while background storm is live
    let crit_producer = tokio::spawn(async move {
        for _ in 0..100usize {
            crit_tx.send(Instant::now()).await.unwrap();
            tokio::task::yield_now().await;
        }
    });
    let crit_consumer = tokio::spawn(async move {
        let mut lats = Vec::with_capacity(100);
        while let Some(t0) = crit_rx.recv().await {
            lats.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        lats
    });

    let (_, _, _, crit_latencies) =
        tokio::join!(flood_task, consumer_task, crit_producer, crit_consumer);
    let crit_latencies = crit_latencies.unwrap();
    assert!(
        consumer_saw_marker.load(Ordering::SeqCst),
        "consumer must receive explicit TruncationMarker over channel"
    );

    // 2. Real Semaphore-backed ResourceGovernor admission throttling (Normal cap=4 -> High cap=1 -> Critical cap=0)
    let sem = Arc::new(Semaphore::new(4));
    let active_now = Arc::new(AtomicUsize::new(0));
    let mut join_set = JoinSet::new();
    let mut spawned = 0usize;
    let mut joined = 0usize;

    // Normal phase: cap = 4 -> spawn 8 tasks
    let peak_normal = Arc::new(AtomicUsize::new(0));
    for _ in 0..8 {
        let s = sem.clone();
        let act = active_now.clone();
        let pk = peak_normal.clone();
        spawned += 1;
        join_set.spawn(async move {
            let _permit = s.acquire().await.unwrap();
            let cur = act.fetch_add(1, Ordering::SeqCst) + 1;
            pk.fetch_max(cur, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(8)).await;
            act.fetch_sub(1, Ordering::SeqCst);
        });
    }
    while let Some(r) = join_set.join_next().await {
        r.unwrap();
        joined += 1;
    }

    // High pressure: actually tighten Semaphore permits 4 -> 1 by acquiring & holding 3 permits
    let hold_high = sem.acquire_many(3).await.unwrap();
    let peak_high = Arc::new(AtomicUsize::new(0));
    for _ in 0..4 {
        let s = sem.clone();
        let act = active_now.clone();
        let pk = peak_high.clone();
        spawned += 1;
        join_set.spawn(async move {
            let _permit = s.acquire().await.unwrap();
            let cur = act.fetch_add(1, Ordering::SeqCst) + 1;
            pk.fetch_max(cur, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(5)).await;
            act.fetch_sub(1, Ordering::SeqCst);
        });
    }
    while let Some(r) = join_set.join_next().await {
        r.unwrap();
        joined += 1;
    }

    // Critical pressure: acquire remaining 1 permit -> background admission blocked cleanly without killing existing tasks
    let hold_crit = sem.acquire().await.unwrap();
    let critical_blocks = sem.try_acquire().is_err();
    assert!(critical_blocks);
    drop(hold_crit);
    drop(hold_high);

    let killed_measured = spawned.saturating_sub(joined);
    assert_eq!(killed_measured, 0);

    SchedulerGovernorResult {
        bounded_capacity: bg_capacity,
        background_flood_sent: 20_000,
        background_delivered_to_consumer: bg_delivered.load(Ordering::Relaxed),
        explicit_drops_counted: bg_dropped.load(Ordering::Relaxed),
        consumer_received_truncation_marker: consumer_saw_marker.load(Ordering::SeqCst),
        marker_reported_dropped_count: marker_dropped_val.load(Ordering::SeqCst),
        critical_slot_reserved_and_dispatched: crit_latencies.len(),
        critical_concurrent_dispatch_latency: calc_stats(crit_latencies),
        governor_normal_peak_workers: peak_normal.load(Ordering::SeqCst),
        governor_high_throttled_peak_workers: peak_high.load(Ordering::SeqCst),
        governor_critical_blocks_new_bg_admission: critical_blocks,
        tasks_spawned: spawned,
        tasks_joined: joined,
        agents_silently_killed_measured: killed_measured,
    }
}

fn run_multi_pty_bench() -> MultiPtyResult {
    use std::io::Write;
    let before = sample_process_by_pid(None, Duration::from_millis(250))
        .expect("sample runtime memory before PTY bench");
    let pty_sys = native_pty_system();
    let t0 = Instant::now();
    let mut sessions = Vec::with_capacity(4);

    for i in 0..4usize {
        let pair = pty_sys
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        #[cfg(windows)]
        let cmd = {
            let mut c = CommandBuilder::new("cmd.exe");
            c.args(["/Q", "/K", &format!("echo SKIFF_PTY_{i}")]);
            c
        };
        #[cfg(not(windows))]
        let cmd = CommandBuilder::new("/bin/sh");
        let child = pair.slave.spawn_command(cmd).unwrap();
        let pid = child.process_id();
        let mut reader = pair.master.try_clone_reader().unwrap();
        #[allow(unused_mut)]
        let mut writer = pair.master.take_writer().unwrap();
        #[cfg(not(windows))]
        {
            let _ = writeln!(writer, "echo SKIFF_PTY_{i}");
            let _ = writer.flush();
        }
        std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
            }
        });
        sessions.push((pair.master, writer, child, pid));
    }
    let setup_ms = round3(t0.elapsed().as_secs_f64() * 1000.0);
    let during = sample_process_by_pid(None, Duration::from_millis(450))
        .expect("sample runtime memory during 4 PTYs");

    let mut children_res = 0.0f64;
    let mut children_fp = 0.0f64;
    let mut children_alive = 0usize;
    let mut children_sampled = 0usize;
    let mut child_sampling_errors = Vec::new();
    for (idx, (_, _, child, pid_opt)) in sessions.iter_mut().enumerate() {
        match child.try_wait() {
            Ok(None) => {
                children_alive += 1;
                match pid_opt {
                    Some(pid) => match sample_process_by_pid(Some(*pid), Duration::ZERO) {
                        Ok(sample) => {
                            children_res += sample.resident_or_ws_mb();
                            children_fp += sample.footprint_or_private_mb();
                            children_sampled += 1;
                        }
                        Err(e) => {
                            child_sampling_errors.push(format!("pty[{idx}] pid={pid}: {e}"));
                        }
                    },
                    None => {
                        child_sampling_errors.push(format!("pty[{idx}]: child PID missing"));
                    }
                }
            }
            Ok(Some(status)) => {
                child_sampling_errors.push(format!("pty[{idx}] exited early ({status})"));
            }
            Err(e) => {
                child_sampling_errors.push(format!("pty[{idx}] try_wait failed: {e}"));
            }
        }
    }

    for (_, mut w, mut child, _) in sessions {
        #[cfg(windows)]
        let _ = w.write_all(b"exit\r\n");
        #[cfg(not(windows))]
        let _ = w.write_all(b"exit\n");
        let _ = child.kill();
        let _ = child.wait();
    }
    std::thread::sleep(Duration::from_millis(150));
    let after = sample_process_by_pid(None, Duration::from_millis(250))
        .expect("sample runtime memory after PTY close");

    let sampling_complete =
        child_sampling_errors.is_empty() && children_sampled == children_alive && children_alive == 4;

    MultiPtyResult {
        pty_count: 4,
        metric_basis: before.platform_metric_basis,
        runtime_delta_footprint_or_private_mb: round3(
            during.footprint_or_private_mb() - before.footprint_or_private_mb(),
        ),
        runtime_before_mb: before,
        runtime_during_4_ptys_mb: during,
        pty_children_resident_or_ws_total_mb: sampling_complete.then(|| round3(children_res)),
        pty_children_footprint_or_private_total_mb: sampling_complete.then(|| round3(children_fp)),
        pty_children_verified_alive: children_alive,
        pty_children_sampled: children_sampled,
        pty_child_sampling_errors: child_sampling_errors,
        runtime_after_close_mb: after,
        pty_setup_total_ms: setup_ms,
    }
}

async fn run_real_remote_vs_ade_bench(samples: usize) -> (ProcMemorySample, RemoteVsAdeResult) {
    let srv = RunningHttpsServer::start(RemoteBindPolicy::LocalLoopbackOnly, false, 0, None)
        .await
        .unwrap();
    let fp = srv.cert_fingerprint_sha256.clone();
    let idle_host_sample = tokio::task::spawn_blocking(move || {
        sample_process_by_pid(None, Duration::from_millis(500))
            .expect("sample idle host memory")
    })
    .await
    .unwrap();

    // Pair one BotTask device against real SP-06 server
    let ticket = srv.state.issue_pairing_ticket(DeviceRole::BotTask, 60_000, true).await;
    let app = build_router(srv.state.clone());
    let pair_req = Request::builder()
        .method(Method::POST)
        .uri("/api/pairing/complete")
        .header("content-type", "application/json")
        .body(axum::body::Body::from(
            serde_json::to_vec(&PairingCompleteRequest {
                pairing_code: ticket.pairing_code,
                device_name: "bench-client".into(),
            })
            .unwrap(),
        ))
        .unwrap();
    let pair_resp = app.clone().oneshot(pair_req).await.unwrap();
    let pair_bytes = pair_resp.into_body().collect().await.unwrap().to_bytes();
    let creds: PairingCompleteResponse = serde_json::from_slice(&pair_bytes).unwrap();

    // 1. Direct in-process ADE command handler (full parse + auth + mutex + HostEvent + JSON receipt, zero socket RTT)
    let mut ade_lats = Vec::with_capacity(samples);
    for i in 0..samples {
        let env = CommandEnvelope {
            command_id: format!("ade-{i}"),
            host_id: creds.host_id.clone(),
            protocol_version: PROTOCOL_VERSION.into(),
            actor_device_id: creds.device_id.clone(),
            target_id: "bot-main".into(),
            kind: "send_message".into(),
            payload: serde_json::json!({ "text": format!("ade bench {i}") }),
        };
        let body = serde_json::to_vec(&env).unwrap();
        let req = Request::builder()
            .method(Method::POST)
            .uri("/api/commands")
            .header("authorization", format!("Bearer {}", creds.token))
            .header("content-type", "application/json")
            .body(axum::body::Body::from(body))
            .unwrap();
        let t0 = Instant::now();
        let resp = app.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let _ = resp.into_body().collect().await.unwrap();
        ade_lats.push(t0.elapsed().as_secs_f64() * 1000.0);
    }

    // 2. Real TLS loopback E2E helper
    #[allow(deprecated)]
    let tls_cfg = ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(BenchCertVerifier { expected_sha256: fp }))
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(tls_cfg));

    async fn send_tls_cmd(
        connect_addr: SocketAddr,
        connector: &TlsConnector,
        creds: &PairingCompleteResponse,
        cmd_id: String,
    ) -> f64 {
        let t0 = Instant::now();
        let tcp = TcpStream::connect(connect_addr).await.unwrap();
        let server_name = ServerName::try_from("localhost").unwrap();
        let tls = connector.connect(server_name, tcp).await.unwrap();
        let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(tls))
            .await
            .unwrap();
        tokio::spawn(async move {
            let _ = conn.await;
        });
        let env = CommandEnvelope {
            command_id: cmd_id,
            host_id: creds.host_id.clone(),
            protocol_version: PROTOCOL_VERSION.into(),
            actor_device_id: creds.device_id.clone(),
            target_id: "bot-main".into(),
            kind: "send_message".into(),
            payload: serde_json::json!({ "text": "wire tls cmd" }),
        };
        let req = Request::builder()
            .method(Method::POST)
            .uri("/api/commands")
            .header("host", format!("127.0.0.1:{}", connect_addr.port()))
            .header("authorization", format!("Bearer {}", creds.token))
            .header("content-type", "application/json")
            .body(http_body_util::Full::new(Bytes::from(
                serde_json::to_vec(&env).unwrap(),
            )))
            .unwrap();
        let resp = sender.send_request(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let _ = resp.into_body().collect().await.unwrap();
        t0.elapsed().as_secs_f64() * 1000.0
    }

    let mut loopback_lats = Vec::with_capacity(samples);
    for i in 0..samples {
        loopback_lats.push(send_tls_cmd(srv.addr, &connector, &creds, format!("lo-{i}")).await);
    }

    // 3. Real TCP forwarding relay injecting actual 60ms async transport latency per connection
    let relay_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let relay_addr = relay_listener.local_addr().unwrap();
    let target_addr = srv.addr;
    let relay_task = tokio::spawn(async move {
        while let Ok((mut client_sock, _)) = relay_listener.accept().await {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(60)).await;
                if let Ok(mut backend_sock) = TcpStream::connect(target_addr).await {
                    let _ = tokio::io::copy_bidirectional(&mut client_sock, &mut backend_sock).await;
                }
            });
        }
    });

    let mut relay_lats = Vec::with_capacity(samples);
    for i in 0..samples {
        relay_lats.push(send_tls_cmd(relay_addr, &connector, &creds, format!("relay-{i}")).await);
    }
    relay_task.abort();

    (
        idle_host_sample,
        RemoteVsAdeResult {
            samples,
            direct_ade_in_process_handler: calc_stats(ade_lats),
            loopback_e2e_https_command: calc_stats(loopback_lats),
            injected_60ms_relay_e2e_https_command: calc_stats(relay_lats),
        },
    )
}

async fn run_short_soak(secs: u64) -> SoakResult {
    let t0_sample = sample_process_by_pid(None, Duration::from_millis(150))
        .expect("sample runtime memory at soak t0");
    let t0_mem = t0_sample.footprint_or_private_mb();
    let mut mid_mem = t0_mem;
    let start = Instant::now();
    let mut total = 0usize;
    let mut sampled_mid = false;
    let mut spawned = 0usize;
    let mut joined = 0usize;
    let mut join_set = JoinSet::new();

    while start.elapsed() < Duration::from_secs(secs) {
        for _ in 0..4 {
            spawned += 1;
            join_set.spawn(async move {
                let mut sum = 0usize;
                for k in 0..500usize {
                    sum += k;
                }
                sum
            });
        }
        while let Some(res) = join_set.join_next().await {
            res.unwrap();
            joined += 1;
            total += 500;
        }
        if !sampled_mid && start.elapsed() >= Duration::from_secs(secs / 2) {
            mid_mem = sample_process_by_pid(None, Duration::from_millis(100))
                .expect("sample runtime memory at soak mid")
                .footprint_or_private_mb();
            sampled_mid = true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let orphan_remaining = join_set.len();
    let end_mem = sample_process_by_pid(None, Duration::from_millis(150))
        .expect("sample runtime memory at soak end")
        .footprint_or_private_mb();

    SoakResult {
        duration_secs: secs,
        metric_basis: t0_sample.platform_metric_basis,
        total_events_processed: total,
        joinset_tasks_spawned: spawned,
        joinset_tasks_joined: joined,
        orphan_tasks_remaining: orphan_remaining,
        t0_footprint_or_private_mb: t0_mem,
        mid_footprint_or_private_mb: mid_mem,
        end_footprint_or_private_mb: end_mem,
        delta_end_minus_t0_mb: round3(end_mem - t0_mem),
        note: "Windows measures WorkingSet+PrivateUsage via K32GetProcessMemoryInfo; macOS measures ResidentSize+PhysicalFootprint via proc_pid_rusage(RUSAGE_INFO_V4) (metrics are NOT equivalent). 24h/72h soak deferred to M10.",
    }
}

#[tokio::main]
async fn main() {
    let mut soak_secs = 15u64;
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--soak-secs" && i + 1 < args.len() {
            soak_secs = args[i + 1].parse().unwrap_or(15);
            i += 2;
        } else {
            i += 1;
        }
    }

    let (idle_host_sample, remote_vs_ade) = run_real_remote_vs_ade_bench(20).await;
    let sched = run_concurrent_scheduler_and_governor().await;
    let multi_pty = run_multi_pty_bench();
    let soak = run_short_soak(soak_secs).await;

    let report = Sp12RustReport {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        build_profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        initial_targets_unchanged: serde_json::json!({
            "runtime_idle_mb": 50,
            "desktop_idle_mb": 200,
            "cold_startup_ms": 1500,
            "warm_startup_ms": 500
        }),
        runtime_idle_sp06_host: idle_host_sample,
        multi_pty_4_concurrent: multi_pty,
        scheduler_backpressure_governor: sched,
        remote_vs_ade_separation: remote_vs_ade,
        short_churn_soak: soak,
    };

    println!("{}", serde_json::to_string_pretty(&report).unwrap());

    if !report.multi_pty_4_concurrent.pty_child_sampling_errors.is_empty()
        || report.multi_pty_4_concurrent.pty_children_sampled
            != report.multi_pty_4_concurrent.pty_children_verified_alive
        || report.multi_pty_4_concurrent.pty_children_footprint_or_private_total_mb.is_none()
    {
        eprintln!(
            "sp12-perf-bench fail-closed: incomplete PTY child sampling: {:?}",
            report.multi_pty_4_concurrent.pty_child_sampling_errors
        );
        std::process::exit(1);
    }
}
