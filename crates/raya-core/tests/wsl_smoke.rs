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
        &distro,
        r#"rm -rf "$1" "$HOME/raya/raya-smoke-repo" && mkdir -p "$1" && cd "$1" && git init -q -b main && git config user.email t@t && git config user.name t && echo hi > a.txt && echo SECRET=1 > .env && printf '.env\n' > .gitignore && git add a.txt .gitignore && git commit -qm init"#,
        &[&repo],
    )
    .unwrap();

    let loc = Location::Wsl { distro: distro.clone(), path: repo.clone() };
    let info = git::repo_info(&loc).unwrap();
    assert_eq!(info.toplevel, repo);
    let project = Project { id: "p".into(), name: "raya-smoke-repo".into(), location: loc.clone(), base_branch: info.branch, git: true, board: Default::default() };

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
    wsl_sh(&distro, r#"cd "$1" && echo bye >> a.txt && echo new > b.txt"#, &[&task.worktree]).unwrap();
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
    wsl_sh(&distro, r#"rm -rf "$1""#, &[&again.worktree]).unwrap();
    tasks::remove_task(&project, &again).unwrap();
    wsl_sh(&distro, r#"rm -rf "$1""#, &[&repo]).unwrap();
}

#[test]
#[ignore]
fn wsl_plain_folder_and_init() {
    let distro = exec::wsl_distros().into_iter().next().expect("no WSL distro");
    let home = exec::wsl_home(&distro).unwrap();
    let dir = format!("{home}/raya-smoke-plain");
    wsl_sh(&distro, r#"rm -rf "$1" && mkdir -p "$1" && echo hi > "$1/a.txt""#, &[&dir]).unwrap();
    let loc = Location::Wsl { distro: distro.clone(), path: dir.clone() };
    assert!(git::repo_info(&loc).is_err(), "should not be a repo yet");

    // Plain mode: a task works in the folder itself and removing it touches nothing.
    let project = Project { id: "p".into(), name: "plain".into(), location: loc.clone(), base_branch: String::new(), git: false, board: Default::default() };
    let input = NewTask { project_id: "p".into(), prompt: "tarefa".into(), agent: Agent::Shell, branch: None, existing_branch: false, install_deps: false, draft: false, in_project: false, after: None };
    let task = tasks::create_task(&AppState::default(), &project, &input).unwrap();
    assert_eq!(task.worktree, dir);
    tasks::remove_task(&project, &task).unwrap();
    assert_eq!(exec::run(&loc, "cat", &["a.txt"]).unwrap(), "hi");

    // Init mode: becomes a repo with one commit.
    git::init_repo(&loc).unwrap();
    let info = git::repo_info(&loc).unwrap();
    println!("branch after init: {}", info.branch);
    wsl_sh(&distro, r#"rm -rf "$1""#, &[&dir]).unwrap();
}
