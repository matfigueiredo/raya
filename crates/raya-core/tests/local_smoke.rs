//! End-to-end check of a project on this Linux machine (the Linux app's "Local" projects).
//! Needs only `git` and `sh`, so it runs with the normal tests on Linux (CI included).
#![cfg(unix)]

use raya_core::exec;
use raya_core::git;
use raya_core::model::{Agent, AppState, Location, Project};
use raya_core::tasks::{self, NewTask};

#[test]
fn local_task_roundtrip() {
    // A throwaway home, so the test never touches the real ~/raya or ~/.raya.
    let home = std::env::temp_dir().join(format!("raya-local-smoke-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let home = home.to_string_lossy().to_string();
    std::env::set_var("HOME", &home);

    let repo = format!("{home}/shop");
    let setup = Location::Local { path: home.clone() };
    exec::sh(
        &setup,
        r#"mkdir -p "$1" && cd "$1" && git init -q -b main && echo hi > a.txt && echo SECRET=1 > .env && printf '.env\n' > .gitignore && git add a.txt .gitignore && git -c user.email=t@t -c user.name=t commit -qm init"#,
        &[&repo],
    )
    .unwrap();

    let loc = exec::location_from_picked(&format!("{repo}/"));
    assert_eq!(loc, Location::Local { path: repo.clone() });
    let info = git::repo_info(&loc).unwrap();
    assert_eq!(info.toplevel, repo);
    let project = Project { id: "p".into(), name: "shop".into(), location: loc.clone(), base_branch: info.branch, git: true };

    let input = NewTask {
        project_id: "p".into(),
        prompt: "Fazer um teste com aspas 'simples' e $dólar".into(),
        agent: Agent::Claude,
        branch: None,
        existing_branch: false,
        install_deps: false,
    };
    let task = tasks::create_task(&AppState::default(), &project, &input).unwrap();
    assert_eq!(task.worktree, format!("{home}/raya/shop/fazer-um-teste-com-aspas-simples-e-dolar"));
    assert_eq!(task.branch, "raya/fazer-um-teste-com-aspas-simples-e-dolar");

    // .env was copied, and an edit shows up as a change.
    let wt = loc.with_path(task.worktree.clone());
    assert_eq!(std::fs::read_to_string(format!("{}/.env", task.worktree)).unwrap().trim(), "SECRET=1");
    exec::sh(&wt, r#"cd "$1" && echo bye >> a.txt && echo new > b.txt"#, &[&task.worktree]).unwrap();
    let changes = git::changes(&wt, &project.base_branch).unwrap();
    assert!(changes.iter().any(|c| c.path == "a.txt" && c.added == Some(1)));
    assert!(changes.iter().any(|c| c.path == "b.txt" && c.kind == "new"));

    // The terminal runs a POSIX shell in the worktree; the prompt travels in the environment.
    let launch = tasks::task_launch(&project, &task, false, false).unwrap();
    assert_eq!(launch.cwd.as_deref(), Some(task.worktree.as_str()));
    assert_eq!(launch.args[0], "-lic");
    let script = launch.args.last().unwrap();
    assert!(script.contains(&format!("--session-id {}", task.id)), "{script}");
    assert!(!script.contains("dólar"));
    assert!(launch.env.iter().any(|(k, v)| k == "RAYA_PROMPT" && v.contains("$dólar")));

    // Claude Code's hooks write the status where the app reads it.
    let status = tasks::status_file(&loc, &task.id).unwrap();
    assert_eq!(status, format!("{home}/.raya/status/{}", task.id));
    let settings = std::fs::read_to_string(format!("{home}/.raya/settings/{}.json", task.id)).unwrap();
    assert!(settings.contains(&format!("printf working > '{status}'")));

    // Links: the `raya` command is installed and runs (outside a Raya terminal it says so).
    raya_core::links::prepare(&loc, &task.id).unwrap();
    let out = std::process::Command::new(format!("{home}/.raya/bin/raya")).arg("list").env_remove("RAYA_TASK_ID").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("only works inside"));

    // A plain shell opens in the folder with the task's port.
    let shell = tasks::shell_launch(&loc, &task.worktree, Some(&task));
    assert_eq!(shell.cwd.as_deref(), Some(task.worktree.as_str()));
    assert!(shell.env.iter().any(|(k, v)| k == "PORT" && v == &task.port.to_string()));

    tasks::remove_task(&project, &task).unwrap();
    assert!(!std::path::Path::new(&task.worktree).exists());
    let _ = std::fs::remove_dir_all(&home);
}
