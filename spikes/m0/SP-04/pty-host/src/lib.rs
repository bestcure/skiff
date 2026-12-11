use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrollbackChunk {
    pub seq: u64,
    pub bytes_len: usize,
    pub text_lossy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReattachSnapshot {
    pub pane_id: String,
    pub total_bytes_emitted: u64,
    pub dropped_bytes: u64,
    pub buffered_bytes: usize,
    pub earliest_seq: u64,
    pub latest_seq: u64,
    pub active_controller: Option<String>,
    pub exited: bool,
    pub text_tail: String,
}

struct PaneState {
    pane_id: String,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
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

        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let pane_id = format!("pane-{}", Uuid::now_v7());

        let state = Arc::new(Mutex::new(PaneState {
            pane_id: pane_id.clone(),
            master: pair.master,
            writer,
            child,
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

    pub fn write_input(&self, pane_id: &str, client_id: &str, data: &[u8]) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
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

    pub fn revoke_control_lease(&self, pane_id: &str, new_controller: Option<&str>) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        st.active_controller = new_controller.map(|s| s.to_string());
        Ok(())
    }

    pub fn resize(&self, pane_id: &str, client_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let st = pane.lock().unwrap();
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
        let st = pane.lock().unwrap();
        let mut collected = Vec::new();
        for (seq, bytes) in &st.chunks {
            if *seq > after_seq {
                collected.extend_from_slice(bytes);
            }
        }
        let earliest_seq = st.chunks.front().map(|(s, _)| *s).unwrap_or(0);
        let latest_seq = st.chunks.back().map(|(s, _)| *s).unwrap_or(0);
        Ok(ReattachSnapshot {
            pane_id: st.pane_id.clone(),
            total_bytes_emitted: st.total_bytes_emitted,
            dropped_bytes: st.dropped_bytes,
            buffered_bytes: st.current_buffer_bytes,
            earliest_seq,
            latest_seq,
            active_controller: st.active_controller.clone(),
            exited: st.exited,
            text_tail: String::from_utf8_lossy(&collected).into_owned(),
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

    pub fn kill_pane(&self, pane_id: &str) -> Result<(), String> {
        let pane = self.get_pane(pane_id)?;
        let mut st = pane.lock().unwrap();
        let _ = st.child.kill();
        let _ = st.child.wait();
        st.exited = true;
        Ok(())
    }

    pub fn pane_count(&self) -> usize {
        self.panes.lock().unwrap().len()
    }
}
