//! Git through the user's own `git` (Windows git for Windows projects, Linux git inside WSL
//! and on Linux).

use crate::exec::{folder_exists, run, run_env};
use crate::model::{Location, SubRepo};
use anyhow::{anyhow, Result};
use serde::Serialize;

pub struct RepoInfo {
    pub toplevel: String,
    pub branch: String,
}

pub fn repo_info(loc: &Location) -> Result<RepoInfo> {
    let toplevel = run(loc, "git", &["rev-parse", "--show-toplevel"])
        .map_err(|_| anyhow!("esta pasta não é um repositório git"))?;
    let mut branch = run(loc, "git", &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|_| "main".into());
    // No branch checked out (a tag, the middle of a rebase): "HEAD" is not a base tasks can
    // start from or merge into. The repository's main branch is, when it can be told.
    if branch.trim() == "HEAD" {
        if let Some(main) = default_branch(loc) {
            branch = main;
        }
    }
    // Windows git prints forward slashes; keep the Windows style for Windows projects.
    let toplevel = match loc {
        Location::Windows { .. } => toplevel.replace('/', "\\"),
        Location::Wsl { .. } | Location::Local { .. } => toplevel,
    };
    Ok(RepoInfo { toplevel, branch })
}

/// The repository's main branch: what `origin` calls its default, else `main` or `master` when
/// one of them exists here.
fn default_branch(loc: &Location) -> Option<String> {
    let remote = run(loc, "git", &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"])
        .ok()
        .and_then(|r| r.trim().strip_prefix("origin/").map(String::from))
        .filter(|b| branch_exists(loc, b));
    remote.or_else(|| ["main", "master"].into_iter().find(|b| branch_exists(loc, b)).map(String::from))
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

/// Repositories directly inside a folder that is not one itself (`front/`, `back/`…), each with
/// the branch checked out there. Only one level down; hidden folders and `node_modules` are
/// skipped, and so are repositories with no commit yet or no branch checked out. Sorted by
/// name. One `wsl.exe` for the whole look on WSL. None: the folder could not be read (WSL
/// starting, say), which is not the same as "no repositories".
pub fn sub_repos(loc: &Location) -> Option<Vec<SubRepo>> {
    let mut found: Vec<SubRepo> = match loc {
        Location::Wsl { .. } | Location::Local { .. } => {
            let script = r#"cd "$1" || exit 3; for d in */; do d=${d%/}; case "$d" in node_modules|'*') continue;; esac; [ -e "$d/.git" ] || continue; b=$(git -C "$d" rev-parse --abbrev-ref HEAD 2>/dev/null) || continue; printf '%s\t%s\n' "$d" "$b"; done; true"#;
            crate::exec::sh("find repositories", loc, script, &[loc.path()])
                .ok()?
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(d, b)| SubRepo { dir: d.to_string(), base_branch: b.trim().to_string() })
                .collect()
        }
        Location::Windows { path } => std::fs::read_dir(path)
            .ok()?
            .flatten()
            .filter(|e| e.path().is_dir() && e.path().join(".git").exists())
            .filter_map(|e| {
                let dir = e.file_name().to_string_lossy().to_string();
                if dir.starts_with('.') || dir == "node_modules" {
                    return None;
                }
                let at = loc.with_path(e.path().to_string_lossy().to_string());
                let b = run(&at, "git", &["rev-parse", "--abbrev-ref", "HEAD"]).ok()?;
                Some(SubRepo { dir, base_branch: b.trim().to_string() })
            })
            .collect(),
    };
    found.retain(|r| !r.dir.starts_with('.') && !r.base_branch.is_empty() && r.base_branch != "HEAD");
    found.sort_by_key(|r| r.dir.to_lowercase());
    // A folder full of unrelated repositories (~/code) is not one project made of a few.
    if found.len() > MAX_SUB_REPOS {
        found.clear();
    }
    Some(found)
}

/// At most this many repositories make a project that groups several.
pub const MAX_SUB_REPOS: usize = 12;

/// Which of these folders (inside `loc`) still hold a repository (`<dir>/.git` is there). One
/// `wsl.exe` on WSL.
pub fn still_repos(loc: &Location, dirs: &[String]) -> Vec<String> {
    if dirs.is_empty() {
        return vec![];
    }
    match loc {
        Location::Windows { path } | Location::Local { path } => {
            dirs.iter().filter(|d| std::path::Path::new(path).join(d.as_str()).join(".git").exists()).cloned().collect()
        }
        Location::Wsl { distro, path } => {
            let script = r#"cd "$1" || exit 0; shift; for d in "$@"; do [ -e "$d/.git" ] && printf '%s\n' "$d"; done; true"#;
            let mut args = vec![path.as_str()];
            args.extend(dirs.iter().map(String::as_str));
            crate::exec::wsl_sh("find repositories", distro, script, &args).map(|out| out.lines().map(String::from).collect()).unwrap_or_else(|_| dirs.to_vec())
        }
    }
}

/// Every change of several checkouts at once (in a folder that groups repositories): one
/// shell for all of them on WSL and Linux, instead of five git runs per repository. Each
/// entry: (repository folder name, checkout path, base branch). A checkout that cannot be read
/// is left out.
pub fn changes_many(loc: &Location, repos: &[(String, String, String)]) -> Vec<FileChange> {
    let mut files = Vec::new();
    match loc {
        Location::Windows { .. } => {
            for (dir, wt, base) in repos {
                if let Ok(list) = changes(&loc.with_path(wt.clone()), base) {
                    files.extend(list.into_iter().map(|c| FileChange { repo: Some(dir.clone()), ..c }));
                }
            }
        }
        Location::Wsl { .. } | Location::Local { .. } => {
            // Per repository: a line "@raya repo <dir>", its numstat lines, a line "@raya new",
            // then its `git status` lines (the untracked ones are kept). Plain-text markers only:
            // security agents on company machines kill the process tree of a script that prints
            // octal escapes (`printf '\036'`), a pattern malware uses to hide commands. Neither a
            // numstat line ("1\t2\tpath") nor a status line ("?? path") can start with "@raya ".
            let script = r#"while [ $# -ge 3 ]; do d=$1; w=$2; b=$3; shift 3; git -C "$w" rev-parse --is-inside-work-tree >/dev/null 2>&1 || continue; mb=$(git -C "$w" merge-base "$b" HEAD 2>/dev/null) || mb=$b; echo "@raya repo $d"; git -C "$w" -c core.quotepath=off diff --numstat "$mb" 2>/dev/null; echo "@raya new"; git -C "$w" -c core.quotepath=off status --porcelain=v1 -uall 2>/dev/null; done; true"#;
            let args: Vec<&str> = repos.iter().flat_map(|(d, w, b)| [d.as_str(), w.as_str(), b.as_str()]).collect();
            let Ok(out) = crate::exec::sh("git changes", loc, script, &args) else { return files };
            let (mut dir, mut untracked) = (String::new(), false);
            for line in out.lines() {
                if let Some(d) = line.strip_prefix("@raya repo ") {
                    dir = d.to_string();
                    untracked = false;
                } else if line == "@raya new" {
                    untracked = true;
                } else if dir.is_empty() || line.is_empty() {
                    continue;
                } else if untracked {
                    if let Some(p) = line.strip_prefix("?? ") {
                        files.push(FileChange { path: shown_path(p), added: None, removed: None, kind: "new".into(), repo: Some(dir.clone()) });
                    }
                } else {
                    let mut parts = line.splitn(3, '\t');
                    if let (Some(a), Some(r), Some(p)) = (parts.next(), parts.next(), parts.next()) {
                        files.push(FileChange {
                            path: shown_path(p),
                            added: a.parse().ok(),
                            removed: r.parse().ok(),
                            kind: if a == "-" { "binary".into() } else { "changed".into() },
                            repo: Some(dir.clone()),
                        });
                    }
                }
            }
        }
    }
    files
}

/// A path as git lists it, made plain: the quotes git puts around odd names go, and a rename
/// ("old => new", "src/{old => new}/file") becomes the new path.
fn shown_path(listed: &str) -> String {
    let p = listed.trim_matches('"');
    if let (Some(open), Some(close)) = (p.find('{'), p.rfind('}')) {
        if open < close {
            if let Some((_, to)) = p[open + 1..close].split_once(" => ") {
                return format!("{}{}{}", &p[..open], to, &p[close + 1..]).replace("//", "/");
            }
        }
    }
    match p.split_once(" => ") {
        Some((_, to)) => to.to_string(),
        None => p.to_string(),
    }
}

/// Commits of the checked-out branch that `base` does not have.
pub fn ahead(wt: &Location, base: &str) -> Result<u32> {
    let n = run(wt, "git", &["rev-list", "--count", &format!("{base}..HEAD")])?;
    n.trim().parse().map_err(|_| anyhow!("resposta inesperada do git: {n}"))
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
    // English messages whatever git's language: the caller looks for "is not a working tree".
    run_env(repo, "git", &["worktree", "remove", "--force", worktree], &[("LC_ALL", "C")])?;
    let _ = run(repo, "git", &["worktree", "prune"]);
    Ok(())
}

/// A worktree on a branch that already exists. Git refuses when that branch is checked out
/// somewhere else (often the main folder).
pub fn worktree_checkout(repo: &Location, branch: &str, worktree: &str) -> Result<()> {
    run_env(repo, "git", &["worktree", "add", worktree, branch], &[("LC_ALL", "C")]).map_err(|e| {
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
    // "(HEAD detached at abc123)" is listed too when no branch is checked out: not a branch.
    Ok(out.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('(')).map(String::from).collect())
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
    /// In a project that groups repositories: the repository's folder (`path` is inside it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
}

/// A task's folder must still exist and be a git checkout; otherwise git would run somewhere
/// else (WSL falls back to the home folder) and answer with something meaningless.
fn ensure_worktree(wt: &Location) -> Result<()> {
    let path = wt.path();
    if crate::exec::folder_gone(wt) {
        return Err(anyhow!("a pasta desta tarefa não existe mais ({path}). Apague a tarefa para tirá-la da lista"));
    }
    if !folder_exists(wt) {
        return Err(anyhow!("não deu para acessar a pasta desta tarefa agora ({path}). O WSL pode estar parado ou iniciando: tente de novo"));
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
    for line in run(wt, "git", &["-c", "core.quotepath=off", "diff", "--numstat", &mb])?.lines() {
        let mut parts = line.splitn(3, '\t');
        let (a, r, p) = (parts.next(), parts.next(), parts.next());
        if let (Some(a), Some(r), Some(p)) = (a, r, p) {
            let binary = a == "-";
            files.push(FileChange {
                path: shown_path(p),
                added: a.parse().ok(),
                removed: r.parse().ok(),
                kind: if binary { "binary".into() } else { "changed".into() },
                repo: None,
            });
        }
    }
    for line in run(wt, "git", &["-c", "core.quotepath=off", "status", "--porcelain=v1", "-uall"])?.lines() {
        if let Some(p) = line.strip_prefix("?? ") {
            files.push(FileChange { path: shown_path(p), added: None, removed: None, kind: "new".into(), repo: None });
        }
    }
    Ok(files)
}

pub fn diff(wt: &Location, base: &str) -> Result<String> {
    diff_in(wt, base, "")
}

/// The diff with `prefix` (a repository's folder, like "front/") in front of every path, so the
/// diffs of several repositories read as one.
pub fn diff_in(wt: &Location, base: &str, prefix: &str) -> Result<String> {
    ensure_worktree(wt)?;
    let mb = merge_base(wt, base);
    let (src, dst) = (format!("--src-prefix=a/{prefix}"), format!("--dst-prefix=b/{prefix}"));
    let mut text = run(wt, "git", &["-c", "core.quotepath=off", "diff", "--no-color", &src, &dst, &mb])?;
    cut_diff(&mut text);
    Ok(text)
}

/// A file git does not track yet, shown the way a diff would: every line added. `file` is where
/// the app can open it, `shown` its path in the panel.
pub fn new_file_diff(file: &std::path::Path, shown: &str) -> Result<String> {
    use std::io::Read;
    let mut text = format!("diff --git a/{shown} b/{shown}\nnew file\n");
    // Not through a link: what it points to is not the task's work.
    if !std::fs::symlink_metadata(file)?.is_file() {
        return Ok(text);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(file)?.take(400_001).read_to_end(&mut bytes)?;
    if bytes.contains(&0) {
        text.push_str("Binary file\n");
        return Ok(text);
    }
    text.push_str(&format!("--- /dev/null\n+++ b/{shown}\n"));
    for line in String::from_utf8_lossy(&bytes).lines() {
        text.push('+');
        text.push_str(line);
        text.push('\n');
    }
    cut_diff(&mut text);
    Ok(text)
}

/// Diffs too large to show are cut, with a note.
pub fn cut_diff(text: &mut String) {
    const LIMIT: usize = 400_000;
    if text.len() > LIMIT {
        let mut cut = LIMIT;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push_str("\n\n… diff cortado: grande demais para mostrar aqui.\n");
    }
}

pub fn is_dirty(loc: &Location) -> Result<bool> {
    Ok(!run(loc, "git", &["status", "--porcelain"])?.trim().is_empty())
}

/// Merges the task branch into the base branch in the main checkout.
pub fn merge_into_base(repo: &Location, wt: &Location, base: &str, branch: &str) -> Result<String> {
    ensure_worktree(wt)?;
    on_branch(wt, branch)?;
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

/// The task's folder must be on the task's branch: an agent that switched to another one has
/// its commits there, and merging or pushing the task's branch would leave them out while
/// saying it worked.
pub fn on_branch(wt: &Location, branch: &str) -> Result<()> {
    let current = run(wt, "git", &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    let current = current.trim();
    if !current.is_empty() && current != branch {
        return Err(anyhow!("a pasta da tarefa está na branch {current}, não na {branch}. Volte para a {branch} (ou leve os commits para ela) e tente de novo"));
    }
    Ok(())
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
    // A merge already under way there (the agent resolving conflicts, as it was asked to):
    // starting another would fail, and undoing "it" would throw the agent's work away.
    if run(wt, "git", &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok() {
        return Err(anyhow!("a pasta da tarefa já está no meio de um merge (o agente pode estar resolvendo os conflitos). Espere terminar e tente de novo"));
    }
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

/// Pushes the branch, as a pull request needs.
pub fn push(wt: &Location, branch: &str) -> Result<()> {
    ensure_worktree(wt)?;
    on_branch(wt, branch)?;
    run(wt, "git", &["push", "-u", "origin", branch]).map(|_| ())
}

/// Pushes the branch and opens a pull request with the GitHub CLI.
pub fn open_pr(wt: &Location, branch: &str, base: &str) -> Result<String> {
    push(wt, branch)?;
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

    #[test]
    fn shows_plain_paths() {
        assert_eq!(shown_path("src/a.ts"), "src/a.ts");
        assert_eq!(shown_path("\"docs/meu arquivo.md\""), "docs/meu arquivo.md");
        assert_eq!(shown_path("old.md => new.md"), "new.md");
        assert_eq!(shown_path("src/{old => new}/file.ts"), "src/new/file.ts");
        assert_eq!(shown_path("src/{ => sub}/file.ts"), "src/sub/file.ts");
        assert_eq!(shown_path("src/{sub => }/file.ts"), "src/file.ts");
        assert_eq!(shown_path("relatório.md"), "relatório.md");
    }

    #[test]
    fn a_new_file_reads_as_added_lines() {
        let dir = std::env::temp_dir().join(format!("raya-new-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ação.txt"), "um\r\ndois").unwrap();
        std::fs::write(dir.join("a.bin"), [1, 0, 2]).unwrap();
        let text = new_file_diff(&dir.join("ação.txt"), "docs/ação.txt").unwrap();
        assert!(text.starts_with("diff --git a/docs/ação.txt b/docs/ação.txt\n") && text.ends_with("\n+um\n+dois\n"), "{text}");
        assert!(new_file_diff(&dir.join("a.bin"), "a.bin").unwrap().ends_with("Binary file\n"));
        assert!(new_file_diff(&dir.join("gone"), "gone").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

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
