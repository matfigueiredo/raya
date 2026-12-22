//! What Raya and its git helper say to each other.
//!
//! Raya starts one helper (`~/.raya/bin/raya-git-helper --serve`) per WSL distro and writes
//! requests to its stdin; answers come from its stdout, in any order, each with the id of its
//! request. There is no port and no shell: a request is one of the operations in [`Ask`], with
//! its arguments apart, and the helper runs nothing but `git`, with arguments it builds itself.
//!
//! A message is its length (4 bytes, little endian) and then its fields, each with its own
//! length in front. The first field says what the message is.

use std::io::{self, Read, Write};

/// Changes whenever the messages do. The two sides must have the same one.
pub const PROTOCOL: u64 = 1;
/// The program's name, in the distro and in the first message.
pub const NAME: &str = "raya-git-helper";
/// No message is larger.
pub const MAX_MESSAGE: usize = 40 << 20;
/// How many requests the helper works on at the same time.
pub const PARALLEL: usize = 4;

/// Everything the helper can be asked. All of it only reads.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ask {
    /// What a checkout has beyond `base`: `git diff --numstat` and `git status`, one field each.
    Changes { path: String, base: String },
    /// The diff against `base`, with `prefix` in front of every path.
    Diff { path: String, base: String, prefix: String },
    /// Local branches, most recently used first, one per line.
    Branches { path: String },
    /// "ahead<tab>behind<tab>branch" for each branch that can be read.
    Behind { path: String, base: String, branches: Vec<String> },
    /// Whether commit `a` is contained in `b`: "y" or "n".
    IsAncestor { path: String, a: String, b: String },
    /// The commit a name points to.
    CommitOf { path: String, name: String },
    /// The repository's top folder.
    TopLevel { path: String },
    /// The branch checked out ("HEAD": none).
    CurrentBranch { path: String },
    /// Repositories directly inside a folder: "folder<tab>branch" lines.
    SubRepos { path: String },
}

impl Ask {
    /// Its name in Raya's log of processes.
    pub fn name(&self) -> &'static str {
        match self {
            Ask::Changes { .. } => "git changes",
            Ask::Diff { .. } => "git diff",
            Ask::Branches { .. } => "git branches",
            Ask::Behind { .. } => "git behind",
            Ask::IsAncestor { .. } => "git is-ancestor",
            Ask::CommitOf { .. } => "git commit-of",
            Ask::TopLevel { .. } => "git top-level",
            Ask::CurrentBranch { .. } => "git current-branch",
            Ask::SubRepos { .. } => "find repositories",
        }
    }

    pub fn path(&self) -> &str {
        match self {
            Ask::Changes { path, .. }
            | Ask::Diff { path, .. }
            | Ask::Branches { path }
            | Ask::Behind { path, .. }
            | Ask::IsAncestor { path, .. }
            | Ask::CommitOf { path, .. }
            | Ask::TopLevel { path }
            | Ask::CurrentBranch { path }
            | Ask::SubRepos { path } => path,
        }
    }

    fn fields(&self) -> (&'static str, Vec<&str>) {
        match self {
            Ask::Changes { path, base } => ("changes", vec![path, base]),
            Ask::Diff { path, base, prefix } => ("diff", vec![path, base, prefix]),
            Ask::Branches { path } => ("branches", vec![path]),
            Ask::Behind { path, base, branches } => ("behind", [path, base].into_iter().chain(branches).map(String::as_str).collect()),
            Ask::IsAncestor { path, a, b } => ("is-ancestor", vec![path, a, b]),
            Ask::CommitOf { path, name } => ("commit-of", vec![path, name]),
            Ask::TopLevel { path } => ("top-level", vec![path]),
            Ask::CurrentBranch { path } => ("current-branch", vec![path]),
            Ask::SubRepos { path } => ("sub-repos", vec![path]),
        }
    }

    fn from_fields(op: &str, args: Vec<String>) -> Option<Ask> {
        let count = args.len();
        let mut args = args.into_iter();
        let mut next = || args.next();
        Some(match (op, count) {
            ("changes", 2) => Ask::Changes { path: next()?, base: next()? },
            ("diff", 3) => Ask::Diff { path: next()?, base: next()?, prefix: next()? },
            ("branches", 1) => Ask::Branches { path: next()? },
            ("behind", 2..) => Ask::Behind { path: next()?, base: next()?, branches: args.collect() },
            ("is-ancestor", 3) => Ask::IsAncestor { path: next()?, a: next()?, b: next()? },
            ("commit-of", 2) => Ask::CommitOf { path: next()?, name: next()? },
            ("top-level", 1) => Ask::TopLevel { path: next()? },
            ("current-branch", 1) => Ask::CurrentBranch { path: next()? },
            ("sub-repos", 1) => Ask::SubRepos { path: next()? },
            _ => return None,
        })
    }
}

