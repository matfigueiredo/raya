//! Real terminals for Raya: ConPTY on Windows (via `portable-pty`), and WSL by running
//! `wsl.exe` inside that ConPTY.

use anyhow::{anyhow, Context, Result};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Condvar, Mutex};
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

/// Output handed over and not shown yet: past this, the terminal is not read until the window
/// catches up. The program then waits, as in any terminal, instead of its output piling up.
const MAX_UNSHOWN: usize = 1024 * 1024;

/// How far the window is behind a terminal's output.
#[derive(Default)]
struct Flow {
    state: Mutex<FlowState>,
    moved: Condvar,
}

#[derive(Default)]
struct FlowState {
    unshown: usize,
    /// The terminal is closing: nobody will show the rest, and its program must be able to end.
    released: bool,
}

impl Flow {
    /// Counts output handed over, and waits while the window is too far behind.
    fn sent(&self, bytes: usize) {
        let mut s = self.state.lock().unwrap();
        s.unshown += bytes;
        while s.unshown > MAX_UNSHOWN && !s.released {
            s = self.moved.wait(s).unwrap();
        }
    }

    fn shown(&self, bytes: usize) {
        let mut s = self.state.lock().unwrap();
        s.unshown = s.unshown.saturating_sub(bytes);
        self.moved.notify_all();
    }

    fn release(&self) {
        self.state.lock().unwrap().released = true;
        self.moved.notify_all();
    }
}

struct Session {
    master: Box<dyn MasterPty + Send>,
    /// Shared so a write does not hold the map of every terminal while it waits on this one.
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    pid: Option<u32>,
    flow: Arc<Flow>,
}

impl Session {
    fn kill(&mut self) {
        self.flow.release();
        let _ = self.killer.kill();
    }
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

    /// Starts `spec` in a new terminal. `on_data` gets raw output bytes as they arrive, and
    /// whoever shows them says so with `shown`, or reading stops at `MAX_UNSHOWN`;
    /// `on_exit` gets the exit code once the process ends. Returns the process id.
    pub fn spawn<D, E>(&self, id: &str, spec: SpawnSpec, on_data: D, on_exit: E) -> Result<Option<u32>>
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

        #[cfg(unix)]
        let (mut reader, ended) = unix::PtyReader::new(&*pair.master)?;
        #[cfg(not(unix))]
        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let pid = child.process_id();
        let killer = child.clone_killer();
        let flow = Arc::new(Flow::default());

        {
            let mut map = self.sessions.lock().unwrap();
            map.insert(id.to_string(), Session { master: pair.master, writer: Arc::new(Mutex::new(writer)), killer, pid, flow: flow.clone() });
            // Closed while it was starting (the check above came before the kill): it ends now,
            // instead of running with no tab.
            if self.cancelled.lock().unwrap().remove(id) {
                if let Some(s) = map.get_mut(id) {
                    s.kill();
                }
            }
        }

        let pace = flow.clone();
        thread::Builder::new().name(format!("pty-read-{id}")).spawn(move || {
            let mut buf = vec![0u8; 32 * 1024];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        on_data(buf[..n].to_vec());
                        pace.sent(n);
                    }
                }
            }
        })?;

        let sessions = self.sessions.clone();
        let sid = id.to_string();
        thread::Builder::new().name(format!("pty-wait-{id}")).spawn(move || {
            let code = child.wait().ok().map(|s| s.exit_code());
            #[cfg(unix)]
            drop(ended);
            // What is left is little, and closing a pseudo console on Windows can wait for it to
            // be read: the reader no longer waits for the window.
            flow.release();
            // Dropping the session closes the master, which also ends the reader thread on
            // Windows. Taken out first: closing a pseudo console can wait for the programs still
            // attached to it, and that must not hold the map every terminal shares.
            let gone = sessions.lock().unwrap().remove(&sid);
            drop(gone);
            on_exit(code);
        })?;
        Ok(pid)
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

    /// The window has shown `bytes` more of this terminal's output.
    pub fn shown(&self, id: &str, bytes: usize) {
        if let Some(s) = self.sessions.lock().unwrap().get(id) {
            s.flow.shown(bytes);
        }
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
            s.kill();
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

    /// The process id of an open terminal's program.
    pub fn pid(&self, id: &str) -> Option<u32> {
        self.sessions.lock().unwrap().get(id)?.pid
    }

    /// The process ids of every open terminal's program.
    pub fn pids(&self) -> Vec<u32> {
        self.sessions.lock().unwrap().values().filter_map(|s| s.pid).collect()
    }

    pub fn kill_all(&self) {
        let mut map = self.sessions.lock().unwrap();
        for s in map.values_mut() {
            s.kill();
        }
    }
}

#[cfg(unix)]
mod unix {
    use anyhow::{anyhow, Result};
    use portable_pty::MasterPty;
    use std::fs::File;
    use std::io::Read;
    use std::os::fd::{AsRawFd, BorrowedFd};
    use std::os::unix::net::UnixStream;

    /// Most that is still read once the terminal's program has ended: more than a terminal
    /// holds, and an end for a program left behind that never stops printing.
    const LAST_OUTPUT: usize = 256 * 1024;

    /// Reads a terminal's output until its program ends. Reading alone would go on for as long
    /// as any process keeps the terminal open: a server left in the background would hold this
    /// thread, and the closed terminal in the window, until it ended too.
    pub struct PtyReader {
        master: File,
        ended: UnixStream,
        left: Option<usize>,
    }

