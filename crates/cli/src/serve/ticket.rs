//! An iroh peer's address as text, to paste into a team's chat: `iroh:<node id>`, the node id in hex as
//! `serve status` shows it, and after a `.` the ways to reach it (direct addresses, a relay), packed and
//! written in lowercase base32. It holds no characters a shell or a chat treats specially (no `?`, `&`, `[`,
//! `]` or spaces), and it is ours, so it doesn't change when iroh's own ticket encoding does.
//!
//! The packed part is a version byte (1), then records: `4` and an IPv4 address and port (6 bytes), `6` and
//! an IPv6 address and port (18 bytes), `r` and a relay's URL (a length byte and its bytes). A node id
//! alone is dialable only with discovery, or by waiting for that node to dial.
//!
//! A ticket says where a machine is, never who: whoever dials it must still prove membership, and so must
//! the machine that answers (see [`super::peer`]).
//!
//! Also `[serve.iroh]`'s settings, which a build without iroh still reads, to say what it can't do.
#![cfg_attr(
    not(feature = "iroh"),
    allow(dead_code, reason = "a build without iroh only reads tickets")
)]

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

const PREFIX: &str = "iroh:";
const VERSION: u8 = 1;
/// The most addresses a ticket may carry, and the longest one.
const ADDRS: usize = 16;
const TEXT_LIMIT: usize = 2048;
const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Where an iroh node is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ticket {
    /// Its node id: an Ed25519 public key, which the QUIC handshake proves the other end holds.
    pub(crate) node: [u8; 32],
    /// Its direct addresses, UDP.
    pub(crate) addrs: Vec<SocketAddr>,
    /// The relay it is reachable through, if it uses one.
    pub(crate) relay: Option<String>,
}

/// Whether a peer's address is iroh's rather than TCP's.
pub(crate) fn is_iroh(addr: &str) -> bool {
    addr.starts_with(PREFIX)
}

fn lower_hex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    client::hex::decode(s).and_then(|b| b.try_into().ok())
}

fn symbol(v: u32) -> char {
    char::from(ALPHABET.get((v & 31) as usize).copied().unwrap_or(b'a'))
}

fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in bytes {
        acc = (acc << 8) | u32::from(*b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(symbol(acc >> bits));
        }
        acc &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(symbol(acc << (5 - bits)));
    }
    out
}

/// Bytes read from the front.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Some(head)
    }
}

fn unbase32(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = ALPHABET.iter().position(|a| *a == c)?;
        acc = (acc << 5) | u32::try_from(v).ok()?;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((acc >> bits) & 0xff).ok()?);
        }
        acc &= (1 << bits) - 1;
    }
    // What is left over is padding: fewer than a byte's bits, all zero.
    (bits < 5 && acc == 0).then_some(out)
}

impl Ticket {
    /// The node id in hex, as `serve status` shows it.
    pub(crate) fn node_hex(&self) -> String {
        client::hex::encode(&self.node)
    }

    /// `iroh:<node id>`, without the ways to reach it.
    pub(crate) fn short(&self) -> String {
        format!("{PREFIX}{}", self.node_hex())
    }

    /// The ticket as text.
    pub(crate) fn text(&self) -> String {
        if self.addrs.is_empty() && self.relay.is_none() {
            return self.short();
        }
        let mut packed = vec![VERSION];
        for a in &self.addrs {
            match a.ip() {
                IpAddr::V4(ip) => {
                    packed.push(b'4');
                    packed.extend_from_slice(&ip.octets());
                }
                IpAddr::V6(ip) => {
                    packed.push(b'6');
                    packed.extend_from_slice(&ip.octets());
                }
            }
            packed.extend_from_slice(&a.port().to_be_bytes());
        }
        if let Some(r) = &self.relay
            && let Ok(len) = u8::try_from(r.len())
        {
            packed.push(b'r');
            packed.push(len);
            packed.extend_from_slice(r.as_bytes());
        }
        format!("{}.{}", self.short(), base32(&packed))
    }

