use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[cfg(windows)]
pub struct PaneJobObject {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for PaneJobObject {}
#[cfg(windows)]
unsafe impl Sync for PaneJobObject {}

#[cfg(windows)]
impl PaneJobObject {
    pub fn create_and_assign(pid: u32) -> Result<Self, String> {
        use std::mem::{size_of, zeroed};
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        };
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return Err(format!("CreateJobObjectW failed: {}", std::io::Error::last_os_error()));
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) == 0
            {
                CloseHandle(h);
                return Err(format!(
                    "SetInformationJobObject failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let proc_h = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if proc_h.is_null() {
                CloseHandle(h);
                return Err(format!("OpenProcess({}) failed: {}", pid, std::io::Error::last_os_error()));
            }
            let assigned = AssignProcessToJobObject(h, proc_h);
            CloseHandle(proc_h);
            if assigned == 0 {
                CloseHandle(h);
                return Err(format!(
                    "AssignProcessToJobObject({}) failed: {}",
                    pid,
                    std::io::Error::last_os_error()
                ));
            }
            Ok(Self { handle: h })
        }
    }
}

#[cfg(windows)]
impl Drop for PaneJobObject {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

/// Decodes raw terminal bytes incrementally across chunk boundaries without corrupting
/// split multi-byte UTF-8 sequences (e.g., 3-byte Korean Hangul characters).
pub fn decode_utf8_stream_incremental(chunk: &[u8], pending: &mut Vec<u8>) -> String {
    pending.extend_from_slice(chunk);
    let mut out = String::new();
    let mut offset = 0usize;
    while offset < pending.len() {
        match std::str::from_utf8(&pending[offset..]) {
            Ok(valid) => {
                out.push_str(valid);
                offset = pending.len();
            }
            Err(e) => {
                let valid_len = e.valid_up_to();
                if valid_len > 0 {
                    let valid = unsafe { std::str::from_utf8_unchecked(&pending[offset..offset + valid_len]) };
                    out.push_str(valid);
                    offset += valid_len;
                }
                match e.error_len() {
                    None => break,
                    Some(bad_len) => {
                        out.push('\u{FFFD}');
                        offset += bad_len;
                    }
                }
            }
        }
    }
    if offset > 0 {
        pending.drain(..offset);
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReattachSnapshot {
    pub pane_id: String,
    pub total_bytes_emitted: u64,
    pub dropped_bytes: u64,
    pub truncated: bool,
    pub buffered_bytes: usize,
    pub earliest_seq: u64,
    pub latest_seq: u64,
    pub active_controller: Option<String>,
    pub exited: bool,
    pub raw_bytes: Vec<u8>,
    pub text_tail: String,
}

/// Bounded per-pane chunk ring buffer with persistent sequential UTF-8 decoding
/// and monotonic sequence/truncation accounting (safe across cursor snapshots and
/// single reads larger than buffer capacity).
pub struct RingStreamBuffer {
    max_buffer_bytes: usize,
    current_buffer_bytes: usize,
    next_seq: u64,
    latest_seq_written: u64,
    highest_evicted_seq: u64,
    total_bytes_emitted: u64,
    dropped_bytes: u64,
    pending_utf8: Vec<u8>,
    chunks: VecDeque<(u64, Vec<u8>, String)>,
}

impl RingStreamBuffer {
    pub fn new(max_buffer_bytes: usize) -> Self {
        Self {
            max_buffer_bytes: max_buffer_bytes.max(1024),
            current_buffer_bytes: 0,
            next_seq: 1,
            latest_seq_written: 0,
            highest_evicted_seq: 0,
            total_bytes_emitted: 0,
            dropped_bytes: 0,
            pending_utf8: Vec::new(),
            chunks: VecDeque::new(),
        }
    }

    pub fn push_bytes(&mut self, bytes: &[u8]) {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.latest_seq_written = seq;
        self.total_bytes_emitted += bytes.len() as u64;

        // Decode once at ingress so multi-byte UTF-8 state persists across cursor snapshots.
        let decoded_chunk = decode_utf8_stream_incremental(bytes, &mut self.pending_utf8);

        if bytes.len() > self.max_buffer_bytes {
            while let Some((old_seq, old_raw, _)) = self.chunks.pop_front() {
                self.current_buffer_bytes -= old_raw.len();
                self.dropped_bytes += old_raw.len() as u64;
                self.highest_evicted_seq = self.highest_evicted_seq.max(old_seq);
            }
            let keep = self.max_buffer_bytes;
            let drop_len = bytes.len() - keep;
            let tail_raw = bytes[drop_len..].to_vec();
            let mut text_start = decoded_chunk.len().saturating_sub(keep);
            while text_start < decoded_chunk.len() && !decoded_chunk.is_char_boundary(text_start) {
                text_start += 1;
            }
            let tail_text = decoded_chunk[text_start..].to_string();
            self.dropped_bytes += drop_len as u64;
            self.highest_evicted_seq = self.highest_evicted_seq.max(seq);
            self.current_buffer_bytes = tail_raw.len();
            self.chunks.push_back((seq, tail_raw, tail_text));
            return;
        }

        self.current_buffer_bytes += bytes.len();
        self.chunks.push_back((seq, bytes.to_vec(), decoded_chunk));
        while self.current_buffer_bytes > self.max_buffer_bytes {
            if let Some((old_seq, old_raw, _)) = self.chunks.pop_front() {
                self.current_buffer_bytes -= old_raw.len();
                self.dropped_bytes += old_raw.len() as u64;
                self.highest_evicted_seq = self.highest_evicted_seq.max(old_seq);
            } else {
                break;
            }
        }
    }

    pub fn snapshot(
        &self,
        pane_id: &str,
        after_seq: u64,
        active_controller: Option<String>,
        exited: bool,
    ) -> ReattachSnapshot {
        let mut raw_bytes = Vec::new();
        let mut text_tail = String::new();
        for (seq, bytes, decoded) in &self.chunks {
            if *seq > after_seq {
                raw_bytes.extend_from_slice(bytes);
                text_tail.push_str(decoded);
            }
        }
        let earliest_seq = self.chunks.front().map(|(s, _, _)| *s).unwrap_or(0);
        let latest_seq = self.latest_seq_written;
        let truncated = self.dropped_bytes > 0
            && (self.chunks.is_empty()
                || after_seq < self.highest_evicted_seq
                || (earliest_seq > 0 && after_seq < earliest_seq - 1));
        ReattachSnapshot {
            pane_id: pane_id.to_string(),
            total_bytes_emitted: self.total_bytes_emitted,
            dropped_bytes: self.dropped_bytes,
            truncated,
            buffered_bytes: self.current_buffer_bytes,
            earliest_seq,
            latest_seq,
            active_controller,
            exited,
            raw_bytes,
            text_tail,
        }
    }
}

#[cfg(unix)]
fn enumerate_session_pids(target_sid: libc::pid_t) -> Vec<libc::pid_t> {
    let self_pid = unsafe { libc::getpid() };
    let mut result = Vec::new();
    if target_sid <= 1 {
        return result;
    }

    #[cfg(target_os = "macos")]
    {
        let est_count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
        let mut cap = if est_count > 0 {
            (est_count as usize).saturating_add(128)
        } else {
            2048
        }
        .max(1024);

        loop {
            let mut pids: Vec<libc::pid_t> = vec![0; cap];
            // libproc::proc_listallpids takes buffersize in BYTES and returns PID COUNT (not bytes).
            let buf_bytes = (pids.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
            let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), buf_bytes) };
            if count <= 0 {
                break;
            }
            let count_usize = (count as usize).min(pids.len());
            if count_usize == pids.len() && cap < 65536 {
                cap *= 2;
                continue;
            }
            for &p in &pids[..count_usize] {
                if p > 1 && p != self_pid && unsafe { libc::getsid(p) } == target_sid {
                    result.push(p);
                }
            }
            break;
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.flatten() {
                if let Some(pid) = entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.parse::<libc::pid_t>().ok())
                {
                    if pid > 1 && pid != self_pid && unsafe { libc::getsid(pid) } == target_sid {
                        result.push(pid);
                    }
                }
            }
        }
    }