/// Why a request has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    /// The folder is not there.
    Gone,
    NotARepository,
    /// `git` took longer than the request allows, and was ended.
    TimedOut,
    Cancelled,
    /// The helper does not take this request (a name git would read as an option, say).
    Refused,
    /// `git` said no; the text is its own.
    Git,
}

const FAILS: [(Fail, &str); 6] = [
    (Fail::Gone, "gone"),
    (Fail::NotARepository, "not-a-repository"),
    (Fail::TimedOut, "timed-out"),
    (Fail::Cancelled, "cancelled"),
    (Fail::Refused, "refused"),
    (Fail::Git, "git"),
];

pub type Answer = Result<Vec<Vec<u8>>, (Fail, String)>;

/// From Raya to the helper.
#[derive(Debug, PartialEq)]
pub enum Request {
    /// `limit_ms`: how long it may run, counted from when it starts (not while it waits its turn).
    Do { id: u64, limit_ms: u64, ask: Ask },
    /// Nobody waits for this one anymore.
    Cancel { id: u64 },
}

/// From the helper to Raya.
#[derive(Debug, PartialEq)]
pub enum Reply {
    /// The first message, before anything is asked.
    Hello { protocol: u64, version: String },
    Done { id: u64, answer: Answer },
}

impl Request {
    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        match self {
            Request::Do { id, limit_ms, ask } => {
                let (op, args) = ask.fields();
                let (id, limit) = (id.to_le_bytes(), limit_ms.to_le_bytes());
                let mut fields: Vec<&[u8]> = vec![b"do", &id, &limit, op.as_bytes()];
                fields.extend(args.iter().map(|a| a.as_bytes()));
                send(to, &fields)
            }
            Request::Cancel { id } => send(to, &[b"cancel", &id.to_le_bytes()]),
        }
    }

    /// None: the other side closed.
    pub fn read(from: &mut impl Read) -> io::Result<Option<Request>> {
        let Some(fields) = receive(from)? else { return Ok(None) };
        let mut f = fields.into_iter();
        let request = match f.next().as_deref() {
            Some(b"do") => {
                let (id, limit_ms, op) = (number(f.next())?, number(f.next())?, text(f.next())?);
                let args = f.map(|a| text(Some(a))).collect::<io::Result<Vec<_>>>()?;
                Request::Do { id, limit_ms, ask: Ask::from_fields(&op, args).ok_or_else(|| bad("unknown operation"))? }
            }
            Some(b"cancel") => Request::Cancel { id: number(f.next())? },
            _ => return Err(bad("unknown message")),
        };
        Ok(Some(request))
    }
}

impl Reply {
    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        match self {
            Reply::Hello { protocol, version } => send(to, &[b"hello", NAME.as_bytes(), &protocol.to_le_bytes(), version.as_bytes()]),
            Reply::Done { id, answer: Ok(fields) } => {
                let id = id.to_le_bytes();
                let mut all: Vec<&[u8]> = vec![b"ok", &id];
                all.extend(fields.iter().map(Vec::as_slice));
                send(to, &all)
            }
            Reply::Done { id, answer: Err((fail, said)) } => {
                let name = FAILS.iter().find(|(f, _)| f == fail).map_or("git", |(_, n)| n);
                send(to, &[b"fail", &id.to_le_bytes(), name.as_bytes(), said.as_bytes()])
            }
        }
    }

    pub fn read(from: &mut impl Read) -> io::Result<Option<Reply>> {
        let Some(fields) = receive(from)? else { return Ok(None) };
        let mut f = fields.into_iter();
        let reply = match f.next().as_deref() {
            Some(b"hello") => {
                if text(f.next())? != NAME {
                    return Err(bad("not Raya's git helper"));
                }
                Reply::Hello { protocol: number(f.next())?, version: text(f.next())? }
            }
            Some(b"ok") => Reply::Done { id: number(f.next())?, answer: Ok(f.collect()) },
            Some(b"fail") => {
                let (id, name, said) = (number(f.next())?, text(f.next())?, text(f.next())?);
                let fail = FAILS.iter().find(|(_, n)| *n == name).map(|(f, _)| *f).ok_or_else(|| bad("unknown failure"))?;
                Reply::Done { id, answer: Err((fail, said)) }
            }
            _ => return Err(bad("unknown message")),
        };
        Ok(Some(reply))
    }
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

