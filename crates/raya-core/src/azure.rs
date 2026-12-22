//! Azure DevOps: its repositories told apart by their address, and what its API answers.
//! The login is the one Git already keeps for that address; Raya stores none.

use crate::model::{Location, PrInfo, PrState};
use anyhow::{anyhow, Result};
use std::time::Duration;

/// A repository on Azure DevOps (the cloud, or a company's own server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    /// Its page: `https://dev.azure.com/org/project/_git/repo`.
    pub web: String,
    /// Its API: `https://dev.azure.com/org/project/_apis/git/repositories/repo`.
    pub api: String,
    /// The API version to ask for: a company's server may be years behind the cloud.
    pub version: &'static str,
    /// The address Git keeps the login under (with the user name, when the remote has one).
    pub login_url: String,
}

/// What Git has for that address. Never logged or shown.
#[derive(Clone)]
pub struct Login {
    pub user: String,
    pub secret: String,
}

/// Percent-encodes what cannot be in an address as it is; what is encoded already stays.
fn clean(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' => (b as char).to_string(),
            _ if b"-._~%:$()+!".contains(&b) => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A value of a query: everything but plain characters is encoded.
fn query(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// The Azure DevOps repository a remote's address points to; None for any other host.
pub fn parse_remote(remote: &str) -> Option<Repo> {
    let remote = remote.trim().trim_end_matches('/');
    let (scheme, rest) = match remote.split_once("://") {
        Some((s, r)) => (s.to_ascii_lowercase(), r),
        None => ("ssh".to_string(), remote),
    };
    // "user@host" or "user:secret@host": the secret never goes into an address of ours.
    let end = rest.find('/').unwrap_or(rest.len());
    let (user, rest) = match rest[..end].rfind('@') {
        Some(at) => (Some(&rest[..at]), &rest[at + 1..]),
        None => (None, rest),
    };
    let lower = rest.to_ascii_lowercase();
    // The host may also be a name of the user's own SSH settings: git@azure-work:v3/org/project/repo
    let alias = !remote.contains("://") && lower.find(':').is_some_and(|at| lower[at..].starts_with(":v3/") && at > 1);
    if scheme == "ssh" && (lower.starts_with("ssh.dev.azure.com") || lower.starts_with("vs-ssh.visualstudio.com") || alias) {
        // git@ssh.dev.azure.com:v3/org/project/repo
        let path = &rest[lower.find("v3/")? + 3..];
        let parts: Vec<&str> = path.split('/').collect();
        let [org, project, repo] = parts[..] else { return None };
        if [org, project, repo].iter().any(|p| p.is_empty()) {
            return None;
        }
        return Some(repo_at(&format!("https://dev.azure.com/{}", clean(org)), &clean(project), &clean(repo), true, None));
    }
    let (host, path) = rest.split_once('/')?;
    let (before, after) = match path.strip_prefix("_git/") {
        Some(after) => ("", after),
        None => path.split_once("/_git/")?,
    };
    let name = after.strip_prefix("_full/").or_else(|| after.strip_prefix("_optimized/")).unwrap_or(after);
    if name.is_empty() || name.contains('/') || host.is_empty() {
        return None;
    }
    let host = host.to_ascii_lowercase();
    let (scheme, host) = match (scheme.as_str(), remote.contains("://")) {
        ("http" | "https", _) => (scheme.as_str(), host.as_str()),
        // A company's server through SSH: its pages are not on the SSH port.
        ("ssh", true) => ("https", host.split(':').next().unwrap_or(&host)),
        _ => return None,
    };
    let repo = clean(name);
    let mut root: Vec<String> = before.split('/').filter(|s| !s.is_empty()).map(clean).collect();
    let bare = host.split(':').next().unwrap_or(host);
    let old_cloud = bare.ends_with(".visualstudio.com");
    let cloud = old_cloud || bare == "dev.azure.com";
    // A project's main repository may leave the project out of the address: same name.
    let no_project = if old_cloud {
        root.is_empty() || (root.len() == 1 && root[0].eq_ignore_ascii_case("DefaultCollection"))
    } else {
        cloud && root.len() == 1
    };
    let project = if no_project { repo.clone() } else { root.pop()? };
    let base = std::iter::once(format!("{scheme}://{host}")).chain(root).collect::<Vec<_>>().join("/");
    Some(repo_at(&base, &project, &repo, cloud, user))
}

fn repo_at(base: &str, project: &str, repo: &str, cloud: bool, user: Option<&str>) -> Repo {
    let web = format!("{base}/{project}/_git/{repo}");
    let login_url = match (user, web.split_once("://")) {
        (Some(user), Some((scheme, rest))) if !user.is_empty() => format!("{scheme}://{user}@{rest}"),
        _ => web.clone(),
    };
    Repo { api: format!("{base}/{project}/_apis/git/repositories/{repo}"), web, version: if cloud { "7.1" } else { "5.0" }, login_url }
}

impl Repo {
    /// The page that creates a pull request, with both branches filled in.
    pub fn create_page(&self, branch: &str, base: &str) -> String {
        format!("{}/pullrequestcreate?sourceRef={}&targetRef={}", self.web, query(branch), query(base))
    }

    pub fn pr_page(&self, number: u32) -> String {
        format!("{}/pullrequest/{number}", self.web)
    }

    /// Where a pull request is created (POST).
    pub fn create_api(&self) -> String {
        format!("{}/pullrequests?api-version={}", self.api, self.version)
    }

    /// The open pull request between two branches (there is one at most).
    pub fn active_api(&self, branch: &str, base: &str) -> String {
        format!(
            "{}/pullrequests?searchCriteria.sourceRefName={}&searchCriteria.targetRefName={}&searchCriteria.status=active&api-version={}",
            self.api,
            query(&format!("refs/heads/{branch}")),
            query(&format!("refs/heads/{base}")),
            self.version
        )
    }

    /// The pull requests of a branch, whatever their state (`parse_newest` picks the last one).
    pub fn newest_api(&self, branch: &str) -> String {
        format!(
            "{}/pullrequests?searchCriteria.sourceRefName={}&searchCriteria.status=all&$top=50&api-version={}",
            self.api,
            query(&format!("refs/heads/{branch}")),
            self.version
        )
    }

    fn pr(&self, v: &serde_json::Value, checked_at: u64) -> Result<PrInfo> {
        let number = v.get("pullRequestId").and_then(|n| n.as_u64()).ok_or_else(|| anyhow!("azure: PR sem número"))? as u32;
        let draft = v.get("isDraft").and_then(|d| d.as_bool()).unwrap_or(false);
        let state = match v.get("status").and_then(|s| s.as_str()).unwrap_or("") {
            "completed" => PrState::Merged,
            "abandoned" => PrState::Closed,
            _ if draft => PrState::Draft,
            _ => PrState::Open,
        };
        Ok(PrInfo { number, state, url: self.pr_page(number), checked_at })
    }

    /// The answer to a creation.
    pub fn parse_created(&self, text: &str) -> Result<PrInfo> {
        self.pr(&serde_json::from_str(text)?, 0)
    }

    /// The answer of `newest_api`: the pull request made last. Ok(None): the branch has no pull request.
    pub fn parse_newest(&self, text: &str, checked_at: u64) -> Result<Option<PrInfo>> {
        let v: serde_json::Value = serde_json::from_str(text)?;
        let list = v.get("value").and_then(|l| l.as_array()).ok_or_else(|| anyhow!("azure: resposta inesperada"))?;
        // Numbers only grow; the order of the list is not promised.
        list.iter().max_by_key(|pr| pr.get("pullRequestId").and_then(|n| n.as_u64())).map(|pr| self.pr(pr, checked_at)).transpose()
    }
}

/// The repository's `origin`, when it is on Azure DevOps.
pub fn origin(loc: &Location) -> Option<Repo> {
    parse_remote(&crate::exec::run(loc, "git", &["remote", "get-url", "origin"]).ok()?)
}

/// The login Git has for the repository. Asked without any window or prompt: None when Git
/// would have to ask for it.
pub fn login(loc: &Location, repo: &Repo) -> Option<Login> {
    // Over plain http the login would be readable on the way (Git itself uses a sign-in there
    // that never sends the password): the browser does it instead.
    let local = repo.api.starts_with("http://127.0.0.1:");
    if !repo.api.starts_with("https://") && !local {
        return None;
    }
    let env = [
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_ASKPASS", ""),
        ("SSH_ASKPASS", ""),
        ("GCM_INTERACTIVE", "never"),
        // From WSL, Git may use the credential manager of Windows: it needs the word too.
        ("WSLENV", "GCM_INTERACTIVE"),
    ];
    let env = if matches!(loc, Location::Wsl { .. }) { &env[..] } else { &env[..4] };
    let input = format!("url={}\n\n", repo.login_url);
    let out = crate::exec::run_input(loc, "git", &["credential", "fill"], env, &input, Duration::from_secs(20)).ok()?;
    parse_login(&out)
}

fn parse_login(text: &str) -> Option<Login> {
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(String::from);
    Some(Login { user: value("username").unwrap_or_default(), secret: value("password").filter(|p| !p.is_empty())? })
}

/// Title and text of a pull request, from the commits it brings: a single one speaks for
/// itself; several are listed under the task's name.
pub fn describe(wt: &Location, base: &str, task: &str) -> (String, String) {
    let log = crate::exec::run(wt, "git", &["log", "--reverse", "--no-merges", "--format=%s%x1f%b%x1e", &format!("{base}..HEAD")]).unwrap_or_default();
    describe_log(&log, task)
}

fn describe_log(log: &str, task: &str) -> (String, String) {
    let commits: Vec<(&str, &str)> = log.split('\u{1e}').filter_map(|c| c.trim_matches(['\r', '\n']).split_once('\u{1f}')).map(|(s, b)| (s.trim(), b.trim())).collect();
    let (title, body) = match commits[..] {
        [(subject, body)] if !subject.is_empty() => (subject.to_string(), body.to_string()),
        _ => (task.to_string(), commits.iter().map(|(s, _)| format!("- {s}")).collect::<Vec<_>>().join("\n")),
    };
    // Azure takes 400 and 4000 UTF-16 units: these stay under it even when all are emoji.
    (title.chars().take(200).collect(), body.chars().take(2000).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_azure_addresses() {
        let web = |r: &str| parse_remote(r).map(|r| r.web);
        let shop = Some("https://dev.azure.com/acme/Shop/_git/api".to_string());
        assert_eq!(web("https://dev.azure.com/acme/Shop/_git/api"), shop);
        assert_eq!(web("https://acme@dev.azure.com/acme/Shop/_git/api/"), shop);
        assert_eq!(web("git@ssh.dev.azure.com:v3/acme/Shop/api"), shop);
        assert_eq!(web("ssh://git@ssh.dev.azure.com/v3/acme/Shop/api"), shop);
        assert_eq!(web("ssh://git@ssh.dev.azure.com:22/v3/acme/Shop/api\n"), shop);
        assert_eq!(web("acme@vs-ssh.visualstudio.com:v3/acme/Shop/api"), shop);
        assert_eq!(web("https://dev.azure.com/acme/Shop/_git/_full/api"), shop);
        assert_eq!(web("git@azure-work:v3/acme/Shop/api"), shop);
        // The project left out, spaces and accents.
        assert_eq!(web("https://dev.azure.com/acme/_git/api").unwrap(), "https://dev.azure.com/acme/api/_git/api");
        assert_eq!(web("https://acme.visualstudio.com/_git/api").unwrap(), "https://acme.visualstudio.com/api/_git/api");
        assert_eq!(web("https://acme.visualstudio.com/DefaultCollection/_git/api").unwrap(), "https://acme.visualstudio.com/DefaultCollection/api/_git/api");
        assert_eq!(web("https://dev.azure.com/acme/My%20Shop/_git/a b").unwrap(), "https://dev.azure.com/acme/My%20Shop/_git/a%20b");
        assert_eq!(web("git@ssh.dev.azure.com:v3/acme/Loja São/api").unwrap(), "https://dev.azure.com/acme/Loja%20S%C3%A3o/_git/api");
        // A company's own server.
        let own = parse_remote("https://tfs.acme.com:8080/tfs/Main/Shop/_git/api").unwrap();
        assert_eq!(own.api, "https://tfs.acme.com:8080/tfs/Main/Shop/_apis/git/repositories/api");
        assert_eq!(own.version, "5.0");
        assert_eq!(web("ssh://tfs.acme.com:22/tfs/Main/Shop/_git/api").unwrap(), "https://tfs.acme.com/tfs/Main/Shop/_git/api");
        for other in [
            "https://github.com/a/b.git",
            "git@github.com:a/b.git",
            "https://gitlab.com/a/b",
            "C:/repos/a",
            "C:v3/a/b/c",
            "git@github.com:v3/repo.git",
            "C:/repos/_git/a",
            "/home/a/_git/b",
            "",
            "file:///srv/x/_git/a",
            "../x/_git/a",
            "git@ssh.dev.azure.com:v3/acme",
        ] {
            assert_eq!(web(other), None, "{other}");
        }
    }

    #[test]
    fn a_secret_in_the_remote_stays_out_of_the_pages() {
        let r = parse_remote("https://me:t0ken@dev.azure.com/acme/Shop/_git/api").unwrap();
        assert!(!r.web.contains("t0ken") && !r.api.contains("t0ken") && !r.create_page("a", "b").contains("t0ken"));
        assert_eq!(r.login_url, "https://me:t0ken@dev.azure.com/acme/Shop/_git/api");
    }

    #[test]
    fn builds_the_addresses() {
        let r = parse_remote("https://dev.azure.com/acme/Shop/_git/api").unwrap();
        assert_eq!(
            r.create_page("raya/página&x", "main"),
            "https://dev.azure.com/acme/Shop/_git/api/pullrequestcreate?sourceRef=raya%2Fp%C3%A1gina%26x&targetRef=main"
        );
        assert_eq!(
            r.newest_api("raya/x"),
            "https://dev.azure.com/acme/Shop/_apis/git/repositories/api/pullrequests?searchCriteria.sourceRefName=refs%2Fheads%2Fraya%2Fx&searchCriteria.status=all&$top=50&api-version=7.1"
        );
    }

    #[test]
    fn reads_the_answers() {
        let r = parse_remote("https://dev.azure.com/acme/Shop/_git/api").unwrap();
        let state = |s: &str, draft: bool| {
            let text = format!(r#"{{"count":1,"value":[{{"pullRequestId":7,"status":"{s}","isDraft":{draft}}}]}}"#);
            r.parse_newest(&text, 5).unwrap().unwrap().state
        };
        assert_eq!(state("active", false), PrState::Open);
        assert_eq!(state("active", true), PrState::Draft);
        assert_eq!(state("completed", false), PrState::Merged);
        assert_eq!(state("abandoned", true), PrState::Closed);
        assert_eq!(r.parse_newest(r#"{"value":[],"count":0}"#, 5).unwrap(), None);
        let two = r#"{"value":[{"pullRequestId":3,"status":"abandoned"},{"pullRequestId":9,"status":"active"}]}"#;
        assert_eq!(r.parse_newest(two, 5).unwrap().unwrap().number, 9);
        assert!(r.parse_newest("<html>Sign in</html>", 5).is_err());
        assert!(r.parse_newest(r#"{"message":"no"}"#, 5).is_err());
        assert_eq!(r.parse_created(r#"{"pullRequestId":12,"status":"active"}"#).unwrap().url, "https://dev.azure.com/acme/Shop/_git/api/pullrequest/12");
    }

    #[test]
    fn describes_from_the_commits() {
        assert_eq!(describe_log("Fix login\u{1f}Because of X.\n\u{1e}\n", "Task"), ("Fix login".into(), "Because of X.".into()));
        assert_eq!(describe_log("One\u{1f}\u{1e}\nTwo\u{1f}b\u{1e}", "Task"), ("Task".into(), "- One\n- Two".into()));
        assert_eq!(describe_log("", "Task"), ("Task".into(), String::new()));
    }

    #[test]
    fn reads_the_login() {
        let l = parse_login("protocol=https\nhost=dev.azure.com\nusername=me\npassword=a=b\n").unwrap();
        assert_eq!((l.user.as_str(), l.secret.as_str()), ("me", "a=b"));
        assert!(parse_login("username=me\n").is_none());
    }

    /// Real Git: a secret in the address comes back; an unknown host answers None, with no prompt.
    #[test]
    fn asks_git_without_prompting() {
        let path = std::env::temp_dir().to_string_lossy().to_string();
        let loc = if cfg!(windows) { Location::Windows { path } } else { Location::Local { path } };
        let known = parse_remote("https://me:t0ken@azure.invalid/tfs/Shop/_git/api").unwrap();
        assert_eq!(login(&loc, &known).unwrap().secret, "t0ken");
        let unknown = parse_remote("https://azure.invalid/tfs/Shop/_git/api").unwrap();
        assert!(login(&loc, &unknown).is_none());
        // Never over plain http, even when Git has it.
        let plain = parse_remote("http://me:t0ken@azure.invalid/tfs/Shop/_git/api").unwrap();
        assert!(login(&loc, &plain).is_none());
    }
}