    /// Reads `iroh:<node id>` or `iroh:<node id>.<packed>`.
    pub(crate) fn parse(text: &str) -> Result<Ticket, String> {
        let bad =
            |why: &str| format!("not an iroh ticket ({why}): `ratchet serve ticket` prints one");
        let text = text.trim();
        if text.len() > TEXT_LIMIT {
            return Err(bad("too long"));
        }
        let rest = text
            .strip_prefix(PREFIX)
            .ok_or_else(|| bad("it starts with `iroh:`"))?;
        let (id, packed) = match rest.split_once('.') {
            Some((id, p)) => (id, Some(p)),
            None => (rest, None),
        };
        let node = lower_hex(id).ok_or_else(|| bad("a node id is 64 lowercase hex digits"))?;
        let mut t = Ticket {
            node,
            addrs: Vec::new(),
            relay: None,
        };
        let Some(packed) = packed else {
            return Ok(t);
        };
        let bytes = unbase32(packed).ok_or_else(|| bad("its addresses aren't base32"))?;
        let mut r = Bytes(&bytes);
        let early = || bad("its addresses end early");
        if r.take(1) != Some(&[VERSION]) {
            return Err(bad("a version this ratchet doesn't know"));
        }
        while let Some(tag) = r.take(1).and_then(|t| t.first().copied()) {
            match tag {
                b'4' => {
                    let b: [u8; 6] = r
                        .take(6)
                        .and_then(|b| b.try_into().ok())
                        .ok_or_else(early)?;
                    let [a, b2, c, d, p1, p2] = b;
                    t.addrs.push(SocketAddr::new(
                        IpAddr::V4(Ipv4Addr::new(a, b2, c, d)),
                        u16::from_be_bytes([p1, p2]),
                    ));
                }
                b'6' => {
                    let ip: [u8; 16] = r
                        .take(16)
                        .and_then(|b| b.try_into().ok())
                        .ok_or_else(early)?;
                    let port: [u8; 2] = r
                        .take(2)
                        .and_then(|b| b.try_into().ok())
                        .ok_or_else(early)?;
                    t.addrs.push(SocketAddr::new(
                        IpAddr::V6(Ipv6Addr::from(ip)),
                        u16::from_be_bytes(port),
                    ));
                }
                b'r' => {
                    let len = r
                        .take(1)
                        .and_then(|l| l.first().copied())
                        .ok_or_else(early)?;
                    let url = std::str::from_utf8(r.take(usize::from(len)).ok_or_else(early)?)
                        .map_err(|_| bad("a relay that isn't text"))?;
                    if !(url.starts_with("https://") || url.starts_with("http://"))
                        || t.relay.is_some()
                    {
                        return Err(bad("a relay that isn't one URL"));
                    }
                    t.relay = Some(url.to_string());
                }
                _ => return Err(bad("a record this ratchet doesn't know")),
            }
            if t.addrs.len() > ADDRS {
                return Err(bad("too many addresses"));
            }
        }
        Ok(t)
    }

    /// What it says, for a person to check before or after pasting it.
    pub(crate) fn describe(&self) -> String {
        let addrs = if self.addrs.is_empty() {
            "no direct addresses".to_string()
        } else {
            self.addrs
                .iter()
                .map(SocketAddr::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!(
            "node {}; {addrs}; {}",
            self.node_hex(),
            self.relay
                .as_ref()
                .map_or_else(|| "no relay".to_string(), |r| format!("relay {r}"))
        )
    }
}

/// Which relays the iroh endpoint uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Relay {
    /// None: peers reach this machine only at its direct addresses.
    None,
    /// iroh's public relays, which n0 runs.
    Default,
    /// A team's own.
    Url(String),
}

/// `[serve.iroh]`: how the iroh endpoint binds and what it may contact.
#[derive(Clone, Debug)]
pub(crate) struct Settings {
    /// The UDP addresses the endpoint binds; none: every interface, on the team's port.
    pub(crate) bind: Vec<String>,
    pub(crate) relay: Relay,
    /// Publish this node's addresses to n0's DNS (pkarr), and look peers' node ids up there.
    pub(crate) discovery: bool,
    /// Ask the router to forward a port (UPnP, NAT-PMP, PCP).
    pub(crate) portmap: bool,
    /// Addresses this machine is reachable at that it can't see itself, as a forwarded port.
    pub(crate) external: Vec<String>,
}

impl Settings {
    /// For one connection made by hand: on loopback when every address it dials is, else every
    /// interface, on any port; no relay but the ticket's, no discovery, no port mapping.
    pub(crate) fn dialing(to: &Ticket) -> Settings {
        let local = !to.addrs.is_empty() && to.addrs.iter().all(|a| a.ip().is_loopback());
        Settings {
            bind: if local {
                vec!["127.0.0.1:0".into()]
            } else {
                Vec::new()
            },
            relay: to.relay.clone().map_or(Relay::None, Relay::Url),
            discovery: false,
            portmap: false,
            external: Vec::new(),
        }
    }

