//! Raya's side of the git helper inside WSL (`raya-git-helper`): one process per distro,
//! started when first needed and kept open, instead of a `wsl.exe` for every look at a
//! repository. What the two say to each other is in the `raya-git-helper` crate.
//!
//! - Requests run side by side (the helper runs up to four at once), each with a time limit.
//! - Equal requests on their way share one answer; one nobody waits for anymore is cancelled.
//! - A helper that ends is started again when next needed, waiting longer each time, and after
//!   `RESTARTS` tries it stays off until Raya is opened again: every look then says so.
//! - It ends with Raya, however Raya ends: its stdin closes.

use crate::exec::{decode_wsl_text, hidden, host_path, wsl_sh};
use crate::journal;
use crate::model::Location;
use anyhow::{anyhow, Result};
use raya_git_helper::{Answer, Ask, Fail, Reply, Request, NAME, PROTOCOL};
use std::collections::HashMap;
use std::io::{BufReader, Read};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

/// How many times a helper that ended is started again.
const RESTARTS: usize = 3;

/// The times a helper goes by.
#[derive(Clone)]
pub struct Pace {
    /// How long one request may run inside the distro.
    pub limit: Duration,
    /// No answer at all in this time (its turn included): the helper is stuck, and is ended.
    pub stuck: Duration,
    /// How long the first message may take (WSL itself may be starting).
    pub hello: Duration,
    /// The wait before each new start.
    pub waits: [Duration; RESTARTS],
    /// After running this long, a helper that ends counts as the first one again.
    pub healthy: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        let s = Duration::from_secs;
        Pace { limit: s(30), stuck: s(180), hello: s(60), waits: [s(1), s(4), s(15)], healthy: s(600) }
    }
}

/// Tells requests that nobody waits for them anymore.
#[derive(Clone, Default)]
pub struct Cancel(Arc<CancelState>);

#[derive(Default)]
struct CancelState {
    on: AtomicBool,
    waiting: Mutex<Vec<Weak<Flight>>>,
}

impl Cancel {
    pub fn cancel(&self) {
        self.0.on.store(true, Ordering::SeqCst);
        let waiting = std::mem::take(&mut *lock(&self.0.waiting));
        for flight in waiting.iter().filter_map(Weak::upgrade) {
            // Under its lock: whoever is about to wait has not looked at `on` yet, or is waiting.
            let _answer = lock(&flight.answer);
            flight.arrived.notify_all();
        }
    }

    fn is_on(&self) -> bool {
        self.0.on.load(Ordering::SeqCst)
    }
}

/// One place on screen that shows one thing at a time (the changes panel): when it turns to
/// another, what it was still waiting for is cancelled.
#[derive(Default)]
pub struct Turn(Mutex<Option<(String, Cancel)>>);

impl Turn {
    pub fn to(&self, what: &str) -> Cancel {
        let mut now = lock(&self.0);
        if let Some((current, cancel)) = now.as_ref() {
            if current == what {
                return cancel.clone();
            }
            cancel.cancel();
        }
        let cancel = Cancel::default();
        *now = Some((what.to_string(), cancel.clone()));
        cancel
    }
}

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// The helper looked, and this is what it found.
    Failed(Fail, String),
    /// There is no helper to ask; what to tell the user.
    Off(String),
}

type Starter = dyn Fn() -> Result<Command> + Send + Sync;

/// The helper of one distro.
pub struct Helper {
    start: Box<Starter>,
    pace: Pace,
    slot: Mutex<Slot>,
}

#[derive(Default)]
struct Slot {
    line: Option<Arc<Line>>,
    /// Times it ended or did not start, one after another.
    fails: usize,
    why: String,
    off: bool,
}

/// A running helper.
struct Line {
    child: Mutex<Child>,
    to: Mutex<Option<ChildStdin>>,
    table: Mutex<Table>,
    next: AtomicU64,
    born: Instant,
}

#[derive(Default)]
struct Table {
    /// It ended, and why.
    ended: Option<String>,
    flights: HashMap<u64, Waiting>,
    by_ask: HashMap<Ask, u64>,
}

struct Waiting {
    ask: Ask,
    flight: Arc<Flight>,
    waiters: usize,
}

/// A request on its way.
#[derive(Default)]
struct Flight {
    answer: Mutex<Option<Arrival>>,
    arrived: Condvar,
}

