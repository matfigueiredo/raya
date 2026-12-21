//! Real terminals for Raya: ConPTY on Windows (via `portable-pty`), and WSL by running
//! `wsl.exe` inside that ConPTY.

use anyhow::{anyhow, Context, Result};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::thread;

/// What to run inside a new terminal.
#[derive(Debug, Clone)]
pub struct SpawnSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
}

struct Session {
    master: Box<dyn MasterPty + Send>,
    /// Shared so a write does not hold the map of every terminal while it waits on this one.
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
}

/// Owns every open terminal, keyed by an id chosen by the caller.
#[derive(Default, Clone)]
pub struct PtyManager {
    sessions: Arc<Mutex<HashMap<String, Session>>>,
    /// Ids closed before their terminal existed (the tab was closed while it was still starting).
    cancelled: Arc<Mutex<std::collections::HashSet<String>>>,
}

impl PtyManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts `spec` in a new terminal. `on_data` gets raw output bytes as they arrive;
    /// `on_exit` gets the exit code once the process ends.
    pub fn spawn<D, E>(&self, id: &str, spec: SpawnSpec, on_data: D, on_exit: E) -> Result<()>
    where
        D: Fn(Vec<u8>) + Send + 'static,
        E: FnOnce(Option<u32>) + Send + 'static,
    {
        if self.sessions.lock().unwrap().contains_key(id) {
            return Err(anyhow!("terminal {id} is already open"));
        }
        if self.cancelled.lock().unwrap().remove(id) {
            return Err(anyhow!("terminal {id} was closed before it started"));
        }
        let pair = native_pty_system()
            .openpty(PtySize { rows: spec.rows.max(2), cols: spec.cols.max(2), pixel_width: 0, pixel_height: 0 })
            .context("could not open a pseudo terminal")?;

        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        if let Some(cwd) = &spec.cwd {
            cmd.cwd(cwd);
        }
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .with_context(|| format!("could not start {}", spec.program))?;
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let killer = child.clone_killer();

        {
            let mut map = self.sessions.lock().unwrap();
            map.insert(id.to_string(), Session { master: pair.master, writer: Arc::new(Mutex::new(writer)), killer });
            // Closed while it was starting (the check above came before the kill): it ends now,
            // instead of running with no tab.
            if self.cancelled.lock().unwrap().remove(id) {
                if let Some(s) = map.get_mut(id) {
                    let _ = s.killer.kill();
                }
            }
        }

        thread::Builder::new().name(format!("pty-read-{id}")).spawn(move || {
            let mut buf = vec![0u8; 32 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => on_data(buf[..n].to_vec()),
                }
            }
        })?;

        let sessions = self.sessions.clone();
        let sid = id.to_string();
        thread::Builder::new().name(format!("pty-wait-{id}")).spawn(move || {
            let code = child.wait().ok().map(|s| s.exit_code());
            // Dropping the session closes the master, which also ends the reader thread on
            // Windows. Taken out first: closing a pseudo console can wait for the programs still
            // attached to it, and that must not hold the map every terminal shares.
            let gone = sessions.lock().unwrap().remove(&sid);
            drop(gone);
            on_exit(code);
        })?;
        Ok(())
    }

    pub fn write(&self, id: &str, data: &[u8]) -> Result<()> {
        // A program that is not reading (a big paste into one that ignores stdin) blocks only
        // this terminal's writes, not every terminal.
        let writer = {
            let map = self.sessions.lock().unwrap();
            map.get(id).ok_or_else(|| anyhow!("terminal {id} is not open"))?.writer.clone()
        };
        let mut w = writer.lock().unwrap();
        w.write_all(data)?;
        w.flush()?;
        Ok(())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<()> {
        let map = self.sessions.lock().unwrap();
        let s = map.get(id).ok_or_else(|| anyhow!("terminal {id} is not open"))?;
        s.master.resize(PtySize { rows: rows.max(2), cols: cols.max(2), pixel_width: 0, pixel_height: 0 })?;
        Ok(())
    }

    pub fn kill(&self, id: &str) -> Result<()> {
        let mut map = self.sessions.lock().unwrap();
        if let Some(s) = map.get_mut(id) {
            let _ = s.killer.kill();
        } else {
            // Not started yet (or already gone): remember it, so a spawn still on its way is refused.
            let mut cancelled = self.cancelled.lock().unwrap();
            if cancelled.len() > 512 {
                cancelled.clear();
            }
            cancelled.insert(id.to_string());
        }
        Ok(())
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.sessions.lock().unwrap().contains_key(id)
    }

    pub fn kill_all(&self) {
        let mut map = self.sessions.lock().unwrap();
        for s in map.values_mut() {
            let _ = s.killer.kill();
        }
    }
}
