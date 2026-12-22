//! Azure DevOps: its repositories told apart by their address, and the page where a pull
//! request is created. The browser signs in; no login goes through Raya.

use crate::model::Location;

/// A repository on Azure DevOps (the cloud, or a company's own server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    /// Its page: `https://dev.azure.com/org/project/_git/repo`.
    pub web: String,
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
        return Some(Repo { web: format!("https://dev.azure.com/{}/{}/_git/{}", clean(org), clean(project), clean(repo)) });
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
    Some(Repo { web: format!("{base}/{project}/_git/{repo}") })
}

impl Repo {
    /// The page that creates a pull request, with both branches filled in.
    pub fn create_page(&self, branch: &str, base: &str) -> String {
        format!("{}/pullrequestcreate?sourceRef={}&targetRef={}", self.web, query(branch), query(base))
    }
}

/// The repository's `origin`, when it is on Azure DevOps.
pub fn origin(loc: &Location) -> Option<Repo> {
    parse_remote(&crate::exec::run(loc, "git", &["remote", "get-url", "origin"]).ok()?)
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
