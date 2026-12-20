//! Git through the user's own `git` (Windows git for Windows projects, Linux git inside WSL
//! and on Linux).

use crate::exec::{folder_exists, run, run_env};
use crate::model::Location;
use anyhow::{anyhow, Result};
use serde::Serialize;

pub struct RepoInfo {
    pub toplevel: String,
    pub branch: String,
}

pub fn repo_info(loc: &Location) -> Result<RepoInfo> {
    let toplevel = run(loc, "git", &["rev-parse", "--show-toplevel"])
        .map_err(|_| anyhow!("esta pasta não é um repositório git"))?;
    let branch = run(loc, "git", &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|_| "main".into());
    // Windows git prints forward slashes; keep the Windows style for Windows projects.
    let toplevel = match loc {
        Location::Windows { .. } => toplevel.replace('/', "\\"),
        Location::Wsl { .. } | Location::Local { .. } => toplevel,
    };
    Ok(RepoInfo { toplevel, branch })
}

/// The branch checked out in a folder right now.
pub fn current_branch(loc: &Location) -> Result<String> {
    let b = run(loc, "git", &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let b = b.trim().to_string();
    if b.is_empty() || b == "HEAD" {
        return Err(anyhow!("a pasta do projeto não está em nenhuma branch agora (HEAD solto). Faça checkout de uma branch e tente de novo"));
    }
    Ok(b)
}

/// Turns a plain folder into a git repository with everything in it as the first commit.
pub fn init_repo(loc: &Location) -> Result<()> {
    run(loc, "git", &["init", "-q"])?;
    run(loc, "git", &["add", "-A"])?;
    run(loc, "git", &["commit", "-q", "--allow-empty", "-m", "Initial commit (Raya)"]).map_err(|e| {
        anyhow!("o repositório foi criado, mas o primeiro commit falhou. Configure git user.name e user.email e tente de novo. ({e})")
    })?;
    Ok(())
}

pub fn worktree_add(repo: &Location, branch: &str, worktree: &str, base: &str) -> Result<()> {
    run(repo, "git", &["worktree", "add", "-b", branch, worktree, base])?;
    Ok(())
}

pub fn worktree_remove(repo: &Location, worktree: &str) -> Result<()> {
    run(repo, "git", &["worktree", "remove", "--force", worktree])?;
    let _ = run(repo, "git", &["worktree", "prune"]);
    Ok(())
}

/// A worktree on a branch that already exists. Git refuses when that branch is checked out
/// somewhere else (often the main folder).
pub fn worktree_checkout(repo: &Location, branch: &str, worktree: &str) -> Result<()> {
    run(repo, "git", &["worktree", "add", worktree, branch]).map_err(|e| {
        if e.to_string().contains("already") {
            anyhow!("a branch {branch} já está aberta em outra pasta (talvez a principal). Troque a pasta principal de branch ou crie uma branch nova")
        } else {
            e
        }
    })?;
    Ok(())
}

/// Local branches, most recently used first.
pub fn branches(repo: &Location) -> Result<Vec<String>> {
    let out = run(repo, "git", &["branch", "--sort=-committerdate", "--format=%(refname:short)"])?;
    Ok(out.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
}

pub fn branch_exists(repo: &Location, branch: &str) -> bool {
    run(repo, "git", &["rev-parse", "--verify", "-q", &format!("refs/heads/{branch}")]).is_ok()
}

pub fn worktree_prune(repo: &Location) {
    let _ = run(repo, "git", &["worktree", "prune"]);
}

/// False for a repository that has no commit yet (`git init` and nothing else).
pub fn has_commits(loc: &Location) -> bool {
    run(loc, "git", &["rev-parse", "--verify", "-q", "HEAD"]).is_ok()
}

#[derive(Debug, Clone, Serialize)]
pub struct FileChange {
    pub path: String,
    pub added: Option<u32>,
    pub removed: Option<u32>,
    /// "changed", "new" (untracked) or "binary".
    pub kind: String,
}

/// A task's folder must still exist and be a git checkout; otherwise git would run somewhere
/// else (WSL falls back to the home folder) and answer with something meaningless.
fn ensure_worktree(wt: &Location) -> Result<()> {
    let path = wt.path();
    if !folder_exists(wt) {
        return Err(anyhow!("a pasta desta tarefa não existe mais ({path}). Apague a tarefa para tirá-la da lista"));
    }
    run(wt, "git", &["rev-parse", "--is-inside-work-tree"])
        .map_err(|_| anyhow!("a pasta desta tarefa não é mais um repositório git ({path})"))?;
    Ok(())
}

fn merge_base(wt: &Location, base: &str) -> String {
    run(wt, "git", &["merge-base", base, "HEAD"]).unwrap_or_else(|_| base.to_string())
}

/// Everything the task changed compared with where it started: commits plus uncommitted work.
pub fn changes(wt: &Location, base: &str) -> Result<Vec<FileChange>> {
    ensure_worktree(wt)?;
    let mb = merge_base(wt, base);
    let mut files = Vec::new();
    for line in run(wt, "git", &["diff", "--numstat", &mb])?.lines() {
        let mut parts = line.splitn(3, '\t');
        let (a, r, p) = (parts.next(), parts.next(), parts.next());
        if let (Some(a), Some(r), Some(p)) = (a, r, p) {
            let binary = a == "-";
            files.push(FileChange {
                path: p.to_string(),
                added: a.parse().ok(),
                removed: r.parse().ok(),
                kind: if binary { "binary".into() } else { "changed".into() },
            });
        }
    }
    for line in run(wt, "git", &["status", "--porcelain=v1", "-uall"])?.lines() {
        if let Some(p) = line.strip_prefix("?? ") {
            files.push(FileChange { path: p.trim_matches('"').to_string(), added: None, removed: None, kind: "new".into() });
        }
    }
    Ok(files)
}

pub fn diff(wt: &Location, base: &str) -> Result<String> {
    ensure_worktree(wt)?;
    let mb = merge_base(wt, base);
    let mut text = run(wt, "git", &["diff", "--no-color", &mb])?;
    const LIMIT: usize = 400_000;
    if text.len() > LIMIT {
        let mut cut = LIMIT;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push_str("\n\n… diff cortado: grande demais para mostrar aqui.\n");
    }
    Ok(text)
}

pub fn is_dirty(loc: &Location) -> Result<bool> {
    Ok(!run(loc, "git", &["status", "--porcelain"])?.trim().is_empty())
}

/// Merges the task branch into the base branch in the main checkout.
pub fn merge_into_base(repo: &Location, wt: &Location, base: &str, branch: &str) -> Result<String> {
    ensure_worktree(wt)?;
    if is_dirty(wt)? {
        return Err(anyhow!(
            "a tarefa tem mudanças sem commit. Peça ao agente para fazer o commit (ou faça você) e tente de novo"
        ));
    }
    let current = run(repo, "git", &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if current != base {
        return Err(anyhow!("a pasta principal está na branch {current}; troque para {base} antes de juntar"));
    }
    if is_dirty(repo)? {
        return Err(anyhow!("a pasta principal tem mudanças sem commit; resolva antes de juntar"));
    }
    run(repo, "git", &["merge", "--no-edit", branch]).map_err(|e| {
        // Never leave the main folder in the middle of a merge, with conflict markers in the files.
        let _ = run(repo, "git", &["merge", "--abort"]);
        anyhow!("não deu para juntar (provável conflito) e a pasta principal ficou como estava. Traga a {base} para a branch da tarefa, resolva lá e tente de novo. ({e})")
    })
}

/// For each branch: (commits of its own the base lacks, commits of the base it lacks). One git
/// run per branch on Windows; one shell for all of them on Linux and WSL (a single
/// `wsl.exe`). A branch that cannot be read is left out.
pub fn behind(repo: &Location, base: &str, branches: &[String]) -> std::collections::HashMap<String, (u32, u32)> {
    let mut out = std::collections::HashMap::new();
    if branches.is_empty() {
        return out;
    }
    match repo {
        Location::Windows { .. } => {
            for b in branches {
                if let Some(n) = run(repo, "git", &["rev-list", "--left-right", "--count", &format!("{b}...{base}")]).ok().and_then(|n| two(&n)) {
                    out.insert(b.clone(), n);
                }
            }
        }
        Location::Wsl { .. } | Location::Local { .. } => {
            let script = r#"base=$1; shift; for b in "$@"; do n=$(git rev-list --left-right --count "$b...$base" 2>/dev/null) && printf '%s\t%s\n' "$n" "$b"; done; true"#;
            let mut args = vec!["-c", script, "raya", base];
            args.extend(branches.iter().map(String::as_str));
            if let Ok(text) = run(repo, "sh", &args) {
                for line in text.lines() {
                    if let Some((n, b)) = line.rsplit_once('\t') {
                        if let Some(n) = two(n) {
                            out.insert(b.to_string(), n);
                        }
                    }
                }
            }
        }
    }
    out
}

/// "3\t5" (or "3 5") → (3, 5).
fn two(text: &str) -> Option<(u32, u32)> {
    let mut it = text.split_whitespace().map(|n| n.parse::<u32>());
    match (it.next(), it.next()) {
        (Some(Ok(a)), Some(Ok(b))) => Some((a, b)),
        _ => None,
    }
}

/// Whether commit `a` is already contained in `b`.
pub fn is_ancestor(repo: &Location, a: &str, b: &str) -> bool {
    run(repo, "git", &["merge-base", "--is-ancestor", a, b]).is_ok()
}

/// The commit a branch (or any name) points to.
pub fn commit_of(repo: &Location, name: &str) -> Option<String> {
    run(repo, "git", &["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// What bringing the base branch into a task's worktree did.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SyncOutcome {
    Merged,
    /// Conflicts: the merge was undone and the folder is as it was.
    Conflict,
    /// Uncommitted changes in the way: nothing was done.
    Dirty,
}

/// Merges the base branch into a task's worktree. Never leaves the folder in the middle of a
/// merge: one that stops on conflicts is undone.
pub fn merge_base_in(wt: &Location, base: &str) -> Result<SyncOutcome> {
    ensure_worktree(wt)?;
    // English messages whatever the user's language, so "would be overwritten" is found.
    match run_env(wt, "git", &["merge", "--no-edit", base], &[("LC_ALL", "C")]) {
        Ok(_) => Ok(SyncOutcome::Merged),
        Err(e) => {
            if run(wt, "git", &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok() {
                let _ = run(wt, "git", &["merge", "--abort"]);
                return Ok(SyncOutcome::Conflict);
            }
            let text = e.to_string();
            if text.contains("would be overwritten") || text.contains("commit your changes") {
                return Ok(SyncOutcome::Dirty);
            }
            Err(e)
        }
    }
}

/// Pushes the branch and opens a pull request with the GitHub CLI.
pub fn open_pr(wt: &Location, branch: &str, base: &str) -> Result<String> {
    ensure_worktree(wt)?;
    run(wt, "git", &["push", "-u", "origin", branch])?;
    run(wt, "gh", &["pr", "create", "--fill", "--base", base, "--head", branch])
        .map_err(|e| anyhow!("o push foi feito, mas não deu para abrir o PR com o gh: {e}"))
}

/// Branches known to be on `origin` (from the last push or fetch; nothing is downloaded).
pub fn pushed_branches(repo: &Location) -> Vec<String> {
    run(repo, "git", &["for-each-ref", "--format=%(refname:short)", "refs/remotes/origin"])
        .map(|out| out.lines().filter_map(|l| l.trim().strip_prefix("origin/")).map(String::from).collect())
        .unwrap_or_default()
}

/// `gh` never stops to ask anything (no terminal is watching).
const GH_ENV: [(&str, &str); 2] = [("GH_PROMPT_DISABLED", "1"), ("GH_NO_UPDATE_NOTIFIER", "1")];

/// Whether the GitHub CLI is installed and signed in on this side.
pub fn gh_ready(loc: &Location) -> bool {
    crate::exec::run_env(loc, "gh", &["auth", "status"], &GH_ENV).is_ok()
}

/// The newest pull request of a branch, as `gh` prints it (JSON list, empty when none).
pub fn pr_json(wt: &Location, branch: &str) -> Result<String> {
    crate::exec::run_env(
        wt,
        "gh",
        &["pr", "list", "--head", branch, "--state", "all", "--limit", "1", "--json", "number,state,isDraft,url"],
        &GH_ENV,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throwaway repository on `main` with one commit, plus a worktree on `task`.
    fn repo(name: &str) -> (std::path::PathBuf, Location, Location) {
        let dir = std::env::temp_dir().join(format!("raya-git-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let main = dir.join("main");
        std::fs::create_dir_all(&main).unwrap();
        let at = |p: &std::path::Path| {
            let path = p.to_string_lossy().to_string();
            if cfg!(windows) { Location::Windows { path } } else { Location::Local { path } }
        };
        let m = at(&main);
        let git = |loc: &Location, args: &[&str]| run(loc, "git", args).unwrap();
        git(&m, &["init", "-q", "-b", "main"]);
        git(&m, &["config", "user.email", "t@example.com"]);
        git(&m, &["config", "user.name", "t"]);
        std::fs::write(main.join("a.txt"), "one\n").unwrap();
        git(&m, &["add", "."]);
        git(&m, &["commit", "-qm", "start"]);
        let wt = dir.join("task");
        git(&m, &["worktree", "add", "-q", "-b", "task", &wt.to_string_lossy(), "main"]);
        (dir, m, at(&wt))
    }

    #[test]
    fn base_moves_merges_and_conflicts() {
        let (dir, m, wt) = repo("sync");
        let git = |loc: &Location, args: &[&str]| run(loc, "git", args).unwrap();
        let base_then = commit_of(&m, "main").unwrap();
        assert_eq!(behind(&m, "main", &["task".into()]).get("task"), Some(&(0, 0)));

        // Two commits land on main: the task is two behind, and a clean merge brings them in.
        for n in ["b", "c"] {
            std::fs::write(std::path::Path::new(m.path()).join(format!("{n}.txt")), n).unwrap();
            git(&m, &["add", "."]);
            git(&m, &["commit", "-qm", n]);
        }
        assert_eq!(behind(&m, "main", &["task".into(), "nope".into()]), [("task".to_string(), (0, 2))].into());
        assert_eq!(merge_base_in(&wt, "main").unwrap(), SyncOutcome::Merged);
        assert_eq!(behind(&m, "main", &["task".into()]).get("task"), Some(&(0, 0)));

        // The task's work reaching main: only then does it count as arrived.
        std::fs::write(std::path::Path::new(wt.path()).join("t.txt"), "t").unwrap();
        git(&wt, &["add", "."]);
        git(&wt, &["commit", "-qm", "task work"]);
        assert!(!is_ancestor(&m, "task", "main"));
        git(&m, &["merge", "-q", "--no-edit", "task"]);
        assert!(is_ancestor(&m, "task", "main") && !is_ancestor(&m, "task", &base_then));

        // A conflict is undone: no merge in progress, the file as it was.
        std::fs::write(std::path::Path::new(m.path()).join("a.txt"), "main side\n").unwrap();
        git(&m, &["commit", "-qam", "main edit"]);
        std::fs::write(std::path::Path::new(wt.path()).join("a.txt"), "task side\n").unwrap();
        git(&wt, &["commit", "-qam", "task edit"]);
        assert_eq!(merge_base_in(&wt, "main").unwrap(), SyncOutcome::Conflict);
        assert!(run(&wt, "git", &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_err());
        assert_eq!(std::fs::read_to_string(std::path::Path::new(wt.path()).join("a.txt")).unwrap().replace("\r\n", "\n"), "task side\n");

        // Uncommitted changes in the way: nothing is done.
        git(&wt, &["reset", "-q", "--hard", "HEAD~1"]);
        std::fs::write(std::path::Path::new(wt.path()).join("a.txt"), "dirty\n").unwrap();
        assert_eq!(merge_base_in(&wt, "main").unwrap(), SyncOutcome::Dirty);
        let _ = run(&m, "git", &["worktree", "remove", "--force", wt.path()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
