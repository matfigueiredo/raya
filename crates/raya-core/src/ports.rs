//! Local dev servers: which ports are listening, and whether one answers.

use crate::exec::{hidden, wsl_sh};
use crate::journal::output;
use std::collections::BTreeSet;
use std::net::{SocketAddr, TcpStream};
use std::process::Command;
use std::time::Duration;

/// Ports Windows itself or common background apps keep open; never a dev server.
const NOISE: &[u16] = &[3389, 5040, 5357, 5939, 6463, 7680, 8834, 9012];

/// Whether something answers on `port` on this machine. WSL 2 forwards its
/// listening ports to Windows' localhost, so on Windows this covers both sides.
pub fn port_open(port: u16) -> bool {
    let timeout = Duration::from_millis(400);
    let v4 = SocketAddr::from(([127, 0, 0, 1], port));
    let v6 = SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], port));
    TcpStream::connect_timeout(&v4, timeout).is_ok() || TcpStream::connect_timeout(&v6, timeout).is_ok()
}

/// Listening TCP ports that look like dev servers (3000–9999), on this machine and in the
/// given WSL distros.
pub fn listening_ports(distros: &[String]) -> Vec<u16> {
    let mut found = BTreeSet::new();
    if cfg!(windows) {
        for proto in ["TCP", "TCPv6"] {
            if let Ok(out) = output("open ports", hidden(Command::new("netstat")).args(["-an", "-p", proto])) {
                collect_netstat(&String::from_utf8_lossy(&out.stdout), &mut found);
            }
        }
    } else if let Ok(out) = output("open ports", Command::new("ss").args(["-ltnH"])) {
        collect_ss(&String::from_utf8_lossy(&out.stdout), &mut found);
    }
    for distro in distros {
        if let Ok(text) = wsl_sh("open ports", distro, "ss -ltnH 2>/dev/null", &[]) {
            collect_ss(&text, &mut found);
        }
    }
    found.into_iter().filter(|p| (3000..=9999).contains(p) && !NOISE.contains(p)).collect()
}

fn port_of(addr: &str) -> Option<u16> {
    addr.rsplit(':').next().and_then(|p| p.parse().ok())
}

/// `netstat -an`: a listening socket has no remote end (`0.0.0.0:0` or `[::]:0`).
/// The state column is not used: Windows translates it ("LISTENING", "ABHÖREN", ...).
fn collect_netstat(text: &str, into: &mut BTreeSet<u16>) {
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3 && cols[0] == "TCP" && matches!(cols[2], "0.0.0.0:0" | "[::]:0" | "*:*") {
            if let Some(port) = port_of(cols[1]) {
                into.insert(port);
            }
        }
    }
}

/// `ss -ltnH`: State Recv-Q Send-Q Local:Port Peer:Port.
fn collect_ss(text: &str, into: &mut BTreeSet<u16>) {
    for line in text.lines() {
        if let Some(port) = line.split_whitespace().nth(3).and_then(port_of) {
            into.insert(port);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_netstat_in_any_language() {
        let mut found = BTreeSet::new();
        collect_netstat(
            "  TCP    0.0.0.0:3000           0.0.0.0:0              LISTENING\n  TCP    [::1]:5173             [::]:0                 ABH\u{d6}REN\n  TCP    127.0.0.1:50000        127.0.0.1:3000         ESTABLISHED\n  Proto  Local Address          Foreign Address        State",
            &mut found,
        );
        assert_eq!(found.into_iter().collect::<Vec<_>>(), vec![3000, 5173]);
    }

    #[test]
    fn reads_ss() {
        let mut found = BTreeSet::new();
        collect_ss("LISTEN 0      511          0.0.0.0:3101      0.0.0.0:*\nLISTEN 0 4096 [::]:8080 [::]:*", &mut found);
        assert_eq!(found.into_iter().collect::<Vec<_>>(), vec![3101, 8080]);
    }
}
