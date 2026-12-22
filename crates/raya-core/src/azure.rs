//! Azure DevOps: its repositories told apart by their address, and the page where a pull
//! request is created. `az`, Microsoft's own program, talks to Azure when the user has it signed
//! in (as `gh` does for GitHub); otherwise the browser does. No login goes through Raya.

use crate::exec;
use crate::model::{Location, PrInfo, PrState};
use anyhow::{anyhow, Result};

/// A repository on Azure DevOps (the cloud, or a company's own server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    /// Its page: `https://dev.azure.com/org/project/_git/repo`.
    pub web: String,
    /// What `az` needs to find it. None on a company's own server, which `az` does not reach.
    cloud: Option<Cloud>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cloud {
    /// `https://dev.azure.com/org` or `https://org.visualstudio.com`
    organization: String,
    project: String,
    repository: String,
}

/// The name an address part stands for: "My%20Shop" is "My Shop".
fn plain(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).to_string()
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
    let rest = match rest[..end].rfind('@') {
        Some(at) => &rest[at + 1..],
        None => rest,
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
        return Some(repo_at(&format!("https://dev.azure.com/{}", clean(org)), None, &clean(project), &clean(repo), true));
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
    // On the old addresses the organisation is the host, whatever comes after it.
    let organization = old_cloud.then(|| format!("https://{host}"));
    Some(repo_at(&base, organization, &project, &repo, cloud))
}

fn repo_at(base: &str, organization: Option<String>, project: &str, repo: &str, cloud: bool) -> Repo {
    Repo {
        web: format!("{base}/{project}/_git/{repo}"),
        cloud: cloud.then(|| Cloud { organization: organization.unwrap_or_else(|| base.to_string()), project: plain(project), repository: plain(repo) }),
    }
}

impl Repo {
    /// The page that creates a pull request, with both branches filled in.
    pub fn create_page(&self, branch: &str, base: &str) -> String {
        format!("{}/pullrequestcreate?sourceRef={}&targetRef={}", self.web, query(branch), query(base))
    }

    /// Its organisation's address: one sign-in of `az` answers for all of it. None on a
    /// company's own server, where `az` cannot be asked at all.
    pub fn organization(&self) -> Option<&str> {
        self.cloud.as_ref().map(|c| c.organization.as_str())
    }

    /// Opens a pull request for a branch already pushed and answers its page. When `az` cannot
    /// (not installed, not signed in, refused), the page where the user creates it.
    pub fn open_pr(&self, wt: &Location, branch: &str, base: &str, task: &str) -> String {
        let (title, body) = describe(wt, base, task);
        // Each value of the description is a line of it. Always given: without it `az` goes back
        // to Azure for one after creating the pull request.
        let mut args = vec!["--query", "{pullRequestId:pullRequestId,status:status,isDraft:isDraft}"];
        args.extend(["--source-branch", branch, "--target-branch", base, "--title", &title, "--description"]);
        args.extend(body.iter().map(String::as_str));
        let made = match self.az(wt, "create", &args) {
            Ok(text) => self.parse_pr(&text),
            // Opened before: the push already took the new commits to it.
            Err(e) if said(&e).contains("TF401179") || said(&e).contains("already exists") => self
                .az(wt, "list", &["--query", LIST_FIELDS, "--source-branch", branch, "--target-branch", base, "--status", "active"])
                .and_then(|text| self.parse_list(&text, 0)?.ok_or_else(|| anyhow!("az: PR sumiu"))),
            Err(e) => Err(e),
        };
        made.map(|pr| pr.url).unwrap_or_else(|_| self.create_page(branch, base))
    }

    /// The last pull request of a branch, whatever its state.
    pub fn newest(&self, wt: &Location, branch: &str, checked_at: u64) -> Result<Option<PrInfo>> {
        self.parse_list(&self.az(wt, "list", &["--query", LIST_FIELDS, "--source-branch", branch, "--status", "all", "--top", "50"])?, checked_at)
    }

    /// `az repos pr <action>` on this repository, on the side `loc` points to.
    fn az(&self, loc: &Location, action: &str, extra: &[&str]) -> Result<String> {
        let c = self.cloud.as_ref().ok_or_else(|| anyhow!("az: servidor próprio"))?;
        let mut args = vec!["repos", "pr", action, "--organization", &c.organization, "--project", &c.project, "--repository", &c.repository];
        args.extend(["--detect", "false", "--output", "json"]);
        args.extend(extra);
        // From the home folder: `az` is a Python program, and some installs of it would run a
        // file of the project named like one of its modules. (On Windows it is a .cmd, which
        // does not work in a network share either.)
        match loc {
            Location::Windows { .. } => {
                let program = exec::which_windows("az").ok_or_else(|| anyhow!(NO_AZ))?;
                exec::run_limited(&loc.with_path(exec::user_home_windows()), &program, &args, &AZ_ENV[..3], AZ_LIMIT)
            }
            Location::Wsl { .. } => exec::run_limited(&loc.with_path("~".into()), "az", &args, &AZ_ENV, AZ_LIMIT),
            Location::Local { .. } => exec::run_limited(&loc.with_path(exec::local_home()), "az", &args, &AZ_ENV[..3], AZ_LIMIT),
        }
    }

