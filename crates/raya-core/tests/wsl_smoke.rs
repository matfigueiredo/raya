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
    let project = Project { id: "p".into(), name: "raya-smoke-repo".into(), location: loc.clone(), base_branch: info.branch };

    let input = NewTask {
        project_id: "p".into(),
        prompt: "Fazer um teste com aspas 'simples' e $dólar".into(),
        agent: Agent::Claude,
        branch: None,
        install_deps: false,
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

    let launch = tasks::task_launch(&project, &task, false).unwrap();
    println!("launch: {} {:?}", launch.program, launch.args);
    let status = tasks::status_file(&loc, &task.id).unwrap();
    println!("status file: {status}");

    tasks::remove_task(&project, &task).unwrap();
    assert!(exec::run(&loc, "test", &["-d", &task.worktree]).is_err());
    wsl_sh(&distro, r#"rm -rf "$1""#, &[&repo]).unwrap();
}
