//! End-to-end check of the WSL bridge on a real machine. Run `scripts/wsl-test.ps1`: it builds
//! the git helper for Linux first (RAYA_GIT_HELPER says where it is).
#![cfg(windows)]

use raya_core::exec::{self, wsl_sh};
use raya_core::git;
use raya_core::helper::{self, Cancel};
use raya_core::journal;
use raya_core::model::{Agent, AppState, Location, Project};
use raya_core::tasks::{self, NewTask};
use std::time::{Duration, Instant};

/// The first distro, with the git helper ready to be put in it.
fn distro() -> String {
    let program: &'static [u8] = std::fs::read(std::env::var("RAYA_GIT_HELPER").expect("RAYA_GIT_HELPER: the helper built for Linux")).unwrap().leak();
    helper::set_programs(helper::Programs { x86_64: program, aarch64: program });
    exec::wsl_distros().into_iter().next().expect("no WSL distro")
}

#[test]
#[ignore]
fn wsl_task_roundtrip() {
    let distro = distro();
    let home = exec::wsl_home(&distro).unwrap();
    let repo = format!("{home}/raya-smoke-repo");
    wsl_sh(
        "test", &distro,
        r#"rm -rf "$1" "$HOME/raya/raya-smoke-repo" && mkdir -p "$1" && cd "$1" && git init -q -b main && git config user.email t@t && git config user.name t && echo hi > a.txt && echo SECRET=1 > .env && printf '.env\n' > .gitignore && git add a.txt .gitignore && git commit -qm init"#,
        &[&repo],
    )
    .unwrap();

    let loc = Location::Wsl { distro: distro.clone(), path: repo.clone() };
    let info = git::repo_info(&loc).unwrap();
    assert_eq!(info.toplevel, repo);
    let project = Project { id: "p".into(), name: "raya-smoke-repo".into(), location: loc.clone(), base_branch: info.branch, git: true, board: Default::default(), repos: vec![] };

    let input = NewTask {
        project_id: "p".into(),
        prompt: "Fazer um teste com aspas 'simples' e $dólar".into(),
        agent: Agent::Claude,
        branch: None,
        existing_branch: false,
        install_deps: false,
        draft: false,
        in_project: false,
        after: None,
    };
    let task = tasks::create_task(&AppState::default(), &project, &input).unwrap();
    println!("worktree: {} branch: {}", task.worktree, task.branch);
    assert!(task.worktree.starts_with(&format!("{home}/raya/")));

    // .env was copied, and the agent's edit shows up as a change.
    let wt = loc.with_path(task.worktree.clone());
    assert_eq!(exec::run(&wt, "cat", &[".env"]).unwrap(), "SECRET=1");
    wsl_sh("test", &distro, r#"cd "$1" && echo bye >> a.txt && echo new > b.txt"#, &[&task.worktree]).unwrap();
    let changes = git::changes(&wt, &project.base_branch, &Cancel::default()).unwrap();
    println!("changes: {changes:?}");
    assert!(changes.iter().any(|c| c.path == "a.txt" && c.added == Some(1)));
    assert!(changes.iter().any(|c| c.path == "b.txt" && c.kind == "new"));

    let agents = tasks::available_agents(&loc);
    println!("installed agents: {agents:?}");
    assert!(agents.contains(&Agent::Claude));

    let launch = tasks::task_launch(&project, &task, false, false).unwrap();
    println!("launch: {} {:?}", launch.program, launch.args);
    let status = tasks::status_file(&loc, &task.id).unwrap();
    println!("status file: {status}");

    // A new Claude Code task keeps its conversation under its own id.
    assert!(launch.args.last().unwrap().contains(&format!("--session-id {}", task.id)));
    assert!(launch.env.iter().any(|(k, _)| k == "RAYA_PROMPT"));

    tasks::remove_task(&project, &task).unwrap();
    assert!(exec::run(&loc, "test", &["-d", &task.worktree]).is_err());

    // The same title again: the old branch is still there, so the new task gets "-2".
    let again = tasks::create_task(&AppState::default(), &project, &input).unwrap();
    println!("again: {} branch: {}", again.worktree, again.branch);
    assert_eq!(again.branch, format!("{}-2", task.branch));
    let (task_dir, inner) = task.worktree.rsplit_once('/').unwrap();
    assert_eq!(inner, "raya-smoke-repo");
    assert_eq!(again.worktree, format!("{task_dir}-2/{inner}"));
    // Working on a branch that already exists, and refusing a new branch whose name is taken.
    exec::run(&loc, "git", &["branch", "ja-existe"]).unwrap();
    assert!(git::branches(&loc).unwrap().contains(&"ja-existe".to_string()));
    let on_existing = NewTask { branch: Some("ja-existe".into()), existing_branch: true, ..input.clone() };
    let t3 = tasks::create_task(&AppState::default(), &project, &on_existing).unwrap();
    assert_eq!(t3.branch, "ja-existe");
    let head = exec::run(&loc.with_path(t3.worktree.clone()), "git", &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap();
    assert_eq!(head, "ja-existe");
    let taken = NewTask { branch: Some("ja-existe".into()), existing_branch: false, ..input.clone() };
    let err = tasks::create_task(&AppState::default(), &project, &taken).unwrap_err().to_string();
    assert!(err.contains("já existe uma branch"), "{err}");
    tasks::remove_task(&project, &t3).unwrap();

    // Removing a task whose folder was already deleted by hand must not dead-end.
    wsl_sh("test", &distro, r#"rm -rf "$1""#, &[&again.worktree]).unwrap();
    tasks::remove_task(&project, &again).unwrap();
    wsl_sh("test", &distro, r#"rm -rf "$1""#, &[&repo]).unwrap();
}

#[test]
#[ignore]
fn wsl_plain_folder_and_init() {
    let distro = distro();
    let home = exec::wsl_home(&distro).unwrap();
    let dir = format!("{home}/raya-smoke-plain");
    wsl_sh("test", &distro, r#"rm -rf "$1" && mkdir -p "$1" && echo hi > "$1/a.txt""#, &[&dir]).unwrap();
    let loc = Location::Wsl { distro: distro.clone(), path: dir.clone() };
    assert!(git::repo_info(&loc).is_err(), "should not be a repo yet");

    // Plain mode: a task works in the folder itself and removing it touches nothing.
    let project = Project { id: "p".into(), name: "plain".into(), location: loc.clone(), base_branch: String::new(), git: false, board: Default::default(), repos: vec![] };
    let input = NewTask { project_id: "p".into(), prompt: "tarefa".into(), agent: Agent::Shell, branch: None, existing_branch: false, install_deps: false, draft: false, in_project: false, after: None };
    let task = tasks::create_task(&AppState::default(), &project, &input).unwrap();
    assert_eq!(task.worktree, dir);
    tasks::remove_task(&project, &task).unwrap();
    assert_eq!(exec::run(&loc, "cat", &["a.txt"]).unwrap(), "hi");

    // Init mode: becomes a repo with one commit.
    git::init_repo(&loc).unwrap();
    let info = git::repo_info(&loc).unwrap();
    println!("branch after init: {}", info.branch);
    wsl_sh("test", &distro, r#"rm -rf "$1""#, &[&dir]).unwrap();
}

/// A folder in WSL that groups repositories: found with one `wsl.exe`, a task gets a worktree
/// of each plus the loose top files, and deleting it leaves the folder as it was.
#[test]
#[ignore]
fn wsl_folder_of_repositories() {
    let distro = distro();
    let home = exec::wsl_home(&distro).unwrap();
    let folder = format!("{home}/raya-smoke-multi");
    wsl_sh(
        "test", &distro,
        r#"rm -rf "$1" "$HOME/raya/raya-smoke-multi" && mkdir -p "$1/docs" && cd "$1" && echo rules > CLAUDE.md && for r in front:main back:dev; do d=${r%%:*}; b=${r#*:}; mkdir "$d" && (cd "$d" && git init -q -b "$b" && git config user.email t@t && git config user.name t && echo hi > a.txt && echo S=1 > .env && printf '.env\n' > .gitignore && git add a.txt .gitignore && git commit -qm init); done"#,
        &[&folder],
    )
    .unwrap();
    let loc = Location::Wsl { distro: distro.clone(), path: folder.clone() };
    let repos = git::sub_repos(&loc).unwrap();
    let found: Vec<(&str, &str)> = repos.iter().map(|r| (r.dir.as_str(), r.base_branch.as_str())).collect();
    assert_eq!(found, vec![("back", "dev"), ("front", "main")]);
    let project = Project { id: "p".into(), name: "raya-smoke-multi".into(), location: loc.clone(), base_branch: String::new(), git: false, board: Default::default(), repos };

    let input = NewTask { project_id: "p".into(), prompt: "Relatório semanal".into(), agent: Agent::Shell, branch: None, existing_branch: false, install_deps: false, draft: false, in_project: false, after: None };
    let task = tasks::create_task(&AppState::default(), &project, &input).unwrap();
    assert_eq!(task.worktree, format!("{home}/raya/raya-smoke-multi/relatorio-semanal/raya-smoke-multi"));
    let check = wsl_sh(
        "test", &distro,
        r#"cd "$1" && test -f CLAUDE.md && test ! -e docs && test -f front/.env && git -C front rev-parse --abbrev-ref HEAD && git -C back rev-parse --abbrev-ref HEAD"#,
        &[&task.worktree],
    )
    .unwrap();
    assert_eq!(check.lines().collect::<Vec<_>>(), vec!["raya/relatorio-semanal", "raya/relatorio-semanal"]);

    // A change in back shows up there, against back's own base.
    wsl_sh("test", &distro, r#"cd "$1/back" && echo more >> a.txt"#, &[&task.worktree]).unwrap();
    let back = tasks::task_repos(&project, &task).into_iter().find(|r| r.dir == "back").unwrap();
    assert!(git::changes(&back.wt, &back.base, &Cancel::default()).unwrap().iter().any(|c| c.path == "a.txt" && c.added == Some(1)));
    // All repositories at once, in one shell: the same answer, marked with each repository.
    wsl_sh("test", &distro, r#"cd "$1/front" && echo new > b.txt"#, &[&task.worktree]).unwrap();
    let repos: Vec<(String, String, String)> = tasks::task_repos(&project, &task).into_iter().map(|r| (r.dir, r.wt.path().to_string(), r.base)).collect();
    let all = git::changes_many(&loc, &repos, &Cancel::default()).unwrap().files;
    assert!(all.iter().any(|c| c.repo.as_deref() == Some("back") && c.path == "a.txt" && c.added == Some(1)), "{all:?}");
    assert!(all.iter().any(|c| c.repo.as_deref() == Some("front") && c.path == "b.txt" && c.kind == "new"), "{all:?}");
    assert_eq!(all.len(), 2);

    // The terminal opens in the task's folder, the one that holds both copies.
    let launch = tasks::task_launch(&project, &task, false, false).unwrap();
    assert!(launch.args.windows(2).any(|w| w[0] == "--cd" && w[1] == task.worktree), "{:?}", launch.args);

    tasks::remove_task(&project, &task).unwrap();
    let gone = wsl_sh("test", &distro, r#"test ! -e "$1" && test ! -e "$(dirname "$1")" && test -f "$2/back/a.txt" && echo ok"#, &[&task.worktree, &folder]).unwrap();
    assert_eq!(gone.trim(), "ok");
    let _ = wsl_sh("test", &distro, r#"rm -rf "$1" "$HOME/raya/raya-smoke-multi""#, &[&folder]);
}

/// The `raya` skill lands where the agents look (`~/.agents/skills` and `~/.claude/skills`),
/// is left as it is the second time, and other skills there are not touched.
#[test]
#[ignore]
fn wsl_raya_skill() {
    let distro = distro();
    let loc = Location::Wsl { distro: distro.clone(), path: String::new() };
    let list = |dir: &str| exec::wsl_sh("test", &distro, r#"ls -1 "$HOME/$1" 2>/dev/null | sort | tr '\n' ' '"#, &[dir]).unwrap();
    let before = (list(".agents/skills"), list(".claude/skills"));
    raya_core::hooks::install_skill(&loc).unwrap();
    let stamp = exec::wsl_sh("test", &distro, r#"stat -c %Y "$HOME/.agents/skills/raya/SKILL.md""#, &[]).unwrap();
    raya_core::hooks::install_skill(&loc).unwrap();
    for dir in [".agents/skills", ".claude/skills"] {
        let text = exec::wsl_sh("test", &distro, r#"cat "$HOME/$1/raya/SKILL.md""#, &[dir]).unwrap();
        assert!(text.starts_with("---\nname: raya\n"), "{dir}: {text}");
    }
    assert_eq!(exec::wsl_sh("test", &distro, r#"stat -c %Y "$HOME/.agents/skills/raya/SKILL.md""#, &[]).unwrap(), stamp);
    // Only Raya's own skill goes away again.
    exec::wsl_sh("test", &distro, r#"for d in .agents .claude; do rm -f "$HOME/$d/skills/raya/SKILL.md"; rmdir "$HOME/$d/skills/raya"; done"#, &[]).unwrap();
    assert_eq!((list(".agents/skills"), list(".claude/skills")), before);
}

/// `count` repositories in a folder of the distro, each with a commit of its own beyond `main`,
/// a changed file and a new one.
fn repositories(distro: &str, folder: &str, count: usize) -> Vec<(String, String, String)> {
    let script = r#"rm -rf "$1" && mkdir -p "$1" && cd "$1" && i=0 && while [ $i -lt $2 ]; do d="serviço $i"; mkdir "$d"; ( cd "$d"; git init -q -b main; git config user.email t@t; git config user.name t; echo a > a.txt; git add .; git commit -qm start; git checkout -q -b task; echo b >> a.txt; git commit -qam more; echo c >> a.txt; echo n > "novo ação.txt" ) || exit 1; i=$((i+1)); done"#;
    wsl_sh("test", distro, script, &[folder, &count.to_string()]).unwrap();
    (0..count).map(|i| format!("serviço {i}")).map(|d| (d.clone(), format!("{folder}/{d}"), "main".to_string())).collect()
}

fn helpers_in(distro: &str) -> String {
    wsl_sh("test", distro, "pgrep -x raya-git-helper || true", &[]).unwrap()
}

/// Raya ended with TerminateProcess, as in the unexplained closes: the helper goes too, and the
/// log says when it was and what came last.
#[test]
#[ignore]
fn wsl_raya_ended_from_outside() {
    let distro = distro();
    let folder = format!("{}/raya helper ação", exec::wsl_home(&distro).unwrap());
    let repos = repositories(&distro, &folder, 1);
    let data = std::env::temp_dir().join(format!("raya-ended-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    let mut raya = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "plays_raya", "--nocapture"])
        .env("RAYA_TEST_REPO", &repos[0].1)
        .env("RAYA_TEST_DATA", &data)
        .spawn()
        .unwrap();
    let since = Instant::now();
    while !data.join("ready").exists() {
        assert!(since.elapsed() < Duration::from_secs(60), "it never got an answer");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!helpers_in(&distro).is_empty());
    raya.kill().unwrap();
    raya.wait().unwrap();
    let ended = Instant::now();
    while !helpers_in(&distro).is_empty() {
        assert!(ended.elapsed() < Duration::from_secs(15), "the helper stayed behind");
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("helper gone {} ms after Raya was ended", ended.elapsed().as_millis());
    let told = journal::open(&data, "test").expect("an end without closing");
    println!("{}", std::fs::read_to_string(&told.report).unwrap());
    assert!(told.last.unwrap().starts_with("wsl.exe, git helper"));
    let _ = wsl_sh("test", &distro, r#"rm -rf "$1""#, &[&folder]);
}

#[test]
#[ignore]
fn plays_raya() {
    let Ok(data) = std::env::var("RAYA_TEST_DATA") else { return };
    let distro = distro();
    let data = std::path::Path::new(&data);
    let _ = journal::open(data, "test");
    let loc = Location::Wsl { distro, path: std::env::var("RAYA_TEST_REPO").unwrap() };
    assert_eq!(git::changes(&loc, "main", &Cancel::default()).unwrap().len(), 2);
    std::fs::write(data.join("ready"), "").unwrap();
    std::thread::sleep(Duration::from_secs(120));
}

/// Before and after the git helper, on this machine: how long the changes panel and the diff
/// take, how many `wsl.exe` five minutes of the panel cost (a look every 15 s), and what an
/// idle helper weighs. RAYA_MEASURE_REPO: a repository of yours (base `main`, or
/// RAYA_MEASURE_BASE) instead of the ones made here.
#[test]
#[ignore]
fn wsl_measure() {
    let distro = distro();
    let data = std::env::temp_dir().join(format!("raya-measure-{}", std::process::id()));
    let _ = journal::open(&data, "measure");
    let started = |what: &str| {
        let log = std::fs::read_to_string(data.join("processes.log")).unwrap_or_default();
        log.lines().filter(|l| l.contains("  start  ") && l.contains(what)).count()
    };
    let folder = format!("{}/raya measure", exec::wsl_home(&distro).unwrap());
    let ten = repositories(&distro, &folder, 10);
    let one = match std::env::var("RAYA_MEASURE_REPO") {
        Ok(path) => (String::new(), path, std::env::var("RAYA_MEASURE_BASE").unwrap_or("main".into())),
        Err(_) => ten[0].clone(),
    };
    let wsl = Location::Wsl { distro: distro.clone(), path: folder.clone() };
    // The calls the panel made before the helper: one wsl.exe for each.
    let checked = |path: &str| {
        let at = wsl.with_path(path.to_string());
        assert!(!exec::folder_gone(&at) && exec::folder_exists(&at));
        exec::run(&at, "git", &["rev-parse", "--is-inside-work-tree"]).unwrap();
        at
    };
    let old_changes = || {
        let at = checked(&one.1);
        let mb = exec::run(&at, "git", &["merge-base", &one.2, "HEAD"]).unwrap();
        exec::run(&at, "git", &["-c", "core.quotepath=off", "diff", "--numstat", &mb]).unwrap();
        exec::run(&at, "git", &["-c", "core.quotepath=off", "status", "--porcelain=v1", "-uall"]).unwrap();
    };
    let old_diff = || {
        for (_, path, base) in &ten {
            let at = checked(path);
            let mb = exec::run(&at, "git", &["merge-base", base, "HEAD"]).unwrap();
            exec::run(&at, "git", &["-c", "core.quotepath=off", "diff", "--no-color", &mb]).unwrap();
        }
    };
    // Several repositories were already read by one script in one wsl.exe.
    let old_many = || {
        let script = r#"while [ $# -ge 3 ]; do d=$1; w=$2; b=$3; shift 3; git -C "$w" rev-parse --is-inside-work-tree >/dev/null 2>&1 || continue; mb=$(git -C "$w" merge-base "$b" HEAD 2>/dev/null) || mb=$b; echo "@raya repo $d"; git -C "$w" -c core.quotepath=off diff --numstat "$mb" 2>/dev/null; echo "@raya new"; git -C "$w" -c core.quotepath=off status --porcelain=v1 -uall 2>/dev/null; done; true"#;
        let args: Vec<&str> = ten.iter().flat_map(|(d, w, b)| [d.as_str(), w.as_str(), b.as_str()]).collect();
        assert!(wsl_sh("test", &distro, script, &args).unwrap().contains("@raya new"));
    };
    let never = Cancel::default();
    let new_changes = || assert!(git::changes(&wsl.with_path(one.1.clone()), &one.2, &never).is_ok());
    let measure = |what: &str, look: &dyn Fn()| {
        let before = started("wsl.exe");
        let mut times: Vec<u128> = (0..20)
            .map(|_| {
                let since = Instant::now();
                look();
                since.elapsed().as_millis()
            })
            .collect();
        let first = times[0];
        times[1..].sort();
        println!("{what}: first {first} ms, then {} ms (median), {} wsl.exe in 20 looks", times[10], started("wsl.exe") - before);
    };
    let once = |what: &str, look: &dyn Fn()| {
        let (before, since) = (started("wsl.exe"), Instant::now());
        look();
        println!("{what}: {} ms, {} wsl.exe", since.elapsed().as_millis(), started("wsl.exe") - before);
    };
    measure("one repository, before", &old_changes);
    let _ = wsl_sh("test", &distro, r#"rm -f "$HOME/.raya/bin/raya-git-helper""#, &[]);
    once("the very first look, putting the helper in the distro", &new_changes);
    measure("one repository, now   ", &new_changes);
    once("diff of 10 repositories, before", &old_diff);
    once("diff of 10 repositories, now   ", &|| assert!(git::diff_many(&wsl, &ten, &never).is_ok()));
    let look = git::changes_many(&wsl, &ten, &never).unwrap();
    assert_eq!((look.files.len(), look.failed.len()), (20, 0));
    measure("changes of 10 repositories, before", &old_many);
    measure("changes of 10 repositories, now   ", &|| assert!(git::changes_many(&wsl, &ten, &never).is_ok()));
    let idle = r#"grep -E 'VmRSS|RssAnon|Threads' /proc/$(pgrep -nx raya-git-helper)/status | tr -s '\t ' ' ' | tr '\n' ' '"#;
    println!("idle helper in the distro: {}", wsl_sh("test", &distro, idle, &[]).unwrap());
    if let Some(pid) = helper::of(&distro).pid() {
        let out = std::process::Command::new("tasklist").args(["/fo", "csv", "/nh", "/fi", &format!("pid eq {pid}")]).output().unwrap();
        println!("its wsl.exe on Windows: {}", String::from_utf8_lossy(&out.stdout).trim());
    }
    let _ = wsl_sh("test", &distro, r#"rm -rf "$1""#, &[&folder]);
}