    fn pr(&self, v: &serde_json::Value, checked_at: u64) -> Result<PrInfo> {
        let number = v.get("pullRequestId").and_then(|n| n.as_u64()).ok_or_else(|| anyhow!("az: PR sem número"))? as u32;
        let draft = v.get("isDraft").and_then(|d| d.as_bool()).unwrap_or(false);
        let state = match v.get("status").and_then(|s| s.as_str()).unwrap_or("") {
            "completed" => PrState::Merged,
            "abandoned" => PrState::Closed,
            _ if draft => PrState::Draft,
            _ => PrState::Open,
        };
        Ok(PrInfo { number, state, url: format!("{}/pullrequest/{number}", self.web), checked_at })
    }

    fn parse_pr(&self, text: &str) -> Result<PrInfo> {
        self.pr(&serde_json::from_str(text.trim())?, 0)
    }

    /// The pull request made last in a list. Ok(None): there is none.
    fn parse_list(&self, text: &str, checked_at: u64) -> Result<Option<PrInfo>> {
        let v: serde_json::Value = serde_json::from_str(text.trim())?;
        let list = v.as_array().ok_or_else(|| anyhow!("az: resposta inesperada"))?;
        // Numbers only grow; the order of the list is not promised.
        list.iter().max_by_key(|pr| pr.get("pullRequestId").and_then(|n| n.as_u64())).map(|pr| self.pr(pr, checked_at)).transpose()
    }
}

/// `az` never stops to ask anything (no terminal is watching), installs nothing on its own and
/// keeps its notices to itself.
const AZ_ENV: [(&str, &str); 4] = [
    ("AZURE_EXTENSION_USE_DYNAMIC_INSTALL", "no"),
    ("AZURE_CORE_ONLY_SHOW_ERRORS", "true"),
    ("AZURE_CORE_NO_COLOR", "true"),
    // Only from WSL, where `az` may be the one of Windows: the others reach it too.
    ("WSLENV", "AZURE_EXTENSION_USE_DYNAMIC_INSTALL:AZURE_CORE_ONLY_SHOW_ERRORS:AZURE_CORE_NO_COLOR"),
];
const AZ_LIMIT: std::time::Duration = std::time::Duration::from_secs(60);
const NO_AZ: &str = "az não instalado";
/// Only what is read, in plain letters: other text comes in the system's own encoding.
const LIST_FIELDS: &str = "[].{pullRequestId:pullRequestId,status:status,isDraft:isDraft}";

/// What the program itself said in an error of `run_limited`.
fn said(e: &anyhow::Error) -> String {
    let text = e.to_string();
    text.split_once(" failed: ").map(|(_, s)| s.to_string()).unwrap_or(text)
}

/// Whether `az` failed because it is not there or not signed in: asking again right away, for
/// another branch or repository, would say the same.
pub fn not_ready(e: &anyhow::Error) -> bool {
    if e.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        return true;
    }
    let text = said(e).to_lowercase();
    text == NO_AZ || text.starts_with("env:") || ["az login", "az devops login", "login command", "requires the extension", "misspelled"].iter().any(|s| text.contains(s))
}

/// Title and lines of text of a pull request, from the commits it brings: a single one speaks
/// for itself; several are listed under the task's name.
fn describe(wt: &Location, base: &str, task: &str) -> (String, Vec<String>) {
    let log = exec::run(wt, "git", &["log", "--reverse", "--no-merges", "--format=%s%x1f%b%x1e", &format!("{base}..HEAD")]).unwrap_or_default();
    describe_log(&log, task)
}

fn describe_log(log: &str, task: &str) -> (String, Vec<String>) {
    let commits: Vec<(&str, &str)> = log.split('\u{1e}').filter_map(|c| c.trim_matches(['\r', '\n']).split_once('\u{1f}')).map(|(s, b)| (s.trim(), b.trim())).collect();
    let (title, body) = match commits[..] {
        [(subject, body)] if !subject.is_empty() => (subject.to_string(), body.to_string()),
        _ => (task.to_string(), commits.iter().map(|(s, _)| format!("* {s}")).collect::<Vec<_>>().join("\n")),
    };
    // Azure takes 400 and 4000 characters; a command line on Windows, about 8000 in all.
    let title: String = title.chars().take(200).collect();
    let body: String = body.chars().take(2000).collect();
    let mut lines: Vec<String> = body.lines().take(100).map(as_text).collect();
    if lines.is_empty() {
        lines.push(as_text(""));
    }
    (as_text(&title), lines)
}

/// Keeps `az` from reading a text as something else: "@name" would be a file to load and
/// "-name" an option.
fn as_text(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().replace("=@", "= @");
    if s.is_empty() || s.starts_with(['@', '-']) {
        format!(" {s}")
    } else {
        s
    }
}