    /// `relay` as `ratchet.toml` writes it.
    pub(crate) fn relay_text(&self) -> String {
        match &self.relay {
            Relay::None => "none".into(),
            Relay::Default => "default".into(),
            Relay::Url(u) => u.clone(),
        }
    }

    /// Reads `[serve.iroh]`.
    pub(crate) fn read(table: Option<&toml::Table>) -> std::result::Result<Settings, String> {
        let get = |name: &str| table.and_then(|t| t.get(name));
        let strings = |name: &str| -> Vec<String> {
            match get(name) {
                Some(toml::Value::String(s)) => vec![s.clone()],
                Some(toml::Value::Array(a)) => a
                    .iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect(),
                _ => Vec::new(),
            }
        };
        let relay = match get("relay").and_then(toml::Value::as_str).unwrap_or("none") {
            "" | "none" => Relay::None,
            "default" => Relay::Default,
            u if u.starts_with("https://") || u.starts_with("http://") => Relay::Url(u.to_string()),
            other => {
                return Err(format!(
                    "[serve.iroh] relay = \"{other}\": \"none\", \"default\" (iroh's public relays) or a relay's URL"
                ));
            }
        };
        let discovery = match get("discovery")
            .and_then(toml::Value::as_str)
            .unwrap_or("none")
        {
            "" | "none" => false,
            "n0" => true,
            other => {
                return Err(format!(
                    "[serve.iroh] discovery = \"{other}\": \"none\", or \"n0\" (n0's DNS and pkarr)"
                ));
            }
        };
        Ok(Settings {
            bind: strings("bind"),
            relay,
            discovery,
            portmap: get("portmap")
                .and_then(toml::Value::as_bool)
                .unwrap_or(false),
            external: strings("external"),
        })
    }
}

/// How an address shows in a status line: an iroh ticket by its node id alone.
pub(crate) fn shown(addr: &str) -> String {
    match Ticket::parse(addr) {
        Ok(t) if is_iroh(addr) => t.short(),
        _ => addr.to_string(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_reads_back_as_written() {
        let t = Ticket {
            node: [7u8; 32],
            addrs: vec![
                "192.168.1.5:7417".parse().unwrap(),
                "[fd7a::3]:7417".parse().unwrap(),
                "127.0.0.1:1".parse().unwrap(),
            ],
            relay: Some("https://relay.example.org./".into()),
        };
        let text = t.text();
        assert!(
            text.starts_with(&format!("iroh:{}.", "07".repeat(32))),
            "{text}"
        );
        assert!(
            text.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b':' || b == b'.'),
            "{text}"
        );
        assert_eq!(Ticket::parse(&text).unwrap(), t);
        assert_eq!(shown(&text), format!("iroh:{}", "07".repeat(32)));
        let bare = Ticket {
            node: [9u8; 32],
            addrs: Vec::new(),
            relay: None,
        };
        assert_eq!(bare.text(), format!("iroh:{}", "09".repeat(32)));
        assert_eq!(Ticket::parse(&bare.text()).unwrap(), bare);
        for n in 0..40 {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + 11) as u8).collect();
            assert_eq!(unbase32(&base32(&bytes)).unwrap(), bytes);
        }
    }

    #[test]
    fn what_isnt_a_ticket_is_refused() {
        let id = "ab".repeat(32);
        for bad in [
            "127.0.0.1:7417".to_string(),
            "iroh:".to_string(),
            format!("iroh:{}", "AB".repeat(32)),
            format!("iroh:{}", "ab".repeat(31)),
            format!("iroh:{id}.!!"),
            format!("iroh:{id}.{}", base32(&[2])),
            format!("iroh:{id}.{}", base32(&[1, b'4', 1, 2])),
            format!("iroh:{id}.{}", base32(&[1, b'x'])),
            format!("iroh:{id}.{}", base32(&[1, b'r', 3, b'f', b't', b'p'])),
        ] {
            assert!(Ticket::parse(&bad).is_err(), "{bad}");
        }
        assert!(Ticket::parse(&format!("iroh:{id}")).is_ok());
        assert!(is_iroh(&format!("iroh:{id}")) && !is_iroh("host:7417"));
    }
}
