//! A project folder that groups repositories (front/, back/…) without git of its own: they are
//! found, a task gets a copy of each on one branch, and deleting it leaves nothing behind.
//! Needs only `git`, so it runs with the normal tests on Windows and Linux.

use raya_core::exec;
use raya_core::git;
use raya_core::helper::Cancel;
use raya_core::model::{Agent, AppState, Location, Project, SubRepo};
use raya_core::tasks::{self, NewTask};
use std::path::Path;

fn at(path: &Path) -> Location {
    let path = path.to_string_lossy().to_string();
    if cfg!(windows) {
        Location::Windows { path }
    } else {
        Location::Local { path }
    }
}

fn git(loc: &Location, args: &[&str]) {
    let mut all = vec!["-c", "user.email=t@example.com", "-c", "user.name=t"];
    all.extend_from_slice(args);
    exec::run(loc, "git", &all).unwrap();
}

/// A repository with one commit, on `branch`.
fn repo(dir: &Path, branch: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let loc = at(dir);
    git(&loc, &["init", "-q", "-b", branch]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&loc, &["add", "."]);
    git(&loc, &["commit", "-qm", "start"]);
}

#[test]
fn a_folder_of_repositories() {
    // A throwaway home, so the test never touches the real ~/raya.
    let home = std::env::temp_dir().join(format!("raya-multi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    std::env::set_var("HOME", &home);
    std::env::set_var("USERPROFILE", &home);

    let folder = home.join("daily-report");
    repo(&folder.join("front"), "main");
    repo(&folder.join("back"), "dev");
    std::fs::create_dir_all(folder.join("docs")).unwrap(); // a plain folder: not a repository
    std::fs::create_dir_all(folder.join("empty")).unwrap();
    git(&at(&folder.join("empty")), &["init", "-q"]); // no commit yet: left out
    std::fs::write(folder.join("CLAUDE.md"), "rules\n").unwrap();
    let loc = at(&folder);

    // Found one level down, sorted, each with its own base branch.
    let repos = git::sub_repos(&loc).unwrap();
    assert_eq!(
        repos,
        vec![SubRepo { dir: "back".into(), base_branch: "dev".into() }, SubRepo { dir: "front".into(), base_branch: "main".into() }]
    );
    let project = Project {
        id: "p".into(),
        name: "daily-report".into(),
        location: loc.clone(),
        base_branch: String::new(),
        git: false,
        board: Default::default(),
        repos,
    };
    assert!(project.is_multi());

    let input = NewTask {
        project_id: "p".into(),
        prompt: "Relatório em PDF".into(),
        agent: Agent::Shell,
        branch: None,
        existing_branch: false,
        install_deps: false,
        draft: false,
        in_project: false,
        after: None,
    };
    let task = tasks::create_task(&AppState::default(), &project, &input).unwrap();
    let sep = if cfg!(windows) { "\\" } else { "/" };
    let expected = ["raya", "daily-report", "relatorio-pdf", "daily-report"].join(sep);
    assert!(task.worktree.ends_with(&expected), "{}", task.worktree);
    assert_eq!(task.branch, "raya/relatorio-pdf");
    let dirs: Vec<(&str, &str)> = task.repos.iter().map(|r| (r.dir.as_str(), r.base_branch.as_str())).collect();
    assert_eq!(dirs, vec![("back", "dev"), ("front", "main")]);
    assert!(!task.in_project);
    // A copy of each repository on the task's branch, plus the loose files at the top.
    let wt = Path::new(&task.worktree);
    assert!(wt.join("front").join("a.txt").is_file() && wt.join("back").join("a.txt").is_file());
    assert!(wt.join("CLAUDE.md").is_file());
    assert!(!wt.join("docs").exists());
    for r in tasks::task_repos(&project, &task) {
        assert_eq!(git::current_branch(&r.wt).unwrap(), "raya/relatorio-pdf");
    }

    // Changes and commits are counted per repository, against each one's own base.
    std::fs::write(wt.join("front").join("a.txt"), "one\ntwo\n").unwrap();
    let front = tasks::task_repos(&project, &task).into_iter().find(|r| r.dir == "front").unwrap();
    assert_eq!(front.base, "main");
    let changes = git::changes(&front.wt, &front.base, &Cancel::default()).unwrap();
    assert!(changes.iter().any(|c| c.path == "a.txt" && c.added == Some(1)));
    git(&front.wt, &["commit", "-qam", "two"]);
    assert_eq!(git::ahead(&front.wt, &front.base).unwrap(), 1);
    let diff = git::diff_many(&loc, &[("front".into(), front.wt.path().into(), front.base.clone())], &Cancel::default()).unwrap();
    assert!(diff.contains("a/front/a.txt") && diff.contains("b/front/a.txt"), "{diff}");
    let back = tasks::task_repos(&project, &task).into_iter().find(|r| r.dir == "back").unwrap();
    assert_eq!((back.base.as_str(), git::ahead(&back.wt, &back.base).unwrap()), ("dev", 0));

    // The same name again gets -2; a branch the user names must be free in every repository.
    let mut state = AppState::default();
    state.tasks.push(task.clone());
    let again = tasks::create_task(&state, &project, &input).unwrap();
    assert_eq!(again.branch, "raya/relatorio-pdf-2");
    let taken = NewTask { branch: Some("raya/relatorio-pdf".into()), ..input.clone() };
    assert!(tasks::create_task(&state, &project, &taken).is_err());

    // Right in the project folder: no copy, every repository as it is.
    let here = tasks::create_task(&state, &project, &NewTask { in_project: true, ..input.clone() }).unwrap();
    assert!(here.in_project && here.repos.is_empty() && here.branch.is_empty());
    assert_eq!(here.worktree, project.location.path());
    assert_eq!(tasks::task_repos(&project, &here).len(), 2);
    tasks::remove_task(&project, &here).unwrap();
    assert!(folder.join("front").join("a.txt").is_file());

    // The tasks keep their own list: even if the project's changed (a repository renamed, the
    // folder read as empty), each one still finds its copies, and deleting one is possible.
    let emptied = Project { repos: vec![], ..project.clone() };
    assert_eq!(tasks::task_repos(&emptied, &task).len(), 2);
    std::fs::rename(folder.join("back"), folder.join("back-old")).unwrap();
    tasks::remove_task(&emptied, &again).unwrap();
    assert!(!Path::new(&again.worktree).exists(), "{}", again.worktree);
    std::fs::rename(folder.join("back-old"), folder.join("back")).unwrap();
    exec::run(&at(&folder.join("back")), "git", &["worktree", "prune"]).unwrap();

    // Deleting a copy takes every worktree and the task's folder; the project stays as it was.
    for t in [&task] {
        tasks::remove_task(&project, t).unwrap();
        assert!(!Path::new(&t.worktree).exists(), "{}", t.worktree);
    }
    assert!(!wt.parent().unwrap().exists());
    assert!(folder.join("CLAUDE.md").is_file() && folder.join("back").join("a.txt").is_file());
    let _ = std::fs::remove_dir_all(&home);
}