/// The repository's `origin`, when it is on Azure DevOps.
pub fn origin(loc: &Location) -> Option<Repo> {
    parse_remote(&exec::run(loc, "git", &["remote", "get-url", "origin"]).ok()?)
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
        assert_eq!(own.web, "https://tfs.acme.com:8080/tfs/Main/Shop/_git/api");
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
    fn knows_what_az_needs() {
        let cloud = |r: &str| parse_remote(r).unwrap().cloud.map(|c| (c.organization, c.project, c.repository));
        let is = |o: &str, p: &str, r: &str| Some((o.to_string(), p.to_string(), r.to_string()));
        assert_eq!(cloud("https://acme@dev.azure.com/acme/My%20Shop/_git/api"), is("https://dev.azure.com/acme", "My Shop", "api"));
        assert_eq!(cloud("git@ssh.dev.azure.com:v3/acme/Loja%20S%C3%A3o/api"), is("https://dev.azure.com/acme", "Loja São", "api"));
        assert_eq!(cloud("https://acme.visualstudio.com/DefaultCollection/Shop/_git/api"), is("https://acme.visualstudio.com", "Shop", "api"));
        assert_eq!(cloud("https://dev.azure.com/acme/_git/api"), is("https://dev.azure.com/acme", "api", "api"));
        assert_eq!(cloud("https://tfs.acme.com/tfs/Main/Shop/_git/api"), None);
        assert_eq!(plain("100%"), "100%");
    }

    #[test]
    fn reads_what_az_says() {
        let r = parse_remote("https://dev.azure.com/acme/Shop/_git/api").unwrap();
        let state = |s: &str, draft: bool| r.parse_pr(&format!(r#"{{"pullRequestId":7,"status":"{s}","isDraft":{draft}}}"#)).unwrap().state;
        assert_eq!(state("active", false), PrState::Open);
        assert_eq!(state("active", true), PrState::Draft);
        assert_eq!(state("completed", false), PrState::Merged);
        assert_eq!(state("abandoned", true), PrState::Closed);
        assert_eq!(r.parse_list("[]", 5).unwrap(), None);
        let last = r.parse_list(r#"[{"pullRequestId":3,"status":"abandoned"},{"pullRequestId":9,"status":"active"}]"#, 5).unwrap().unwrap();
        assert_eq!((last.number, last.checked_at, last.url.as_str()), (9, 5, "https://dev.azure.com/acme/Shop/_git/api/pullrequest/9"));
        assert!(r.parse_list("", 5).is_err() && r.parse_list("{}", 5).is_err());
    }

    #[test]
    fn tells_a_missing_login_from_a_bad_moment() {
        let no = |s: &str| not_ready(&anyhow!("{s}"));
        assert!(no(NO_AZ) && no("az failed: env: 'az': No such file or directory"));
        assert!(no("az failed: ERROR: Before you can run Azure DevOps commands, you need to run the login command(az login if using AAD/MSA identity else az devops login if using PAT token) to setup credentials."));
        assert!(no("az failed: ERROR: 'repos' is misspelled or not recognized by the system."));
        assert!(!no("az failed: ERROR: TF401019: The Git repository does not exist") && !no("az did not answer in time"));
        assert!(!said(&anyhow!("az failed: no")).contains("failed"));
    }

    #[test]
    fn describes_from_the_commits() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(describe_log("Fix login\u{1f}Because:\r\n\r\n- of X\n\u{1e}\n", "Task"), ("Fix login".into(), v(&["Because:", " ", " - of X"])));
        assert_eq!(describe_log("One\u{1f}\u{1e}\nTwo\u{1f}b\u{1e}", "@Task"), (" @Task".into(), v(&["* One", "* Two"])));
        assert_eq!(describe_log("", "a=@b"), ("a= @b".into(), v(&[" "])));
    }

    /// With `az` first in the PATH (a stand-in that prints its arguments as JSON will do):
    /// RAYA_AZ_REPO=<folder> cargo test -- --ignored opens_with_az --nocapture
    #[test]
    #[ignore]
    fn opens_with_az() {
        let path = std::env::var("RAYA_AZ_REPO").unwrap();
        let loc = if cfg!(windows) { Location::Windows { path } } else { Location::Local { path } };
        let r = origin(&loc).unwrap();
        println!("open: {}", r.open_pr(&loc, "raya/x", "main", "Tarefa \"às\" 100% & <ok> ^ | %PATH%"));
        println!("newest: {:?}", r.newest(&loc, "raya/x", 1));
    }

    #[test]
    fn a_secret_in_the_remote_stays_out_of_the_pages() {
        let r = parse_remote("https://me:t0ken@dev.azure.com/acme/Shop/_git/api").unwrap();
        assert!(!r.web.contains("t0ken") && !r.create_page("a", "b").contains("t0ken"));
    }

    #[test]
    fn builds_the_addresses() {
        let r = parse_remote("https://dev.azure.com/acme/Shop/_git/api").unwrap();
        assert_eq!(
            r.create_page("raya/página&x", "main"),
            "https://dev.azure.com/acme/Shop/_git/api/pullrequestcreate?sourceRef=raya%2Fp%C3%A1gina%26x&targetRef=main"
        );
    }
}
