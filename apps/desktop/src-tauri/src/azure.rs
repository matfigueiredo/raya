//! Talking to Azure DevOps: opening a pull request and reading its state, with the login Git
//! has. Whatever goes wrong here is not an error for the user: the browser's page is the way out.

use raya_core::azure::{self, Login, Repo};
use raya_core::{Location, PrInfo};
use std::time::Duration;

/// Sends one request and answers (status, text). None: no answer.
fn send(url: String, login: Login, body: Option<String>) -> Option<(u16, String)> {
    // Its own thread and runtime: called from async commands and from the pull request worker
    // alike, and waiting for it must not take the app's runtime (a single thread on some PCs).
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?.block_on(async move {
            crate::voice::ensure_tls();
            // No redirects: without access Azure sends to its sign-in page.
            let client = reqwest::Client::builder().timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).build().ok()?;
            let req = match body {
                Some(b) => client.post(url).header("Content-Type", "application/json").body(b),
                None => client.get(url),
            };
            // Git's credential manager gives an access token (a JWT) or a personal token.
            let req = if login.secret.starts_with("eyJ") { req.bearer_auth(&login.secret) } else { req.basic_auth(&login.user, Some(&login.secret)) };
            let res = req.header("Accept", "application/json").send().await.ok()?;
            let status = res.status().as_u16();
            Some((status, res.text().await.ok()?))
        })
    })
    .join()
    .ok()
    .flatten()
}

/// The newest pull request of a branch. Err: could not be asked.
pub fn newest(repo: &Repo, login: &Login, branch: &str, now: u64) -> Result<Option<PrInfo>, ()> {
    match send(repo.newest_api(branch), login.clone(), None) {
        Some((200, text)) => repo.parse_newest(&text, now).map_err(|_| ()),
        _ => Err(()),
    }
}

/// Opens a pull request for a branch already pushed and answers its page; when that is not
/// possible from here, the page where the user creates it.
pub fn open(wt: &Location, repo: &Repo, branch: &str, base: &str, title: &str) -> String {
    let by_hand = repo.create_page(branch, base);
    let Some(login) = azure::login(wt, repo) else { return by_hand };
    let (title, description) = azure::describe(wt, base, title);
    let body = serde_json::json!({
        "sourceRefName": format!("refs/heads/{branch}"),
        "targetRefName": format!("refs/heads/{base}"),
        "title": title,
        "description": description,
    });
    match send(repo.create_api(), login.clone(), Some(body.to_string())) {
        Some((200 | 201, text)) => repo.parse_created(&text).map(|pr| pr.url).unwrap_or(by_hand),
        // Opened before: the push already took the new commits to it.
        Some((409, _)) => match send(repo.active_api(branch, base), login, None) {
            Some((200, text)) => repo.parse_newest(&text, 0).ok().flatten().map(|pr| pr.url).unwrap_or(by_hand),
            _ => by_hand,
        },
        _ => by_hand,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::mpsc;

    /// A stand-in for Azure: answers each request in turn and tells what it was asked.
    fn server(answers: Vec<(&'static str, &'static str)>) -> (Repo, mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for (status, body) in answers {
                let (mut s, _) = listener.accept().unwrap();
                let mut got = Vec::new();
                let mut buf = [0; 4096];
                loop {
                    let n = s.read(&mut buf).unwrap();
                    got.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    let done = text.split_once("\r\n\r\n").is_some_and(|(head, rest)| {
                        let len = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length: ").and_then(|v| v.parse::<usize>().ok()));
                        rest.len() >= len.unwrap_or(0)
                    });
                    if n == 0 || done {
                        break;
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&got).to_string());
                write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nLocation: /signin\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            }
        });
        (azure::parse_remote(&format!("http://me:t0ken@127.0.0.1:{port}/tfs/Shop/_git/api")).unwrap(), rx)
    }

    fn here() -> Location {
        let path = std::env::temp_dir().to_string_lossy().to_string();
        if cfg!(windows) {
            Location::Windows { path }
        } else {
            Location::Local { path }
        }
    }

    #[test]
    fn opens_a_pull_request() {
        let (repo, asked) = server(vec![("201 Created", r#"{"pullRequestId":7,"status":"active"}"#)]);
        assert!(open(&here(), &repo, "raya/x", "main", "My task").ends_with("/tfs/Shop/_git/api/pullrequest/7"));
        let got = asked.recv().unwrap();
        assert!(got.starts_with("POST /tfs/Shop/_apis/git/repositories/api/pullrequests?api-version=5.0 "), "{got}");
        assert!(got.contains("Basic bWU6dDBrZW4="), "{got}");
        assert!(got.contains(r#""sourceRefName":"refs/heads/raya/x""#) && got.contains(r#""title":"My task""#), "{got}");
    }

    #[test]
    fn finds_the_one_opened_before() {
        let (repo, asked) = server(vec![("409 Conflict", "{}"), ("200 OK", r#"{"value":[{"pullRequestId":3,"status":"active"}]}"#)]);
        assert!(open(&here(), &repo, "raya/x", "main", "T").ends_with("/pullrequest/3"));
        asked.recv().unwrap();
        assert!(asked.recv().unwrap().starts_with("GET /tfs/Shop/_apis/git/repositories/api/pullrequests?searchCriteria.sourceRefName=refs%2Fheads%2Fraya%2Fx&searchCriteria.targetRefName=refs%2Fheads%2Fmain&searchCriteria.status=active"));
    }

    #[test]
    fn falls_back_to_the_browser() {
        for answer in [("302 Found", ""), ("401 Unauthorized", ""), ("203 Non-Authoritative", "<html>"), ("200 OK", "<html>"), ("400 Bad Request", "{}")] {
            let (repo, _asked) = server(vec![answer]);
            let url = open(&here(), &repo, "raya/x", "main", "T");
            assert!(url.ends_with("/pullrequestcreate?sourceRef=raya%2Fx&targetRef=main") && !url.contains("t0ken"), "{url}");
        }
        let (repo, asked) = server(vec![("302 Found", "")]);
        assert!(newest(&repo, &Login { user: String::new(), secret: "eyJx".into() }, "a", 1).is_err());
        assert!(asked.recv().unwrap().contains("Bearer eyJx"));
    }
}
