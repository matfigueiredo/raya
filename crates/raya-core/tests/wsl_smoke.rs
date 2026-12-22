//! End-to-end check of the WSL bridge on a real machine. Run with:
//! `cargo test -p raya-core --test wsl_smoke -- --ignored --nocapture`

use raya_core::exec::{self, wsl_sh};
use raya_core::git;
use raya_core::model::{Agent, AppState, Location, Project};
use raya_core::tasks::{self, NewTask};

#[test]
#[ignore]
fn wsl_task_roundtrip() {
    let distro = exec::wsl_distros().into_iter().next().expect("no WSL distro");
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
    let changes = git::changes(&wt, &project.base_branch).unwrap();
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
    let distro = exec::wsl_distros().into_iter().next().expect("no WSL distro");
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
    let distro = exec::wsl_distros().into_iter().next().expect("no WSL distro");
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
    assert!(git::changes(&back.wt, &back.base).unwrap().iter().any(|c| c.path == "a.txt" && c.added == Some(1)));
    // All repositories at once, in one shell: the same answer, marked with each repository.
    wsl_sh("test", &distro, r#"cd "$1/front" && echo new > b.txt"#, &[&task.worktree]).unwrap();
    let repos: Vec<(String, String, String)> = tasks::task_repos(&project, &task).into_iter().map(|r| (r.dir, r.wt.path().to_string(), r.base)).collect();
    let all = git::changes_many(&loc, &repos);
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
    let distro = exec::wsl_distros().into_iter().next().expect("no WSL distro");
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