fn number(field: Option<Vec<u8>>) -> io::Result<u64> {
    field.and_then(|f| f.try_into().ok()).map(u64::from_le_bytes).ok_or_else(|| bad("a number was expected"))
}

fn text(field: Option<Vec<u8>>) -> io::Result<String> {
    field.and_then(|f| String::from_utf8(f).ok()).ok_or_else(|| bad("text was expected"))
}

fn send(to: &mut impl Write, fields: &[&[u8]]) -> io::Result<()> {
    let size: usize = fields.iter().map(|f| f.len() + 4).sum();
    if size > MAX_MESSAGE {
        return Err(bad("message too large"));
    }
    let mut message = Vec::with_capacity(size + 4);
    message.extend((size as u32).to_le_bytes());
    for f in fields {
        message.extend((f.len() as u32).to_le_bytes());
        message.extend(*f);
    }
    to.write_all(&message)?;
    to.flush()
}

fn receive(from: &mut impl Read) -> io::Result<Option<Vec<Vec<u8>>>> {
    let mut size = [0u8; 4];
    // Nothing at all is the other side closing; half a message is an error.
    let mut got = 0;
    while got < 4 {
        match from.read(&mut size[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let size = u32::from_le_bytes(size) as usize;
    if size > MAX_MESSAGE {
        return Err(bad("not a message"));
    }
    let mut message = vec![0u8; size];
    from.read_exact(&mut message)?;
    let mut rest = message.as_slice();
    let mut fields = Vec::new();
    while !rest.is_empty() {
        let (len, after) = rest.split_first_chunk::<4>().ok_or_else(|| bad("broken message"))?;
        let len = u32::from_le_bytes(*len) as usize;
        if len > after.len() {
            return Err(bad("broken message"));
        }
        let (field, after) = after.split_at(len);
        fields.push(field.to_vec());
        rest = after;
    }
    Ok(Some(fields))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_the_trip() {
        let p = || "/home/m/meu projeto/ação".to_string();
        let asks = [
            Ask::Changes { path: p(), base: "main".into() },
            Ask::Diff { path: p(), base: "main".into(), prefix: String::new() },
            Ask::Branches { path: p() },
            Ask::Behind { path: p(), base: "dev".into(), branches: vec!["a\nb".into(), "ü".into()] },
            Ask::IsAncestor { path: p(), a: "x".into(), b: "y".into() },
            Ask::CommitOf { path: p(), name: "main".into() },
            Ask::TopLevel { path: p() },
            Ask::CurrentBranch { path: p() },
            Ask::SubRepos { path: p() },
        ];
        let mut requests: Vec<Request> = asks.into_iter().enumerate().map(|(i, ask)| Request::Do { id: i as u64, limit_ms: 5, ask }).collect();
        requests.push(Request::Cancel { id: 3 });
        let mut wire = Vec::new();
        requests.iter().for_each(|r| r.write(&mut wire).unwrap());
        let mut from = wire.as_slice();
        for r in &requests {
            assert_eq!(Request::read(&mut from).unwrap().as_ref(), Some(r));
        }
        assert_eq!(Request::read(&mut from).unwrap(), None);

        let replies = [
            Reply::Hello { protocol: PROTOCOL, version: "1.2.3".into() },
            Reply::Done { id: 7, answer: Ok(vec![vec![0, 255], vec![]]) },
            Reply::Done { id: 8, answer: Err((Fail::TimedOut, "30 s".into())) },
        ];
        let mut wire = Vec::new();
        replies.iter().for_each(|r| r.write(&mut wire).unwrap());
        let mut from = wire.as_slice();
        for r in &replies {
            assert_eq!(Reply::read(&mut from).unwrap().as_ref(), Some(r));
        }
    }

    #[test]
    fn what_is_not_a_message_is_refused() {
        // WSL's own words (UTF-16) where the first message should be.
        let words: Vec<u8> = "There is no distribution".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(Reply::read(&mut words.as_slice()).is_err());
        let ask = |fields: &[&[u8]]| {
            let mut wire = Vec::new();
            send(&mut wire, fields).unwrap();
            Request::read(&mut wire.as_slice())
        };
        let n = 1u64.to_le_bytes();
        assert!(ask(&[b"do", &n, &n, b"sh", b"rm -rf /"]).is_err(), "an operation that does not exist");
        assert!(ask(&[b"do", &n, &n, b"changes", b"/one"]).is_err(), "an argument missing");
        assert!(ask(&[b"do", &n, &n, b"branches", b"/a", b"/b"]).is_err(), "an argument too many");
        assert!(Request::read(&mut [9u8, 0, 0, 0, 1].as_slice()).is_err(), "cut in the middle");
    }
}