#[derive(Clone)]
enum Arrival {
    Answer(Arc<Answer>),
    /// The helper ended first.
    Lost,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Helper {
    pub fn new(pace: Pace, start: impl Fn() -> Result<Command> + Send + Sync + 'static) -> Self {
        Helper { start: Box::new(start), pace, slot: Mutex::default() }
    }

    /// Asks several things at once. The answers come in the order of the questions.
    pub fn ask_all(&self, asks: Vec<Ask>, cancel: &Cancel) -> Vec<Result<Vec<Vec<u8>>, Trouble>> {
        // All sent before the first is waited for.
        let sent: Vec<_> = asks.iter().map(|a| self.send(a, cancel)).collect();
        asks.iter().zip(sent).map(|(ask, ticket)| self.wait(ask, ticket, cancel)).collect()
    }

    pub fn ask(&self, ask: Ask) -> Result<Vec<Vec<u8>>, Trouble> {
        let cancel = Cancel::default();
        let ticket = self.send(&ask, &cancel);
        self.wait(&ask, ticket, &cancel)
    }

    fn wait(&self, ask: &Ask, mut ticket: Result<Ticket, Trouble>, cancel: &Cancel) -> Result<Vec<Vec<u8>>, Trouble> {
        loop {
            match ticket?.wait(cancel, self.pace.stuck) {
                Some(Arrival::Answer(answer)) => return (*answer).clone().map_err(|(fail, said)| Trouble::Failed(fail, said)),
                // Everything it does only reads, so it can be asked again. `send` counts the starts.
                Some(Arrival::Lost) => ticket = self.send(ask, cancel),
                None => return Err(Trouble::Failed(Fail::Cancelled, String::new())),
            }
        }
    }

    fn send(&self, ask: &Ask, cancel: &Cancel) -> Result<Ticket, Trouble> {
        loop {
            let line = self.line()?;
            if cancel.is_on() {
                return Err(Trouble::Failed(Fail::Cancelled, String::new()));
            }
            // It may have ended in between.
            if let Some(ticket) = line.send(ask, cancel, self.pace.limit) {
                return Ok(ticket);
            }
        }
    }

    /// The running helper, started when there is none. Whoever comes while one is starting waits.
    fn line(&self) -> Result<Arc<Line>, Trouble> {
        let mut slot = lock(&self.slot);
        if let Some(line) = &slot.line {
            let Some(why) = lock(&line.table).ended.clone() else { return Ok(line.clone()) };
            if line.born.elapsed() >= self.pace.healthy {
                slot.fails = 0;
            }
            slot.line = None;
            slot.fails += 1;
            slot.why = why;
        }
        loop {
            if slot.fails > RESTARTS {
                slot.off = true;
            }
            if slot.off {
                return Err(Trouble::Off(format!(
                    "a leitura do git no WSL parou depois de {} tentativas. Feche e abra a Raya para tentar de novo. ({})",
                    RESTARTS + 1,
                    slot.why
                )));
            }
            if slot.fails > 0 {
                std::thread::sleep(self.pace.waits[slot.fails - 1]);
            }
            match (self.start)().and_then(|cmd| Line::open(cmd, self.pace.hello)) {
                Ok(line) => {
                    slot.line = Some(line.clone());
                    return Ok(line);
                }
                Err(e) => {
                    slot.fails += 1;
                    slot.why = e.to_string();
                }
            }
        }
    }

    /// Its process id, while it runs.
    pub fn pid(&self) -> Option<u32> {
        let slot = lock(&self.slot);
        let line = slot.line.as_ref()?;
        let running = lock(&line.table).ended.is_none();
        running.then(|| lock(&line.child).id())
    }

    /// Lets it go: its stdin closes, and it leaves.
    fn close(&self) {
        // Not waiting for one that is starting: it ends with Raya's process anyway.
        if let Some(line) = self.slot.try_lock().ok().and_then(|mut s| s.line.take()) {
            lock(&line.to).take();
        }
    }
}

impl Line {
    fn open(mut cmd: Command, hello: Duration) -> Result<Arc<Line>> {
        let (mut child, entry) = journal::spawn("git helper", cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
        let (to, mut from, mut errors) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()), child.stderr.take().unwrap());
        let line = Arc::new(Line { child: Mutex::new(child), to: Mutex::new(to), table: Mutex::default(), next: AtomicU64::new(1), born: Instant::now() });
        // The last thing it (or wsl.exe) complained about.
        let said = Arc::new(Mutex::new(Vec::new()));
        let keep = said.clone();
        std::thread::spawn(move || {
            let mut some = [0u8; 1024];
            while let Ok(n @ 1..) = errors.read(&mut some) {
                let mut kept = lock(&keep);
                kept.extend_from_slice(&some[..n]);
                let extra = kept.len().saturating_sub(2048);
                kept.drain(..extra);
            }
        });
        let (ready, first) = mpsc::channel();
        let me = line.clone();
        std::thread::Builder::new().name("git-helper".into()).spawn(move || {
            // The first message is short. Anything else in its place is wsl.exe explaining an
            // error, whose first letters would read as the length of a long message.
            let mut start = Vec::new();
            let _ = from.by_ref().take(4).read_to_end(&mut start);
            let short = <[u8; 4]>::try_from(start.as_slice()).is_ok_and(|n| u32::from_le_bytes(n) < 1024);
            let first = if short { Reply::read(&mut start.as_slice().chain(&mut from)) } else { Ok(None) };
            let mut why = match first {
                Ok(Some(Reply::Hello { protocol: PROTOCOL, .. })) => {
                    let _ = ready.send(());
                    me.listen(&mut from)
                }
                Ok(Some(Reply::Hello { .. })) => "outra versão do ajudante respondeu".to_string(),
                _ => {
                    let mut rest = start;
                    let _ = from.take(2048).read_to_end(&mut rest);
                    decode_wsl_text(&rest).trim().to_string()
                }
            };
            lock(&me.to).take();
            let code = me.collect();
            entry.ended(code);
            let complaint = decode_wsl_text(&lock(&said)).trim().to_string();
            if !complaint.is_empty() {
                why = complaint;
            } else if why.is_empty() {
                why = format!("{NAME} terminou com código {}", code.map_or("?".into(), |c| c.to_string()));
            }
            let flights = {
                let mut table = lock(&me.table);
                table.ended = Some(why);
                table.by_ask.clear();
                std::mem::take(&mut table.flights)
            };
            flights.into_values().for_each(|w| w.flight.arrive(Arrival::Lost));
        })?;
        match first.recv_timeout(hello) {
            Ok(()) => Ok(line),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                line.kill("no answer in time");
                Err(anyhow!("o WSL não respondeu a tempo"))
            }
            // Ended without a word: the reason comes a moment later.
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                for _ in 0..300 {
                    if let Some(why) = lock(&line.table).ended.clone() {
                        return Err(anyhow!(why));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(anyhow!("o ajudante não iniciou"))
            }
        }
    }

