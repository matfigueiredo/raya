//! Deals from end to end on a real repository: a test seen red then green, merges that keep it,
//! one that breaks it, and who did it. The project's "test runner" is a small sh script.
#![cfg(unix)]

use raya_core::deals::{self, Check, Deal, Proof, Saw, State};
use raya_core::{Location, Project, Task};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Runs `test_<name>` of tests.sh; says "FAILED <name>" when it does not hold.
const RUNNER: &str = "#!/bin/sh\n. ./tests.sh\nif \"test_$1\"; then echo \"1 passed\"; else echo \"FAILED test_$1: expected 100, got $(cat total)\"; exit 1; fi\n";
const TEST: &str = "test_expired() {\n  [ \"$(cat total)\" = 100 ]\n}\n";

fn merge(repo: &Path, branch: &str, files: &[(&str, &str)]) {
    git(repo, &["checkout", "-q", "-b", branch]);
    for (name, text) in files {
        std::fs::write(repo.join(name), text).unwrap();
    }
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-qm", branch]);
    git(repo, &["checkout", "-q", "main"]);
    git(repo, &["merge", "-q", "--no-ff", "--no-edit", branch]);
}

fn task(id: &str, title: &str, branch: &str) -> Task {
    serde_json::from_value(serde_json::json!({ "id": id, "project_id": "shop", "title": title, "branch": branch, "worktree": "", "agent": "claude", "port": 0, "install_deps": false, "created_at": 0 })).unwrap()
}

#[test]
fn a_merge_that_breaks_something_agreed_is_named() {
    let root = std::env::temp_dir().join(format!("raya-deals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let repo = root.join("shop");
    std::fs::create_dir_all(&repo).unwrap();
    // Raya's own copy goes in this home, and no rc file of the machine takes part.
    std::env::set_var("HOME", &root);
    let loc = Location::Local { path: repo.to_string_lossy().into() };
    let project: Project = serde_json::from_value(serde_json::json!({ "id": "shop", "name": "shop", "location": loc, "base_branch": "main" })).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("run.sh"), RUNNER).unwrap();
    std::fs::write(repo.join("total"), "90").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "first"]);
    let since = git(&repo, &["rev-parse", "HEAD"]);

    // The agent's side: the test first, then the behaviour. Raya runs it both times.
    let p = Proof { run: "sh run.sh".into(), args: vec!["expired".into()], name: "test_expired".into(), file: "tests.sh".into(), ..Default::default() };
    let limit = Duration::from_secs(20);
    let mut deal = Deal { id: "d".into(), project_id: "shop".into(), text: "Cupom vencido não desconta".into(), task_id: "coupon".into(), since: since.clone(), ..Default::default() };
    assert!(matches!(deals::run_test(&loc, &p, limit), Saw::NotRun(_)), "no test yet: that is not red");
    std::fs::write(repo.join("tests.sh"), TEST).unwrap();
    deal.record(&p, deals::test_in(&loc, &p).unwrap(), deals::run_test(&loc, &p, limit));
    assert!(deal.proof.as_ref().unwrap().red_said.contains("got 90"));
    std::fs::write(repo.join("total"), "100").unwrap();
    deal.record(&p, deals::test_in(&loc, &p).unwrap(), deals::run_test(&loc, &p, limit));
    assert!(deal.proven());
    // An argument is never read by the shell.
    deals::run_test(&loc, &Proof { args: vec!["$(touch hacked); touch hacked".into()], ..p.clone() }, limit);
    assert!(!repo.join("hacked").exists());
    let slow = Proof { run: "sleep 30; echo".into(), ..p.clone() };
    assert!(matches!(deals::run_test(&loc, &slow, Duration::from_secs(1)), Saw::NotRun(_)));

    // It arrives.
    let tasks = [task("coupon", "Cupom", "coupon"), task("ship", "Frete grátis", "ship"), task("docs", "Textos", "docs")];
    git(&repo, &["checkout", "-q", "--", "."]);
    std::fs::remove_file(repo.join("tests.sh")).unwrap();
    merge(&repo, "coupon", &[("tests.sh", TEST), ("total", "100")]);
    let tip = || git(&repo, &["rev-parse", "main"]);
    let mut list = vec![deal];
    let arrived = deals::arrived(&loc, "main", &tip(), &list, &tasks);
    assert!(arrived.contains("d"));
    list[0].landed = true;
    let alone = list[0].clone();
    deals::check(&project, &tip(), &mut list, &tasks, false).unwrap();
    assert_eq!(list[0].check, Check::Holds);

    // Two tasks arrive at once, while the user has something open in the folder.
    merge(&repo, "docs", &[("readme", "hi")]);
    merge(&repo, "ship", &[("total", "80")]);
    merge(&repo, "later", &[("more", "x")]);
    std::fs::write(repo.join("total"), "being edited").unwrap();
    deals::check(&project, &tip(), &mut list, &tasks, false).unwrap();
    let broke = list[0].broke.clone().unwrap();
    assert_eq!((list[0].state(), broke.task.as_str(), broke.task_id.as_deref()), (State::Broken, "Frete grátis", Some("ship")));
    assert!(list[0].said.contains("got 80"));
    assert_eq!(std::fs::read_to_string(repo.join("total")).unwrap(), "being edited");
    let said = deals::fix_message(&list[0], "main");
    assert!(said.contains("Your change broke") && said.contains("sh run.sh expired") && said.contains("got 80"));

    // The same, for one that had not been checked before the others arrived.
    let mut late = vec![alone];
    deals::check(&project, &tip(), &mut late, &tasks, false).unwrap();
    assert_eq!((late[0].state(), late[0].broke.as_ref().unwrap().task.as_str()), (State::Broken, "Frete grátis"));

    // Fixed, then the test is loosened: that asks for a new proof.
    git(&repo, &["checkout", "-q", "--", "."]);
    merge(&repo, "fix", &[("total", "100")]);
    deals::check(&project, &tip(), &mut list, &tasks, false).unwrap();
    assert_eq!((list[0].state(), &list[0].broke), (State::Holds, &None));
    merge(&repo, "loose", &[("tests.sh", "test_expired() {\n  true\n}\n")]);
    deals::check(&project, &tip(), &mut list, &tasks, false).unwrap();
    assert_eq!(list[0].state(), State::Changed);

    // The project leaves Raya: nothing of the copy stays.
    assert!(root.join(".raya/check/shop/shop/run.sh").exists());
    deals::drop_copy(&project);
    assert!(!root.join(".raya/check/shop").exists());
    assert_eq!(git(&repo, &["worktree", "list"]).lines().count(), 1);
    let _ = std::fs::remove_dir_all(&root);
}