    impl PtyReader {
        /// The second value is dropped when the terminal's program ends.
        pub fn new(master: &dyn MasterPty) -> Result<(Self, UnixStream)> {
            let fd = master.as_raw_fd().ok_or_else(|| anyhow!("the terminal has no file descriptor"))?;
            // SAFETY: `master` is borrowed for this whole call, so its descriptor stays open.
            let master = File::from(unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned()?);
            let (ended, alive) = UnixStream::pair()?;
            Ok((Self { master, ended, left: None }, alive))
        }
    }

    impl Read for PtyReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            loop {
                let entry = |fd: i32| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
                let mut fds = [entry(self.master.as_raw_fd()), entry(self.ended.as_raw_fd())];
                // After the end only what is on its way is read (the kernel hands it over a moment
                // later). With nobody left on the terminal this does not wait: it is hung up.
                let wait = if self.left.is_some() { 50 } else { -1 };
                // SAFETY: `fds` is a valid array of two entries for the length given.
                if unsafe { libc::poll(fds.as_mut_ptr(), 2, wait) } < 0 {
                    let e = std::io::Error::last_os_error();
                    if e.kind() == std::io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(e);
                }
                if self.left.is_none() && fds[1].revents != 0 {
                    self.left = Some(LAST_OUTPUT);
                }
                if fds[0].revents != 0 {
                    let max = self.left.unwrap_or(buf.len()).min(buf.len());
                    let n = self.master.read(&mut buf[..max])?;
                    if let Some(left) = &mut self.left {
                        *left -= n;
                    }
                    return Ok(n);
                }
                if self.left.is_some() {
                    return Ok(0);
                }
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::Duration;

    /// Output, which ends when the reader lets go of its callback, and the exit code.
    fn open(ptys: &PtyManager, id: &str, script: &str) -> (Receiver<Vec<u8>>, Receiver<Option<u32>>) {
        let (out, output) = channel();
        let (done, exit) = channel();
        let spec = SpawnSpec { program: "sh".into(), args: vec!["-c".into(), script.into()], cwd: None, env: vec![], cols: 80, rows: 24 };
        ptys.spawn(id, spec, move |b| _ = out.send(b), move |c| _ = done.send(c)).unwrap();
        (output, exit)
    }

    /// Everything printed; fails if the reader is still there after a while.
    fn all(output: &Receiver<Vec<u8>>) -> Vec<u8> {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        let mut text = Vec::new();
        loop {
            match output.recv_timeout(end.saturating_duration_since(std::time::Instant::now())) {
                Ok(b) => text.extend(b),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return text,
                Err(_) => panic!("the terminal is still being read"),
            }
        }
    }

    #[test]
    fn the_last_output_is_not_lost() {
        let ptys = PtyManager::new();
        for i in 0..30 {
            let (output, exit) = open(&ptys, &format!("t{i}"), "seq 1 3000; printf END; exit 3");
            let text = String::from_utf8(all(&output)).unwrap();
            // Closing the terminal's input may echo one more line break.
            assert!(text.trim_end().ends_with("2999\r\n3000\r\nEND"), "{} bytes, ending in {:?}", text.len(), &text[text.len().saturating_sub(20)..]);
            assert_eq!(exit.recv_timeout(Duration::from_secs(5)).unwrap(), Some(3));
        }
    }

    /// What arrives until nothing has for a moment.
    fn burst(output: &Receiver<Vec<u8>>) -> usize {
        let mut n = 0;
        while let Ok(b) = output.recv_timeout(Duration::from_millis(500)) {
            n += b.len();
        }
        n
    }

    #[test]
    fn output_waits_for_the_window() {
        let ptys = PtyManager::new();
        let (output, exit) = open(&ptys, "big", "yes 0123456789 | head -c 3000000; printf END");
        // The window shows nothing: the program is held back.
        let first = burst(&output);
        assert!((MAX_UNSHOWN..MAX_UNSHOWN + 64 * 1024).contains(&first), "{first} bytes");
        assert!(exit.try_recv().is_err());
        // It catches up: the rest comes, and nothing is lost.
        ptys.shown("big", first);
        let mut total = first;
        let mut text = Vec::new();
        while let Ok(b) = output.recv_timeout(Duration::from_secs(5)) {
            ptys.shown("big", b.len());
            total += b.len();
            text = b;
        }
        assert!(String::from_utf8_lossy(&text).trim_end().ends_with("END"));
        assert!(total >= 3_000_000, "{total} bytes");
    }

    #[test]
    fn a_held_back_terminal_can_be_closed() {
        let ptys = PtyManager::new();
        let (output, exit) = open(&ptys, "endless", "yes");
        burst(&output);
        ptys.kill("endless").unwrap();
        assert!(exit.recv_timeout(Duration::from_secs(5)).is_ok());
        all(&output);
    }

    #[test]
    fn a_process_left_behind_does_not_hold_the_terminal() {
        let ptys = PtyManager::new();
        // Quiet, and one that never stops printing.
        for (id, left) in [("quiet", "sleep 20"), ("noisy", "timeout 20 yes")] {
            let (output, _exit) = open(&ptys, id, &format!("trap '' HUP; {left} & echo ready; sleep 0.2"));
            let text = all(&output);
            assert!(text.windows(5).any(|w| w == b"ready"));
        }
    }
}