    /// Hands out the answers as they come, until there are no more.
    fn listen(&self, from: &mut impl Read) -> String {
        loop {
            match Reply::read(from) {
                Ok(Some(Reply::Done { id, answer })) => {
                    let mut table = lock(&self.table);
                    // Not there: cancelled, and answered anyway.
                    let Some(waiting) = table.flights.remove(&id) else { continue };
                    table.by_ask.remove(&waiting.ask);
                    drop(table);
                    waiting.flight.arrive(Arrival::Answer(Arc::new(answer)));
                }
                Ok(Some(Reply::Hello { .. })) => {}
                Ok(None) => return String::new(),
                Err(e) => return e.to_string(),
            }
        }
    }

    /// Waits for the process to end, which it does once its pipes are closed.
    fn collect(&self) -> Option<i32> {
        let since = Instant::now();
        let mut killed = false;
        loop {
            match lock(&self.child).try_wait() {
                Ok(Some(status)) => return status.code(),
                Err(_) => return None,
                Ok(None) => {}
            }
            if !killed && since.elapsed() > Duration::from_secs(2) {
                self.kill("git helper did not leave");
                killed = true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn kill(&self, why: &'static str) {
        let mut child = lock(&self.child);
        if let Ok(None) = child.try_wait() {
            journal::killing(why, Some(child.id()));
            let _ = child.kill();
        }
    }

    /// Sends a request, or joins an equal one on its way. None: the helper has ended.
    fn send(self: &Arc<Self>, ask: &Ask, cancel: &Cancel, limit: Duration) -> Option<Ticket> {
        let mut table = lock(&self.table);
        if table.ended.is_some() {
            return None;
        }
        let ticket = |id: u64, flight: Arc<Flight>| {
            lock(&cancel.0.waiting).retain(|w| w.strong_count() > 0);
            lock(&cancel.0.waiting).push(Arc::downgrade(&flight));
            Ticket { line: self.clone(), id, flight }
        };
        if let Some(id) = table.by_ask.get(ask).copied() {
            if let Some(waiting) = table.flights.get_mut(&id) {
                waiting.waiters += 1;
                return Some(ticket(id, waiting.flight.clone()));
            }
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let flight = Arc::new(Flight::default());
        table.flights.insert(id, Waiting { ask: ask.clone(), flight: flight.clone(), waiters: 1 });
        table.by_ask.insert(ask.clone(), id);
        drop(table);
        journal::asking(ask.name());
        // A write that fails is the helper ending: the listener tells everyone who waits.
        self.write(&Request::Do { id, limit_ms: limit.as_millis() as u64, ask: ask.clone() });
        Some(ticket(id, flight))
    }

    fn write(&self, request: &Request) {
        if let Some(to) = lock(&self.to).as_mut() {
            let _ = request.write(to);
        }
    }
}

impl Flight {
    fn arrive(&self, what: Arrival) {
        *lock(&self.answer) = Some(what);
        self.arrived.notify_all();
    }
}

/// One waiter's place in a request.
struct Ticket {
    line: Arc<Line>,
    id: u64,
    flight: Arc<Flight>,
}

impl Ticket {
    /// None: cancelled.
    fn wait(self, cancel: &Cancel, stuck: Duration) -> Option<Arrival> {
        let until = Instant::now() + stuck;
        let mut killed = false;
        let mut answer = lock(&self.flight.answer);
        loop {
            if let Some(a) = answer.as_ref() {
                return Some(a.clone());
            }
            if cancel.is_on() {
                return None;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() && !killed {
                killed = true;
                drop(answer);
                self.line.kill("no answer in time");
                answer = lock(&self.flight.answer);
                continue;
            }
            // Once it was ended, the listener is about to say so.
            let left = if killed { Duration::from_secs(5) } else { left };
            answer = self.flight.arrived.wait_timeout(answer, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

impl Drop for Ticket {
    /// The last one to leave a request without its answer cancels it.
    fn drop(&mut self) {
        let mut table = lock(&self.line.table);
        let Some(waiting) = table.flights.get_mut(&self.id) else { return };
        waiting.waiters -= 1;
        if waiting.waiters > 0 {
            return;
        }
        if let Some(gone) = table.flights.remove(&self.id) {
            table.by_ask.remove(&gone.ask);
        }
        drop(table);
        self.line.write(&Request::Cancel { id: self.id });
    }
}

// ---------- The helpers of this Raya ----------

fn helpers() -> &'static Mutex<HashMap<String, Arc<Helper>>> {
    static ALL: OnceLock<Mutex<HashMap<String, Arc<Helper>>>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}

/// The helper of a distro.
pub fn of(distro: &str) -> Arc<Helper> {
    let name = distro.to_string();
    lock(helpers())
        .entry(name.clone())
        .or_insert_with(|| {
            Arc::new(Helper::new(Pace::default(), move || {
                let program = install(&name)?;
                let mut cmd = hidden(Command::new("wsl.exe"));
                cmd.args(["-d", &name, "--exec", &program, "--serve"]);
                Ok(cmd)
            }))
        })
        .clone()
}

/// Another helper for a distro (tests).
#[doc(hidden)]
pub fn replace(distro: &str, helper: Helper) -> Arc<Helper> {
    let helper = Arc::new(helper);
    lock(helpers()).insert(distro.to_string(), helper.clone());
    helper
}

/// Raya is closing.
pub fn close_all() {
    lock(helpers()).values().for_each(|h| h.close());
}

/// The helper's program for each processor WSL runs on, as `uname -m` names them.
pub struct Programs {
    pub x86_64: &'static [u8],
    pub aarch64: &'static [u8],
}

static PROGRAMS: OnceLock<Programs> = OnceLock::new();

/// Called once, when the app opens: the app carries the programs.
pub fn set_programs(programs: Programs) {
    let _ = PROGRAMS.set(programs);
}

/// Puts the helper in `~/.raya/bin` of a distro, when it is not there or is another version's.
/// Returns its path in the distro.
fn install(distro: &str) -> Result<String> {
    let programs = PROGRAMS.get().filter(|p| !p.x86_64.is_empty()).ok_or_else(|| anyhow!("esta cópia da Raya foi compilada sem o {NAME}"))?;
    let (inside, host) = crate::tasks::raya_dir(&Location::Wsl { distro: distro.into(), path: String::new() })?;
    let (path, file) = (format!("{inside}/bin/{NAME}"), host_path(&host, &format!("bin/{NAME}")));
    if std::fs::read(&file).is_ok_and(|now| now == programs.x86_64 || now == programs.aarch64) {
        return Ok(path);
    }
    let machine = wsl_sh("processor type", distro, "uname -m", &[])?;
    let program = match machine.trim() {
        "x86_64" => programs.x86_64,
        "aarch64" => programs.aarch64,
        other => return Err(anyhow!("o {NAME} não existe para este processador ({other})")),
    };
    std::fs::create_dir_all(host_path(&host, "bin"))?;
    // Beside it, then in its place in one step: another Raya's may be running from there.
    let new = format!("{NAME}.new-{}", std::process::id());
    std::fs::write(host_path(&host, &format!("bin/{new}")), program)?;
    wsl_sh("install git helper", distro, r#"chmod 755 "$1" && mv -f "$1" "$2""#, &[&format!("{inside}/bin/{new}"), &path])?;
    Ok(path)
}
