//! Finding peers on a Tailscale tailnet: `tailscale status --json` names every machine, its addresses,
//! tags, owner and whether it is online. A daemon listens on its own tailnet address and dials the
//! machines a filter picks, on the team's port. Tailscale's own coordination finds the machines and
//! carries the connections; no ledger data passes through anything of Tailscale's but the tunnel.

use client::{Env, Error, Result};
use serde_json::Value as Json;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Which tailnet machines are peers. At least one list is set; a machine matching any is picked.
#[derive(Clone, Debug, Default)]
pub(crate) struct Filter {
    /// Tags, as `tag:ratchet`.
    pub(crate) tags: Vec<String>,
    /// Machine names as the tailnet's DNS gives them, as `dev-laptop`. Not the host name a machine reports
    /// of itself, which any machine can set to anything.
    pub(crate) hosts: Vec<String>,
    /// Owners' login names, as `someone@example.com`.
    pub(crate) users: Vec<String>,
}

impl Filter {
    pub(crate) fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.hosts.is_empty() && self.users.is_empty()
    }
}

/// `tailscale status --json`, from the binary named, given ten seconds.
pub(crate) fn status(bin: &str, env: &Env) -> Result<Json> {
    let mut child = Command::new(bin)
        .args(["status", "--json"])
        .env_clear()
        .envs(&env.vars)
        .current_dir(&env.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            Error::new(format!(
                "can't run `{bin}`: {e}. Set [serve] tailscale, or RATCHET_TAILSCALE, to its path"
            ))
        })?;
    let reader = child.stdout.take().map(|mut o| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = std::io::Read::read_to_end(&mut o, &mut buf);
            buf
        })
    });
    let until = Instant::now() + Duration::from_secs(10);
    let code = loop {
        if let Some(code) = child.try_wait()? {
            break code;
        }
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::new(format!(
                "`{bin} status --json` took more than ten seconds"
            )));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let out = reader.and_then(|r| r.join().ok()).unwrap_or_default();
    if !code.success() {
        return Err(Error::new(format!("`{bin} status --json` failed ({code})")));
    }
    serde_json::from_slice(&out).map_err(|e| {
        Error::new(format!(
            "`{bin} status --json` gave something that isn't JSON: {e}"
        ))
    })
}

fn ips(node: &Json) -> Vec<String> {
    node.get("TailscaleIPs")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// An address and port, with brackets around an IPv6 address.
fn with_port(ip: &str, port: u16) -> String {
    if ip.contains(':') {
        format!("[{ip}]:{port}")
    } else {
        format!("{ip}:{port}")
    }
}

/// The first address, IPv4 before IPv6.
fn first_ip(node: &Json) -> Option<String> {
    let all = ips(node);
    all.iter()
        .find(|i| !i.contains(':'))
        .or_else(|| all.first())
        .cloned()
}

/// Where this machine listens: its own tailnet address.
pub(crate) fn self_addr(status: &Json, port: u16) -> Result<String> {
    status
        .get("Self")
        .and_then(first_ip)
        .map(|ip| with_port(&ip, port))
        .ok_or_else(|| {
            Error::new("`tailscale status` names no address of this machine: is it logged in?")
        })
}

fn short_host(node: &Json) -> String {
    let dns = node.get("DNSName").and_then(Json::as_str).unwrap_or("");
    dns.split('.').next().unwrap_or("").to_ascii_lowercase()
}

/// The online machines the filter picks, as `address:port`, in the order of their addresses.
pub(crate) fn peers(status: &Json, filter: &Filter, port: u16) -> Vec<String> {
    let users = status.get("User");
    let mut out: Vec<String> = Vec::new();
    let Some(nodes) = status.get("Peer").and_then(Json::as_object) else {
        return out;
    };
    for node in nodes.values() {
        if node.get("Online").and_then(Json::as_bool) != Some(true) {
            continue;
        }
        let tags: Vec<&str> = node
            .get("Tags")
            .and_then(Json::as_array)
            .map(|a| a.iter().filter_map(Json::as_str).collect())
            .unwrap_or_default();
        let login = node
            .get("UserID")
            .map(|id| match id {
                Json::Number(n) => n.to_string(),
                other => other.as_str().unwrap_or("").to_string(),
            })
            .and_then(|id| users.and_then(|u| u.get(&id)))
            .and_then(|u| u.get("LoginName"))
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let picked = filter.tags.iter().any(|t| tags.contains(&t.as_str()))
            || filter.hosts.iter().any(|h| {
                let name = short_host(node);
                !name.is_empty() && h.to_ascii_lowercase() == name
            })
            || filter
                .users
                .iter()
                .any(|u| !login.is_empty() && u.to_ascii_lowercase() == login);
        if picked && let Some(ip) = first_ip(node) {
            out.push(with_port(&ip, port));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;
    use serde_json::json;

    fn tailnet() -> Json {
        json!({
            "Self": { "HostName": "me", "TailscaleIPs": ["100.64.0.1", "fd7a::1"], "Online": true },
            "Peer": {
                "nodekey:a": { "HostName": "Laptop-A", "DNSName": "laptop-a.example.ts.net.",
                    "TailscaleIPs": ["100.64.0.2"], "Online": true, "UserID": 7 },
                "nodekey:b": { "HostName": "build", "DNSName": "build.example.ts.net.",
                    "TailscaleIPs": ["fd7a::3"], "Online": true, "Tags": ["tag:ratchet"], "UserID": 8 },
                "nodekey:c": { "HostName": "asleep", "TailscaleIPs": ["100.64.0.4"], "Online": false,
                    "Tags": ["tag:ratchet"] },
                "nodekey:d": { "HostName": "printer", "TailscaleIPs": ["100.64.0.5"], "Online": true }
            },
            "User": { "7": { "LoginName": "Someone@Example.com" }, "8": { "LoginName": "tagged-devices" } }
        })
    }

    #[test]
    fn picks_by_tag_host_or_owner_and_only_online() {
        let t = tailnet();
        let by_tag = Filter {
            tags: vec!["tag:ratchet".into()],
            ..Filter::default()
        };
        assert_eq!(peers(&t, &by_tag, 7417), vec!["[fd7a::3]:7417"]);
        let by_host = Filter {
            hosts: vec!["laptop-a".into()],
            ..Filter::default()
        };
        assert_eq!(peers(&t, &by_host, 7417), vec!["100.64.0.2:7417"]);
        let by_user = Filter {
            users: vec!["someone@example.com".into()],
            ..Filter::default()
        };
        assert_eq!(peers(&t, &by_user, 1), vec!["100.64.0.2:1"]);
        assert!(
            peers(
                &t,
                &Filter {
                    hosts: vec!["asleep".into()],
                    ..Filter::default()
                },
                1
            )
            .is_empty()
        );
        // `printer` names itself so, but its tailnet DNS name isn't: a host filter doesn't pick it.
        let spoof = Filter {
            hosts: vec!["printer".into()],
            ..Filter::default()
        };
        assert!(peers(&t, &spoof, 1).is_empty());
        assert_eq!(self_addr(&t, 7417).unwrap(), "100.64.0.1:7417");
    }
}
