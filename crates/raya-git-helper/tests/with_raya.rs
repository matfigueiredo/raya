//! The real helper, driven by Raya's real side of the conversation, on this Linux machine: the
//! only thing left out is `wsl.exe` in between.
#![cfg(target_os = "linux")]

use raya_core::exec;
use raya_core::git;
use raya_core::helper::{self, Cancel, Helper, Pace, Trouble, Turn};
use raya_core::model::Location;
use raya_git_helper::{Ask, Fail, Reply, Request};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const HELPER: &str = env!("CARGO_BIN_EXE_raya-git-helper");

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The usual times, made short.
fn pace() -> Pace {
    Pace { limit: ms(10_000), stuck: ms(20_000), hello: ms(5_000), waits: [ms(50), ms(100), ms(200)], healthy: ms(60_000) }
}

struct Place(PathBuf);

impl Place {
    /// A folder with a space and accents in its name.
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("raya helper ação {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Place(dir.canonicalize().unwrap())
    }

    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// A repository on branch `tarefa`, one commit after `main`, with a changed file and a new one.
    fn repo(&self, name: &str) -> String {
        let dir = self.at(name);
        std::fs::create_dir_all(&dir).unwrap();
        run_git(&dir, &["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        run_git(&dir, &["add", "."]);
        run_git(&dir, &["commit", "-qm", "start"]);
        run_git(&dir, &["checkout", "-q", "-b", "tarefa"]);
        std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
        run_git(&dir, &["commit", "-qam", "two"]);
        std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(dir.join("novo não commitado.txt"), "x").unwrap();
        dir.to_str().unwrap().to_string()
    }

    /// A `git` that sleeps for `seconds` in folders named "slow...", and is the real one elsewhere.
    fn slow_git(&self, seconds: u32) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let bin = self.at("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let real = String::from_utf8(Command::new("sh").args(["-c", "command -v git"]).output().unwrap().stdout).unwrap();
        let log = self.at("slow.log");
        let script = format!(
            "#!/bin/sh\ncase \"$PWD\" in */slow*) echo $$ >> '{}'; sleep {seconds}; exit 1;; esac\nexec '{}' \"$@\"\n",
            log.display(),
            real.trim()
        );
        std::fs::write(bin.join("git"), script).unwrap();
        std::fs::set_permissions(bin.join("git"), std::fs::Permissions::from_mode(0o755)).unwrap();
        bin
    }

    fn slow_runs(&self) -> Vec<i32> {
        std::fs::read_to_string(self.at("slow.log")).unwrap_or_default().lines().map(|l| l.parse().unwrap()).collect()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run_git(dir: &Path, args: &[&str]) {
    let out = Command::new("git").args(["-c", "user.email=t@example.com", "-c", "user.name=t"]).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn with_path(bin: &Path) -> String {
    format!("{}:{}", bin.display(), std::env::var("PATH").unwrap())
}

fn start(path: String) -> impl Fn() -> anyhow::Result<Command> + Send + Sync {
    move || {
        let mut cmd = Command::new(HELPER);
        cmd.arg("--serve").env("PATH", &path);
        Ok(cmd)
    }
}

fn plain() -> Helper {
    Helper::new(pace(), start(std::env::var("PATH").unwrap()))
}

fn alive(pid: i32) -> bool {
    // A process that ended and was not collected yet does not count.
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.contains(") Z "))
}

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let since = Instant::now();
    while !ready() {
        assert!(since.elapsed() < Duration::from_secs(5), "{what}");
        std::thread::sleep(ms(5));
    }
}

fn changes(path: &str) -> Ask {
    Ask::Changes { path: path.into(), base: "main".into() }
}

fn branches(path: &str) -> Ask {
    Ask::Branches { path: path.into() }
}

#[test]
fn says_the_same_as_git_run_directly() {
    let place = Place::new("same");
    let folder = place.0.to_str().unwrap().to_string();
    let repos: Vec<(String, String, String)> =
        (0..10).map(|i| format!("serviço {i}")).map(|d| (d.clone(), place.repo(&d), "main".to_string())).collect();
    std::fs::create_dir_all(place.at("só uma pasta")).unwrap();
    helper::replace("Same", plain());
    let wsl = Location::Wsl { distro: "Same".into(), path: folder.clone() };
    let here = Location::Local { path: folder.clone() };
    let never = Cancel::default();

    // Ten repositories at once.
    let (a, b) = (git::changes_many(&wsl, &repos, &never).unwrap(), git::changes_many(&here, &repos, &never).unwrap());
    let shown = |l: &git::Look| l.files.iter().map(|f| format!("{f:?}")).collect::<Vec<_>>();
    assert_eq!(shown(&a), shown(&b));
    assert_eq!(a.files.len(), 20);
    assert!(a.failed.is_empty());
    assert!(a.files.iter().any(|f| f.path == "novo não commitado.txt" && f.kind == "new"));
    let text = git::diff_many(&wsl, &repos, &never).unwrap();
    assert_eq!(text, git::diff_many(&here, &repos, &never).unwrap());
    assert!(text.contains("+++ b/serviço 9/a.txt"), "{text}");

    // One of them.
    let one = |side: &Location| side.with_path(repos[0].1.clone());
    assert_eq!(git::changes(&one(&wsl), "main", &never).unwrap().len(), 2);
    assert_eq!(git::diff(&one(&wsl), "main", &never).unwrap(), git::diff(&one(&here), "main", &never).unwrap());
    assert_eq!(git::branches(&one(&wsl)).unwrap(), git::branches(&one(&here)).unwrap());
    assert_eq!(git::current_branch(&one(&wsl)).unwrap(), "tarefa");
    assert_eq!(git::repo_info(&one(&wsl)).unwrap().toplevel, repos[0].1);
    assert_eq!(git::commit_of(&one(&wsl), "main"), git::commit_of(&one(&here), "main"));
    assert_eq!(git::commit_of(&one(&wsl), "nada"), None);
    assert_eq!(git::is_ancestor(&one(&wsl), "main", "tarefa"), Some(true));
    assert_eq!(git::is_ancestor(&one(&wsl), "tarefa", "main"), Some(false));
    assert_eq!(git::is_ancestor(&one(&wsl), "nada", "main"), None);
    let compare = |side: &Location| {
        let each = |(_, p, b): &(String, String, String)| git::Compare { repo: side.with_path(p.clone()), base: b.clone(), branches: vec!["tarefa".into(), "nada".into()] };
        git::behind(&repos.iter().map(each).collect::<Vec<_>>())
    };
    assert_eq!(compare(&wsl), compare(&here));
    assert_eq!(compare(&wsl)[9]["tarefa"], (1, 0));
    let found = |side: &Location| git::sub_repos(side).unwrap().into_iter().map(|r| (r.dir, r.base_branch)).collect::<Vec<_>>();
    assert_eq!(found(&wsl), found(&here));
    assert_eq!(found(&wsl).len(), 10);
}

#[test]
fn tells_apart_what_cannot_be_read() {
    let place = Place::new("unread");
    let good = place.repo("good");
    std::fs::create_dir_all(place.at("plain")).unwrap();
    let (plain_folder, gone) = (place.at("plain").to_str().unwrap().to_string(), place.at("gone").to_str().unwrap().to_string());
    helper::replace("Unread", plain());
    let wsl = Location::Wsl { distro: "Unread".into(), path: "/".into() };
    let never = Cancel::default();
    let why = |path: &str| git::changes(&wsl.with_path(path.into()), "main", &never).unwrap_err().to_string();
    assert!(why(&plain_folder).contains("não é mais um repositório git"), "{}", why(&plain_folder));
    assert!(why(&gone).contains("não existe mais"), "{}", why(&gone));

    // Among others, the ones that can be read are shown and the rest is named.
    let entry = |d: &str, p: &str| (d.to_string(), p.to_string(), "main".to_string());
    let look = git::changes_many(&wsl, &[entry("good", &good), entry("plain", &plain_folder)], &never).unwrap();
    assert_eq!((look.files.len(), look.failed.len()), (2, 1));
    assert_eq!(look.failed[0].0, "plain");
    // None can: an error, never an empty list.
    assert!(git::changes_many(&wsl, &[entry("plain", &plain_folder)], &never).is_err());
}

#[test]
fn names_git_would_take_for_options_are_refused() {
    let place = Place::new("options");
    let repo = place.repo("r");
    let h = plain();
    let out = place.at("written");
    let ask = Ask::Diff { path: repo.clone(), base: format!("--output={}", out.display()), prefix: String::new() };
    assert!(matches!(h.ask(ask), Err(Trouble::Failed(Fail::Refused, _))));
    assert!(!out.exists());
    assert!(matches!(h.ask(branches("relative")), Err(Trouble::Failed(Fail::Refused, _))));
}

#[test]
fn a_slow_repository_does_not_hold_the_others() {
    let place = Place::new("slow");
    let (slow, quick) = (place.repo("slow"), place.repo("quick"));
    let bin = place.slow_git(30);
    let h = Arc::new(Helper::new(Pace { limit: ms(1500), ..pace() }, start(with_path(&bin))));
    let since = Instant::now();
    std::thread::scope(|s| {
        // Asked first, answered last.
        let late = s.spawn(|| (h.ask(changes(&slow)), since.elapsed()));
        wait_for("the slow one runs", || !place.slow_runs().is_empty());
        for _ in 0..5 {
            assert!(h.ask(changes(&quick)).is_ok());
        }
        assert!(since.elapsed() < ms(1400), "{:?}", since.elapsed());
        let (answer, took) = late.join().unwrap();
        assert_eq!(answer, Err(Trouble::Failed(Fail::TimedOut, String::new())));
        assert!(took >= ms(1500) && took < ms(4000), "{took:?}");
    });
    // The git that took too long is gone, and the helper goes on.
    wait_for("the slow git ended", || place.slow_runs().iter().all(|p| !alive(*p)));
    assert!(h.ask(changes(&quick)).is_ok());
}

#[test]
fn four_at_a_time() {
    let place = Place::new("four");
    let asks: Vec<Ask> = (0..6).map(|i| changes(&place.repo(&format!("slow{i}")))).collect();
    let bin = place.slow_git(1);
    let h = Helper::new(pace(), start(with_path(&bin)));
    std::thread::scope(|s| {
        s.spawn(|| h.ask_all(asks, &Cancel::default()));
        wait_for("four run", || place.slow_runs().len() == 4);
        std::thread::sleep(ms(400));
        assert_eq!(place.slow_runs().len(), 4, "the others wait their turn");
        wait_for("then the rest", || place.slow_runs().len() == 6);
    });
}

#[test]
fn equal_requests_share_one_run_and_the_last_to_leave_cancels() {
    let place = Place::new("shared");
    let (slow, quick) = (place.repo("slow"), place.repo("quick"));
    let bin = place.slow_git(30);
    let h = Helper::new(pace(), start(with_path(&bin)));
    let turn = Turn::default();
    std::thread::scope(|s| {
        // The panel asks for the same task three times.
        let waiting: Vec<_> = (0..3).map(|_| turn.to("slow")).map(|c| s.spawn({ let (h, slow) = (&h, &slow); move || h.ask_all(vec![changes(slow)], &c).remove(0) })).collect();
        wait_for("it runs", || !place.slow_runs().is_empty());
        std::thread::sleep(ms(200));
        assert_eq!(place.slow_runs().len(), 1, "one run for the three");
        // The user picks another card.
        let since = Instant::now();
        let now = turn.to("quick");
        for w in waiting {
            assert_eq!(w.join().unwrap(), Err(Trouble::Failed(Fail::Cancelled, String::new())));
        }
        assert!(h.ask_all(vec![changes(&quick)], &now).remove(0).is_ok());
        assert!(since.elapsed() < ms(1000), "{:?}", since.elapsed());
    });
    wait_for("the git of the card left behind ended", || place.slow_runs().iter().all(|p| !alive(*p)));
}

#[test]
fn a_helper_that_is_ended_comes_back() {
    let place = Place::new("back");
    let (slow, quick) = (place.repo("slow"), place.repo("quick"));
    let bin = place.slow_git(2);
    let h = Helper::new(pace(), start(with_path(&bin)));
    assert!(h.ask(changes(&quick)).is_ok());
    let first = h.pid().unwrap();
    std::thread::scope(|s| {
        // One request on its way when it ends: asked again to the next helper.
        let late = s.spawn(|| h.ask(changes(&slow)));
        wait_for("it runs", || !place.slow_runs().is_empty());
        Command::new("kill").args(["-9", &first.to_string()]).status().unwrap();
        // Its git does not stay behind.
        wait_for("its git ended", || !alive(place.slow_runs()[0]));
        assert!(matches!(late.join().unwrap(), Err(Trouble::Failed(Fail::NotARepository, _))), "answered by the new one");
    });
    assert_ne!(h.pid().unwrap(), first);
    assert!(h.ask(changes(&quick)).is_ok());
}

#[test]
fn a_helper_that_keeps_ending_is_left_alone() {
    let starts = Arc::new(AtomicUsize::new(0));
    let count = starts.clone();
    let h = Helper::new(pace(), move || {
        count.fetch_add(1, Ordering::SeqCst);
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo 'something is wrong' >&2; exit 3"]);
        Ok(cmd)
    });
    let since = Instant::now();
    let Err(Trouble::Off(why)) = h.ask(branches("/")) else { panic!("it answered") };
    assert!(why.contains("something is wrong"), "{why}");
    assert!(since.elapsed() >= ms(350), "waits longer each time");
    assert_eq!(starts.load(Ordering::SeqCst), 4);
    for _ in 0..20 {
        assert!(matches!(h.ask(branches("/")), Err(Trouble::Off(_))));
    }
    assert_eq!(starts.load(Ordering::SeqCst), 4, "never started again");
}

#[test]
fn what_wsl_says_reaches_the_user() {
    // wsl.exe prints its own errors on stdout, in UTF-16.
    let h = Helper::new(pace(), || {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", r"printf 'N\0o\0 \0s\0u\0c\0h\0 \0d\0i\0s\0t\0r\0o\0'"]);
        Ok(cmd)
    });
    let Err(Trouble::Off(why)) = h.ask(branches("/")) else { panic!("it answered") };
    assert!(why.contains("No such distro"), "{why}");
}

#[test]
fn a_helper_that_says_nothing_is_ended() {
    let h = Helper::new(Pace { stuck: ms(300), ..pace() }, || {
        // Says hello, then never answers.
        let mut hello = Vec::new();
        Reply::Hello { protocol: raya_git_helper::PROTOCOL, version: "x".into() }.write(&mut hello).unwrap();
        let text: String = hello.iter().map(|b| format!("\\{b:03o}")).collect();
        let mut cmd = Command::new("sh");
        cmd.args(["-c", &format!("printf '{text}'; exec sleep 60")]);
        Ok(cmd)
    });
    let since = Instant::now();
    assert!(matches!(h.ask(branches("/")), Err(Trouble::Off(_))));
    assert!(since.elapsed() < Duration::from_secs(10));
}

/// Answers come with the id of their request, in the order they are ready.
#[test]
fn answers_out_of_order_and_the_end_of_stdin() {
    let place = Place::new("wire");
    let (slow, quick) = (place.repo("slow"), place.repo("quick"));
    let bin = place.slow_git(1);
    let mut child =
        Command::new(HELPER).arg("--serve").env("PATH", with_path(&bin)).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut to, mut from) = (child.stdin.take().unwrap(), BufReader::new(child.stdout.take().unwrap()));
    assert!(matches!(Reply::read(&mut from).unwrap(), Some(Reply::Hello { protocol: raya_git_helper::PROTOCOL, .. })));
    let mut ask = |id, path: &str| Request::Do { id, limit_ms: 60_000, ask: branches(path) }.write(&mut to).unwrap();
    ask(1, &slow);
    ask(2, &quick);
    let mut next = || match Reply::read(&mut from).unwrap() {
        Some(Reply::Done { id, answer }) => (id, answer.is_ok()),
        other => panic!("{other:?}"),
    };
    assert_eq!((next(), next()), ((2, true), (1, false)));

    // Raya ends in the middle of a request: the helper and its git go too.
    ask(3, &slow);
    wait_for("it runs", || place.slow_runs().len() == 2);
    drop(to);
    let since = Instant::now();
    assert!(child.wait().unwrap().success());
    assert!(since.elapsed() < ms(2000), "{:?}", since.elapsed());
    wait_for("its git ended", || !alive(place.slow_runs()[1]));
}

/// Raya killed outright, with nothing said: this test's own program plays Raya.
#[test]
fn nothing_is_left_when_raya_is_killed() {
    let place = Place::new("killed");
    let slow = place.repo("slow");
    let bin = place.slow_git(60);
    let mut raya = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "plays_raya"])
        .env("RAYA_TEST_REPO", &slow)
        .env("RAYA_TEST_DATA", place.at("data"))
        .env("PATH", with_path(&bin))
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    wait_for("it runs", || !place.slow_runs().is_empty());
    let log = std::fs::read_to_string(place.at("data/processes.log")).unwrap();
    let helper: i32 = log.split("pid=").last().unwrap().split_whitespace().next().unwrap().parse().unwrap();
    assert!(alive(helper), "{log}");
    raya.kill().unwrap();
    raya.wait().unwrap();
    wait_for("the helper ended", || !alive(helper));
    wait_for("its git ended", || place.slow_runs().iter().all(|p| !alive(*p)));

    // The next start tells what was last.
    let told = raya_core::journal::open(&place.at("data"), "test").expect("an end without closing");
    assert!(told.last.as_ref().unwrap().starts_with("raya-git-helper, git helper (20"), "{told:?}");
    let report = std::fs::read_to_string(told.report).unwrap();
    assert!(report.trim_end().ends_with("ask    git changes"), "{report}");
    assert!(!report.contains("slow"), "no paths: {report}");
}

#[test]
#[ignore]
fn plays_raya() {
    let _ = raya_core::journal::open(Path::new(&std::env::var("RAYA_TEST_DATA").unwrap()), "test");
    let h = plain();
    let _ = h.ask(changes(&std::env::var("RAYA_TEST_REPO").unwrap()));
}

/// `exec::folder_exists` and friends are not the helper's: they stay as they were.
#[test]
fn local_projects_do_not_use_it() {
    let place = Place::new("local");
    let repo = place.repo("r");
    let here = Location::Local { path: repo };
    assert!(exec::folder_exists(&here));
    assert_eq!(git::changes(&here, "main", &Cancel::default()).unwrap().len(), 2);
}
