//! End-to-end check of a project on this Linux machine (the Linux app's "Local" projects).
//! Needs only `git` and `sh`, so it runs with the normal tests on Linux (CI included).
#![cfg(unix)]

use raya_core::exec;
use raya_core::git;
use raya_core::model::{Agent, AppState, Location, Project};
use raya_core::store::Store;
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
    let project = Project { id: "p".into(), name: "shop".into(), location: loc.clone(), base_branch: info.branch, git: true, board: Default::default(), repos: vec![] };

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
    // The worktree carries the project's own folder name; the folder around it, the task's.
    assert_eq!(task.worktree, format!("{home}/raya/shop/fazer-teste-aspas-simples/shop"));
    assert_eq!(task.branch, "raya/fazer-teste-aspas-simples");

    // .env was copied, and an edit shows up as a change.
    let wt = loc.with_path(task.worktree.clone());
    assert_eq!(std::fs::read_to_string(format!("{}/.env", task.worktree)).unwrap().trim(), "SECRET=1");
    exec::sh(&wt, r#"cd "$1" && echo bye >> a.txt && echo new > b.txt"#, &[&task.worktree]).unwrap();
    let changes = git::changes(&wt, &project.base_branch, &raya_core::helper::Cancel::default()).unwrap();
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

    // Once the agent is gone (here: not installed) only a shell is left, and Raya knows it.
    assert!(!tasks::agent_ended(&loc, &task.id));
    let run = std::process::Command::new("bash")
        .args(&launch.args)
        .envs(launch.env.iter().cloned())
        .env("PATH", "/usr/bin:/bin")
        .env("SHELL", "/bin/true")
        .current_dir(&task.worktree)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(tasks::agent_ended(&loc, &task.id), "{}", String::from_utf8_lossy(&run.stderr));
    tasks::task_launch(&project, &task, false, false).unwrap();
    assert!(!tasks::agent_ended(&loc, &task.id));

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
    // Docker Compose would name the worktree's project like the main folder's: each task gets its own.
    assert!(shell.env.iter().any(|(k, v)| k == "COMPOSE_PROJECT_NAME" && v == "shop-fazer-teste-aspas-simples"));

    // No opening message: the agent just opens; the task is named after a free branch.
    let mut state = AppState::default();
    let mut blank = NewTask { prompt: "  ".into(), ..input.clone() };
    let first = tasks::create_task(&state, &project, &blank).unwrap();
    assert_eq!((first.title.as_str(), first.branch.as_str()), ("tarefa", "raya/tarefa"));
    let launch = tasks::task_launch(&project, &first, false, false).unwrap();
    assert!(!launch.env.iter().any(|(k, _)| k == "RAYA_PROMPT"));
    assert!(!launch.args.last().unwrap().contains("$p"));
    state.tasks.push(first.clone());
    let second = tasks::create_task(&state, &project, &blank).unwrap();
    assert_eq!((second.title.as_str(), second.branch.as_str()), ("tarefa-2", "raya/tarefa-2"));
    blank.branch = Some("feat/login".into());
    let named = tasks::create_task(&state, &project, &blank).unwrap();
    assert_eq!(named.title, "feat/login");
    assert!(named.worktree.ends_with("/raya/shop/feat-login/shop"));
    for t in [&first, &second, &named] {
        tasks::remove_task(&project, t).unwrap();
    }
    // Removing a task takes its folder away too, not only the worktree inside it.
    assert!(!std::path::Path::new(&format!("{home}/raya/shop/feat-login")).exists());

    // Right in the project folder: no worktree, no new branch, and deleting the task touches nothing.
    let here = tasks::create_task(&state, &project, &NewTask { in_project: true, install_deps: true, ..input.clone() }).unwrap();
    assert_eq!((here.worktree.as_str(), here.branch.as_str(), here.in_project, here.install_deps), (repo.as_str(), "main", true, false));
    assert!(!git::branch_exists(&loc, "raya/fazer-teste-aspas-simples-2"));
    let shell = tasks::shell_launch(&loc, &here.worktree, Some(&here));
    assert!(!shell.env.iter().any(|(k, _)| k == "COMPOSE_PROJECT_NAME"));
    tasks::remove_task(&project, &here).unwrap();
    assert!(std::path::Path::new(&format!("{repo}/a.txt")).exists());

    // Ideas (backlog cards): nothing on disk until they start.
    let idea_input = NewTask { prompt: "Página de preços\ncom três planos".into(), draft: true, ..input.clone() };
    let idea = tasks::create_draft(&project, &idea_input);
    assert_eq!((idea.port, idea.worktree.as_str(), idea.branch.as_str(), idea.column.as_str()), (0, "", "", "backlog"));
    assert!(!std::path::Path::new(&format!("{home}/raya/shop/pagina-precos")).exists());
    assert!(!git::branch_exists(&loc, "raya/pagina-precos"));
    let mut state = AppState { projects: vec![project.clone()], tasks: vec![idea.clone()], ..Default::default() };
    let start = NewTask { draft: false, ..idea_input.clone() };
    let started = tasks::start_draft(&state, &project, &idea, &start).unwrap();
    assert_eq!((started.id.as_str(), started.title.as_str(), started.created_at), (idea.id.as_str(), "Página de preços", idea.created_at));
    assert!(started.draft.is_none());
    assert_eq!(started.column, "progress");
    assert_eq!(started.branch, "raya/pagina-precos");
    assert!(std::path::Path::new(&started.worktree).is_dir());
    assert!(git::branch_exists(&loc, "raya/pagina-precos"));
    assert!(started.port >= 3100);
    let launch = tasks::task_launch(&project, &started, false, false).unwrap();
    assert!(launch.env.iter().any(|(k, v)| k == "RAYA_PROMPT" && v.contains("três planos")));
    let status_file = format!("{home}/.raya/status/{}", started.id);
    assert!(launch.env.iter().any(|(k, v)| k == "RAYA_STATUS_FILE" && *v == status_file));
    assert!(tasks::start_draft(&state, &project, &started, &start).is_err(), "only once");
    state.tasks = vec![started.clone()];

    // An idea saved with its own branch starts on it.
    let feat = tasks::create_draft(&project, &NewTask { prompt: String::new(), branch: Some("feat/x".into()), draft: true, ..input.clone() });
    assert_eq!(feat.title, "feat/x");
    let feat_started = tasks::start_draft(&state, &project, &feat, &NewTask { prompt: String::new(), branch: Some("feat/x".into()), ..input.clone() }).unwrap();
    assert_eq!(feat_started.branch, "feat/x");
    assert_eq!(feat_started.title, "feat/x");
    assert!(feat_started.worktree.ends_with("/raya/shop/feat-x/shop"));
    // Codex reports its turns into the status file too, and rings for approvals.
    let codex = raya_core::Task { agent: Agent::Codex, ..feat_started.clone() };
    let script = tasks::task_launch(&project, &codex, false, false).unwrap().args.last().unwrap().clone();
    assert!(script.contains("printf done > \"$RAYA_STATUS_FILE\"") && script.contains("approval-requested"), "{script}");

    // The board and the cards' places survive a save and a load.
    let store_dir = format!("{home}/data");
    let store = Store::new(std::path::Path::new(&store_dir));
    state.tasks.push(feat_started.clone());
    state.tasks[0].pinned = true;
    store.save(&state).unwrap();
    let loaded = store.load();
    assert_eq!(loaded.projects[0].board, project.board);
    assert_eq!(loaded.tasks[0].column, "progress");
    assert!(loaded.tasks[0].pinned);
    assert_eq!(loaded.tasks[0].column_since, started.column_since);
    for t in [&started, &feat_started] {
        tasks::remove_task(&project, t).unwrap();
    }

    tasks::remove_task(&project, &task).unwrap();
    assert!(!std::path::Path::new(&task.worktree).exists());
    let _ = std::fs::remove_dir_all(&home);
}