    result
}

#[cfg(unix)]
pub struct PosixProcessGroup {
    pgid: i32,
    sid: i32,
    terminated: bool,
}

#[cfg(unix)]
impl PosixProcessGroup {
    pub fn from_child_pid(child_pid: u32) -> Result<Self, String> {
        if child_pid == 0 || child_pid > i32::MAX as u32 {
            return Err(format!("invalid unix child PID: {}", child_pid));
        }
        let pid = child_pid as libc::pid_t;
        let own_pgid = unsafe { libc::getpgrp() };
        let own_sid = unsafe { libc::getsid(0) };
        for attempt in 0..8 {
            let pgid = unsafe { libc::getpgid(pid) };
            if pgid < 0 {
                let err = std::io::Error::last_os_error();
                return Err(format!("getpgid({}) failed: {}", child_pid, err));
            }
            let sid = unsafe { libc::getsid(pid) };
            if sid < 0 {
                let err = std::io::Error::last_os_error();
                return Err(format!("getsid({}) failed: {}", child_pid, err));
            }
            if pgid > 1 && pgid != own_pgid && sid > 1 && sid != own_sid {
                return Ok(Self {
                    pgid: pgid as i32,
                    sid: sid as i32,
                    terminated: false,
                });
            }
            if attempt < 7 {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        Err(format!(
            "child PID {} did not isolate into a separate process group/session (own_pgid={}, own_sid={})",
            child_pid, own_pgid, own_sid
        ))
    }

    pub fn pgid(&self) -> i32 {
        self.pgid
    }

    pub fn sid(&self) -> i32 {
        self.sid
    }

    fn signal_session(&self, sig: libc::c_int) -> bool {
        let own_pgid = unsafe { libc::getpgrp() };
        let self_pid = unsafe { libc::getpid() };
        let pids = enumerate_session_pids(self.sid as libc::pid_t);
        let mut pgids: Vec<libc::pid_t> = Vec::new();
        if self.pgid > 1 && (self.pgid as libc::pid_t) != own_pgid {
            pgids.push(self.pgid as libc::pid_t);
        }
        for &p in &pids {
            let g = unsafe { libc::getpgid(p) };
            if g > 1 && g != own_pgid && !pgids.contains(&g) {
                pgids.push(g);
            }
        }

        let mut any_signaled = false;
        for g in pgids {
            if unsafe { libc::kill(-g, sig) } == 0 {
                any_signaled = true;
            }
        }
        for p in pids {
            if p > 1 && p != self_pid && unsafe { libc::kill(p, sig) } == 0 {
                any_signaled = true;
            }
        }
        any_signaled
    }

    pub fn terminate_all(&mut self) {
        if self.terminated || self.pgid <= 1 || self.sid <= 1 {
            return;
        }
        self.terminated = true;
        let own_pgid = unsafe { libc::getpgrp() };
        let own_sid = unsafe { libc::getsid(0) };
        if (self.pgid as libc::pid_t) == own_pgid || (self.sid as libc::pid_t) == own_sid {
            return;
        }

        // First send SIGTERM across the entire session + all job-control process groups (`CLD-MAC-001`).
        let had_sigterm_target = self.signal_session(libc::SIGTERM);
        if !had_sigterm_target && enumerate_session_pids(self.sid as libc::pid_t).is_empty() {
            return;
        }

        let deadline = std::time::Instant::now() + Duration::from_millis(150);
        while std::time::Instant::now() < deadline {
            let remaining = enumerate_session_pids(self.sid as libc::pid_t);
            let pg_alive = unsafe { libc::kill(-(self.pgid as libc::pid_t), 0) } == 0;
            if remaining.is_empty() && !pg_alive {
                return;
            }
            std::thread::sleep(Duration::from_millis(15));
        }

        // Escalate to SIGKILL across all session members and their process groups, re-scanning once for fast forks.
        self.signal_session(libc::SIGKILL);
        if !enumerate_session_pids(self.sid as libc::pid_t).is_empty() {
            std::thread::sleep(Duration::from_millis(10));
            self.signal_session(libc::SIGKILL);
        }
    }
}

#[cfg(unix)]
impl Drop for PosixProcessGroup {
    fn drop(&mut self) {
        self.terminate_all();
    }
}

struct PaneState {
    pane_id: String,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    child_pid: Option<u32>,
    #[cfg(windows)]
    job: Option<PaneJobObject>,
    #[cfg(unix)]
    pg: Option<PosixProcessGroup>,
    ring: RingStreamBuffer,
    active_controller: Option<String>,
    exited: bool,
}

pub struct PtyHostManager {
    panes: Mutex<HashMap<String, Arc<Mutex<PaneState>>>>,
    default_max_buffer_bytes: usize,
}

impl PtyHostManager {
    pub fn new(default_max_buffer_bytes: usize) -> Self {
        Self {
            panes: Mutex::new(HashMap::new()),
            default_max_buffer_bytes: default_max_buffer_bytes.max(1024),
        }
    }

    pub fn spawn_pane(
        &self,
        program: &str,
        args: &[&str],
        cwd: Option<&std::path::Path>,
        cols: u16,
        rows: u16,
        env_vars: &[(&str, &str)],
        initial_controller: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let pty_system = native_pty_system();
        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let mut cmd = CommandBuilder::new(program);
        for a in args {
            cmd.arg(a);
        }
        if let Some(dir) = cwd {
            cmd.cwd(dir);
        }
        cmd.env("TERM", "xterm-256color");
        for (k, v) in env_vars {
            cmd.env(k, v);
        }

        let mut child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let child_pid = child.process_id();

        // Fail closed on Windows if Job containment cannot be established.
        #[cfg(windows)]
        let job = match child_pid.map(PaneJobObject::create_and_assign) {
            Some(Ok(j)) => Some(j),
            Some(Err(e)) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("job_assign_failed_closed: {}", e).into());
            }
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("job_assign_failed_closed: child_pid missing".into());
            }
        };

