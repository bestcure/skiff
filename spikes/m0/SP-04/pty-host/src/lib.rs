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
    fn create_and_assign(pid: u32) -> Result<Self, String> {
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
                    None => {
                        // Incomplete multi-byte UTF-8 sequence at end of chunk: retain in `pending`.
                        break;
                    }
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

struct PaneState {
    pane_id: String,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    child_pid: Option<u32>,
    #[cfg(windows)]
    job: Option<PaneJobObject>,
    chunks: VecDeque<(u64, Vec<u8>)>,
    max_buffer_bytes: usize,
    current_buffer_bytes: usize,
    next_seq: u64,
    total_bytes_emitted: u64,
    dropped_bytes: u64,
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

        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let child_pid = child.process_id();
        #[cfg(windows)]
        let job = child_pid.and_then(|pid| PaneJobObject::create_and_assign(pid).ok());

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
            chunks: VecDeque::new(),
            max_buffer_bytes: self.default_max_buffer_bytes,
            current_buffer_bytes: 0,
            next_seq: 1,
            total_bytes_emitted: 0,
            dropped_bytes: 0,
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
                        let slice = buf[..n].to_vec();
                        let mut st = state.lock().unwrap();
                        let seq = st.next_seq;
                        st.next_seq += 1;
                        st.total_bytes_emitted += n as u64;
                        st.current_buffer_bytes += n;
                        st.chunks.push_back((seq, slice));
                        while st.current_buffer_bytes > st.max_buffer_bytes {
                            if let Some((_, old)) = st.chunks.pop_front() {
                                st.current_buffer_bytes -= old.len();
                                st.dropped_bytes += old.len() as u64;
                            } else {
                                break;
                            }
                        }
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
        let mut collected = Vec::new();
        let mut pending_utf8 = Vec::new();
        let mut decoded = String::new();
        for (seq, bytes) in &st.chunks {
            if *seq > after_seq {
                collected.extend_from_slice(bytes);
                decoded.push_str(&decode_utf8_stream_incremental(bytes, &mut pending_utf8));
            }
        }
        if !pending_utf8.is_empty() {
            decoded.push('\u{FFFD}');
        }
        let earliest_seq = st.chunks.front().map(|(s, _)| *s).unwrap_or(0);
        let latest_seq = st.chunks.back().map(|(s, _)| *s).unwrap_or(0);
        let truncated = st.dropped_bytes > 0 && earliest_seq > 0 && after_seq < earliest_seq - 1;
        Ok(ReattachSnapshot {
            pane_id: st.pane_id.clone(),
            total_bytes_emitted: st.total_bytes_emitted,
            dropped_bytes: st.dropped_bytes,
            truncated,
            buffered_bytes: st.current_buffer_bytes,
            earliest_seq,
            latest_seq,
            active_controller: st.active_controller.clone(),
            exited: st.exited,
            raw_bytes: collected,
            text_tail: decoded,
        })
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

    /// Terminates the entire pane process tree (propagating errors and dropping the Win32 Job Object).
    pub fn kill_pane(&self, pane_id: &str) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        Self::refresh_exit_status(&mut st);
        if st.exited {
            return Err(format!("pane_already_exited: '{}'", pane_id));
        }
        #[cfg(windows)]
        {
            // Dropping the KILL_ON_JOB_CLOSE Job terminates parent + all descendants.
            drop(st.job.take());
        }
        if let Ok(None) = st.child.try_wait() {
            st.child.kill().map_err(|e| format!("child.kill failed: {}", e))?;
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
        drop(st);
        self.panes.lock().unwrap().remove(pane_id);
        Ok(())
    }

    pub fn pane_count(&self) -> usize {
        self.panes.lock().unwrap().len()
    }
}