        // Fail closed on Unix if isolated process-group tracking cannot be established.
        #[cfg(unix)]
        let pg = match child_pid.map(PosixProcessGroup::from_child_pid) {
            Some(Ok(g)) => Some(g),
            Some(Err(e)) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("pgroup_assign_failed_closed: {}", e).into());
            }
            None => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("pgroup_assign_failed_closed: child_pid missing".into());
            }
        };

        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let pane_id = format!("pane-{}", Uuid::now_v7());

        let state = Arc::new(Mutex::new(PaneState {
            pane_id: pane_id.clone(),
            master: pair.master,
            writer,
            child,
            child_pid,
            #[cfg(windows)]
            job,
            #[cfg(unix)]
            pg,
            ring: RingStreamBuffer::new(self.default_max_buffer_bytes),
            active_controller: Some(initial_controller.to_string()),
            exited: false,
        }));

        self.panes
            .lock()
            .unwrap()
            .insert(pane_id.clone(), state.clone());

        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let mut st = state.lock().unwrap();
                        st.ring.push_bytes(&buf[..n]);
                    }
                    Err(_) => break,
                }
            }
            let mut st = state.lock().unwrap();
            st.exited = true;
        });

        Ok(pane_id)
    }

    fn get_pane(&self, pane_id: &str) -> Result<Arc<Mutex<PaneState>>, String> {
        self.panes
            .lock()
            .unwrap()
            .get(pane_id)
            .cloned()
            .ok_or_else(|| format!("unknown pane_id: {}", pane_id))
    }

    fn refresh_exit_status(st: &mut PaneState) {
        if !st.exited {
            if let Ok(Some(_)) = st.child.try_wait() {
                st.exited = true;
            }
        }
    }

    pub fn pane_pid(&self, pane_id: &str) -> Result<Option<u32>, String> {
        let pane = self.get_pane(pane_id)?;
        let st = pane.lock().unwrap();
        Ok(st.child_pid)
    }

    pub fn write_input(&self, pane_id: &str, client_id: &str, data: &[u8]) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        Self::refresh_exit_status(&mut st);
        if st.exited {
            return Err(format!("pane_exited: pane '{}' is no longer active", pane_id));
        }
        if st.active_controller.as_deref() != Some(client_id) {
            return Err(format!(
                "lease_denied: client '{}' does not hold control lease (holder={:?})",
                client_id, st.active_controller
            ));
        }
        st.writer.write_all(data).map_err(|e| e.to_string())?;
        st.writer.flush().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn acquire_control_lease(&self, pane_id: &str, client_id: &str) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        match &st.active_controller {
            Some(holder) if holder != client_id => Err(format!(
                "lease_conflict: pane '{}' controlled by '{}'",
                pane_id, holder
            )),
            _ => {
                st.active_controller = Some(client_id.to_string());
                Ok(())
            }
        }
    }

    pub fn revoke_control_lease(
        &self,
        pane_id: &str,
        caller_id: &str,
        new_controller: Option<&str>,
    ) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        let authorized = caller_id == "host-admin" || st.active_controller.as_deref() == Some(caller_id);
        if !authorized {
            return Err(format!(
                "lease_revoke_denied: '{}' is neither host-admin nor current controller ({:?})",
                caller_id, st.active_controller
            ));
        }
        st.active_controller = new_controller.map(|s| s.to_string());
        Ok(())
    }

    pub fn resize(&self, pane_id: &str, client_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        Self::refresh_exit_status(&mut st);
        if st.exited {
            return Err(format!("pane_exited: cannot resize exited pane '{}'", pane_id));
        }
        if st.active_controller.as_deref() != Some(client_id) {
            return Err(format!(
                "lease_denied_resize: client '{}' lacks control lease",
                client_id
            ));
        }
        st.master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())
    }

    pub fn snapshot_from_seq(&self, pane_id: &str, after_seq: u64) -> Result<ReattachSnapshot, String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        Self::refresh_exit_status(&mut st);
        Ok(st.ring.snapshot(
            &st.pane_id,
            after_seq,
            st.active_controller.clone(),
            st.exited,
        ))
    }

    pub fn wait_for_output_containing(
        &self,
        pane_id: &str,
        needle: &str,
        timeout: Duration,
    ) -> Result<ReattachSnapshot, String> {
        let start = Instant::now();
        loop {
            let snap = self.snapshot_from_seq(pane_id, 0)?;
            if snap.text_tail.contains(needle) {
                return Ok(snap);
            }
            if snap.exited || start.elapsed() >= timeout {
                return Err(format!(
                    "timeout waiting for '{}' in pane '{}' (exited={}, tail_len={})",
                    needle,
                    pane_id,
                    snap.exited,
                    snap.text_tail.len()
                ));
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    }

    /// Terminates the entire pane process tree. Even if the parent process already exited,
    /// an active Win32 Job Object or POSIX process group terminates any surviving descendants.
    pub fn kill_pane(&self, pane_id: &str) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        Self::refresh_exit_status(&mut st);

        #[cfg(windows)]
        let had_active_containment = st.job.take().is_some(); // Drop closes handle -> terminates all job descendants
        #[cfg(unix)]
        let had_active_containment = if let Some(mut pg) = st.pg.take() {
            pg.terminate_all();
            true
        } else {
            false
        };
        #[cfg(not(any(windows, unix)))]
        let had_active_containment = false;

        if st.exited {
            return if had_active_containment {
                let _ = st.child.wait();
                Ok(())
            } else {
                Err(format!("pane_already_exited: '{}'", pane_id))
            };
        }

        if let Ok(None) = st.child.try_wait() {
            let _ = st.child.kill();
        }
        st.child.wait().map_err(|e| format!("child.wait failed: {}", e))?;
        st.exited = true;
        Ok(())
    }

    pub fn remove_pane(&self, pane_id: &str) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        Self::refresh_exit_status(&mut st);
        if !st.exited {
            return Err(format!("cannot_remove_running_pane: '{}'", pane_id));
        }
        #[cfg(windows)]
        drop(st.job.take());
        #[cfg(unix)]
        drop(st.pg.take());
        drop(st);
        self.panes.lock().unwrap().remove(pane_id);
        Ok(())
    }

    pub fn pane_count(&self) -> usize {
        self.panes.lock().unwrap().len()
    }
}

impl Drop for PtyHostManager {
    fn drop(&mut self) {
        let entries: Vec<(String, Arc<Mutex<PaneState>>)> = {
            let mut map = self.panes.lock().unwrap_or_else(|e| e.into_inner());
            map.drain().collect()
        };
        for (_id, pane) in entries {
            if let Ok(mut st) = pane.lock() {
                #[cfg(windows)]
                drop(st.job.take());
                #[cfg(unix)]
                if let Some(mut pg) = st.pg.take() {
                    pg.terminate_all();
                }
                if !st.exited {
                    if let Ok(None) = st.child.try_wait() {
                        let _ = st.child.kill();
                    }
                    let _ = st.child.wait();
                    st.exited = true;
                }
            }
        }
    }
}
