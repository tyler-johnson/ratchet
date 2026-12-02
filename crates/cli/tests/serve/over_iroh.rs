//! `ratchet serve` over iroh: daemons in this process reaching each other by node id, on loopback only,
//! with no relay, no discovery and no port mapping, so nothing outside this machine is contacted.

use super::*;
use iroh::endpoint::{Connection, PortmapperConfig, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, TransportAddr};
use std::net::{SocketAddr, UdpSocket};

const ALPN: &[u8] = b"ratchet/serve/1";

/// A daemon's arguments for serving iroh alone, bound at `bind`.
fn args<'a>(bind: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    let mut v = vec![
        "--transport",
        "iroh",
        "--iroh-bind",
        bind,
        "--remote",
        "",
        "--for",
        "120",
    ];
    v.extend_from_slice(more);
    v
}

/// A loopback UDP address nothing is bound at.
fn free_udp() -> String {
    let s = UdpSocket::bind("127.0.0.1:0").unwrap();
    s.local_addr().unwrap().to_string()
}

/// Waits for a daemon to be up on iroh, and returns its ticket.
fn ticket(who: &Who, dir: &Path) -> String {
    let mut out = String::new();
    wait("the daemon's iroh endpoint", || {
        let s = status(who, dir);
        if s["running"] == true
            && let Some(t) = s["iroh"]["ticket"].as_str()
        {
            out = t.to_string();
            return true;
        }
        false
    });
    out
}

/// [`wait`], saying what each daemon's status was when it timed out.
fn watch(what: &str, daemons: &[(&Who, &Path)], mut done: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(40);
    while Instant::now() < until {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let said: Vec<String> = daemons
        .iter()
        .map(|(who, dir)| status_text(who, dir))
        .collect();
    panic!("timed out waiting: {what}\n{}", said.join("\n--\n"));
}

fn node(who: &Who, dir: &Path) -> String {
    status(who, dir)["iroh"]["id"].as_str().unwrap().to_string()
}

fn peer_field(who: &Who, dir: &Path, field: &str) -> Vec<String> {
    status(who, dir)["peers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p[field].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn two_daemons_gossip_over_iroh() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let ha = start(&t.dev_a, a, &args("127.0.0.1:0", &[]));
    let ta = ticket(&t.dev_a, a);
    let a_node = node(&t.dev_a, a);
    assert!(ta.starts_with(&format!("iroh:{a_node}.")), "{ta}");
    // No TCP: nothing listens there.
    assert!(status(&t.dev_a, a)["listen"].is_null());
    let hb = start(&t.dev_b, b, &args("127.0.0.1:0", &["--peer", &ta]));
    watch(
        "both ends to connect over iroh",
        &[(&t.dev_a, a), (&t.dev_b, b)],
        || peers(&t.dev_a, a) == ["dev/b"] && peers(&t.dev_b, b) == ["dev/a"],
    );
    let b_node = node(&t.dev_b, b);
    assert_eq!(peer_field(&t.dev_b, b, "transport"), ["iroh"]);
    assert_eq!(
        peer_field(&t.dev_b, b, "node"),
        std::slice::from_ref(&a_node)
    );
    assert_eq!(
        peer_field(&t.dev_a, a, "node"),
        std::slice::from_ref(&b_node)
    );
    let remote_before = Team::store_tree(&t.remote);

    let p = propose_local(&t, &t.dev_a, "src/one.txt");
    watch(
        "b to hold a's proposal",
        &[(&t.dev_a, a), (&t.dev_b, b)],
        || paths(a).is_subset(&paths(b)),
    );
    t.dev_b.ok(b, &["approve", &p]);
    watch(
        "a to hold b's approval",
        &[(&t.dev_a, a), (&t.dev_b, b)],
        || paths(b).is_subset(&paths(a)),
    );
    assert_eq!(paths(a), paths(b));
    assert_eq!(Team::store_tree(&t.remote), remote_before);

    let text = status_text(&t.dev_b, b);
    assert!(
        text.contains(&format!(
            "peer dev/a at iroh:{a_node} (dialed, over iroh, node {a_node})"
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("iroh: node {b_node}, relay none, discovery none")),
        "{text}"
    );
    stop(&t.dev_b, b, hb);
    let out = stop(&t.dev_a, a, ha);
    assert!(out.contains("connected over iroh"), "{out}");
}

#[test]
fn tcp_and_iroh_serve_side_by_side() {
    let t = Team::new(|s| s);
    let (a, b, c) = (&t.a, &t.b, &t.c);
    // a listens on both; b reaches it by TCP alone, and ci's machine (c) by iroh alone.
    let ha = start(
        &t.dev_a,
        a,
        &[
            "--transport",
            "tcp,iroh",
            "--listen",
            "127.0.0.1:0",
            "--iroh-bind",
            "127.0.0.1:0",
            "--remote",
            "",
            "--for",
            "120",
        ],
    );
    let tcp = listening(&t.dev_a, a);
    let ta = ticket(&t.dev_a, a);
    let hb = start(
        &t.dev_b,
        b,
        &["--peer", &tcp, "--remote", "", "--for", "120"],
    );
    let hc = start(&t.ci, c, &args("127.0.0.1:0", &["--peer", &ta]));
    wait("a to have both", || peers(&t.dev_a, a).len() == 2);
    let s = status(&t.dev_a, a);
    let mut by: Vec<(String, String)> = s["peers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["seat"].as_str().unwrap().to_string(),
                p["transport"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    by.sort();
    assert!(
        by.contains(&("dev/b".to_string(), "tcp".to_string()))
            && by.iter().filter(|(_, t)| t == "iroh").count() == 1,
        "{by:?}"
    );
    assert_eq!(s["transports"], json!({ "tcp": true, "iroh": true }));
    // What b proposes reaches c through a: over TCP, then over iroh.
    git(b, &["checkout", "--quiet", "-B", "work", "origin/main"]);
    write(&b.join("src/b.txt"), "from b\n");
    git(b, &["add", "."]);
    git(b, &["commit", "--quiet", "-m", "b"]);
    let p = id_after(&t.dev_b.ok(b, &["propose"]), "proposed ");
    watch(
        "c to hold b's proposal",
        &[(&t.dev_a, a), (&t.dev_b, b), (&t.ci, c)],
        || paths(b).is_subset(&paths(c)),
    );
    assert!(t.ci.run(c, &["status", &p]).is_ok());
    // A daemon that serves TCP alone says why it doesn't dial a ticket.
    stop(&t.dev_b, b, hb);
    let hb = start(
        &t.dev_b,
        b,
        &["--peer", &ta, "--remote", "", "--for", "120"],
    );
    wait("b to give up on the ticket", || {
        status(&t.dev_b, b)["dialing"][0]["error"]
            .as_str()
            .is_some_and(|e| e.contains("iroh isn't among [serve] transports"))
    });
    stop(&t.dev_b, b, hb);
    stop(&t.ci, c, hc);
    stop(&t.dev_a, a, ha);
}

#[test]
fn a_stranger_on_iroh_is_refused() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let ha = start(&t.dev_a, a, &args("127.0.0.1:0", &[]));
    let ta = ticket(&t.dev_a, a);
    let ledger = status(&t.dev_a, a)["ledger"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // A node iroh lets in (it holds its node id's key), with a key no seat or share holds.
    let err = Session::connect(&ta, Key::generate("stranger").unwrap(), &ledger)
        .err()
        .unwrap();
    assert_eq!(err.0, "the peer refused: refused");
    // One that doesn't know the ledger can't finish the handshake under the stream at all.
    let member = || Key::parse(&t.dev_b.key_text(), "dev-b").unwrap();
    let err = Session::connect(&ta, member(), &"00".repeat(33))
        .err()
        .unwrap();
    assert!(!err.0.contains("refused"), "{}", err.0);
    // A member gets in, over iroh, to the node its ticket names.
    let s = Session::connect(&ta, member(), &ledger).unwrap();
    assert_eq!(s.via, format!("iroh {}", node(&t.dev_a, a)));
    drop(s);
    let out = stop(&t.dev_a, a, ha);
    assert!(
        out.contains("refused a connection from iroh:") && out.contains("not a live member"),
        "{out}"
    );
}

#[test]
fn iroh_agrees_its_keys_by_x25519_with_ml_kem() {
    let t = Team::new(|s| s);
    let a = &t.a;
    let ha = start(&t.dev_a, a, &args("127.0.0.1:0", &[]));
    ticket(&t.dev_a, a);
    let to = addr_of(&t.dev_a, a);
    // A node offering the hybrid and nothing else finishes QUIC's handshake only if the daemon takes it.
    let mut hybrid = rustls::crypto::aws_lc_rs::default_provider();
    hybrid.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768];
    let (rt, ep) = stranger_with(Arc::new(hybrid));
    rt.block_on(async {
        let conn = ep.connect(to, ALPN).await.unwrap();
        conn.close(0u32.into(), b"done");
        ep.close().await;
    });
    stop(&t.dev_a, a, ha);
}

// Unix only: the key's mode, and the refusal of a key others may read, are Unix permissions.
#[cfg(unix)]
#[test]
fn a_restarted_daemon_keeps_its_node_id_and_its_ticket_still_holds() {
    use std::os::unix::fs::PermissionsExt;
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let bind = free_udp();
    let ha = start(&t.dev_a, a, &args(&bind, &[]));
    let first = ticket(&t.dev_a, a);
    let id = node(&t.dev_a, a);
    let key = a.join(".git/ratchet/serve/iroh.key");
    let mode = std::fs::metadata(&key).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    // Not in ratchet.toml or the ledger: only in the clone's own serve directory.
    assert!(
        !std::fs::read_to_string(a.join("ratchet.toml"))
            .unwrap()
            .contains(&id)
    );
    let hb = start(&t.dev_b, b, &args("127.0.0.1:0", &["--peer", &first]));
    wait("b to reach a", || peers(&t.dev_b, b) == ["dev/a"]);
    stop(&t.dev_a, a, ha);
    wait("b to see a go", || peers(&t.dev_b, b).is_empty());
    let ha = start(&t.dev_a, a, &args(&bind, &[]));
    assert_eq!(ticket(&t.dev_a, a), first);
    assert_eq!(node(&t.dev_a, a), id);
    watch(
        "b to reach a's new run by the old ticket",
        &[(&t.dev_a, a), (&t.dev_b, b)],
        || peers(&t.dev_b, b) == ["dev/a"],
    );
    stop(&t.dev_b, b, hb);
    stop(&t.dev_a, a, ha);
    // A key others may read is refused, not used.
    std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).unwrap();
    let mut again = vec!["serve"];
    again.extend(args(&bind, &[]));
    let err = t.dev_a.fails(a, &again);
    assert!(err.contains("may be read by others"), "{err}");
}

#[test]
fn a_ticket_goes_from_serve_ticket_into_the_peers_file() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    let ha = start(&t.dev_a, a, &args("127.0.0.1:0", &[]));
    let from_status = ticket(&t.dev_a, a);
    let printed = t.dev_a.ok(a, &["serve", "ticket"]);
    let printed = printed.trim();
    assert_eq!(printed, from_status);
    let j: Json =
        serde_json::from_str(t.dev_a.ok(a, &["serve", "ticket", "--json"]).trim()).unwrap();
    let a_node = node(&t.dev_a, a);
    assert_eq!(j["node"], a_node.as_str());
    let addrs = j["addrs"].as_array().unwrap();
    assert!(
        !addrs.is_empty()
            && addrs
                .iter()
                .all(|x| x.as_str().unwrap().starts_with("127.0.0.1:")),
        "{j}"
    );
    assert!(j["relay"].is_null(), "{j}");
    // b's daemon runs with no peers; the ticket, added to b's peers file, is dialed at once.
    let hb = start(&t.dev_b, b, &args("127.0.0.1:0", &[]));
    ticket(&t.dev_b, b);
    let none = t.dev_b.ok(b, &["serve", "peers"]);
    assert!(none.contains("no peers listed"), "{none}");
    let added = t.dev_b.ok(b, &["serve", "peers", "add", printed]);
    assert!(
        added.contains(&format!("listed iroh node {a_node}")) && added.contains("no relay"),
        "{added}"
    );
    wait("b to dial the ticket it was given", || {
        peers(&t.dev_b, b) == ["dev/a"]
    });
    // Added again, it takes its own place; removed by node id, it is gone.
    t.dev_b.ok(b, &["serve", "peers", "add", printed]);
    assert_eq!(t.dev_b.ok(b, &["serve", "peers"]).trim().lines().count(), 1);
    let removed = t.dev_b.ok(b, &["serve", "peers", "remove", &a_node]);
    assert!(removed.contains("removed 1 peer(s)"), "{removed}");
    let err = t.dev_b.fails(b, &["serve", "peers", "add", "not-a-ticket"]);
    assert!(
        err.contains("neither an iroh ticket nor a host:port"),
        "{err}"
    );
    stop(&t.dev_b, b, hb);
    // ratchet.toml is committed, so it holds no tickets.
    let toml = b.join("ratchet.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    std::fs::write(&toml, format!("{text}\n[serve]\npeers = [\"{printed}\"]\n")).unwrap();
    let err = t.dev_b.fails(b, &["serve", "--for", "1"]);
    assert!(err.contains("ratchet serve peers add"), "{err}");
    stop(&t.dev_a, a, ha);
}

/// An iroh node of the test's own: loopback only, no relay, no discovery, no port mapping.
fn stranger() -> (tokio::runtime::Runtime, Endpoint) {
    stranger_with(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
}

/// The same, with a TLS of the test's choosing.
fn stranger_with(tls: Arc<rustls::crypto::CryptoProvider>) -> (tokio::runtime::Runtime, Endpoint) {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let ep = rt
        .block_on(
            Endpoint::builder(presets::Empty)
                .crypto_provider(tls)
                .relay_mode(RelayMode::Disabled)
                .portmapper_config(PortmapperConfig::Disabled)
                .clear_ip_transports()
                .bind_addr("127.0.0.1:0")
                .unwrap()
                .bind(),
        )
        .unwrap();
    (rt, ep)
}

fn addr_of(who: &Who, dir: &Path) -> EndpointAddr {
    let j: Json = serde_json::from_str(who.ok(dir, &["serve", "ticket", "--json"]).trim()).unwrap();
    let id: EndpointId = j["node"].as_str().unwrap().parse().unwrap();
    EndpointAddr::from_parts(
        id,
        j["addrs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| TransportAddr::Ip(a.as_str().unwrap().parse::<SocketAddr>().unwrap())),
    )
}

/// How long until the daemon ends a connection, waiting no more than `within`.
async fn closed_within(conn: &Connection, within: Duration) -> Duration {
    let started = Instant::now();
    tokio::time::timeout(within, conn.closed())
        .await
        .unwrap_or_else(|_| panic!("still open after {within:?}"));
    started.elapsed()
}

#[test]
fn bytes_before_proving_are_bounded_over_iroh_too() {
    let t = Team::new(|s| s);
    let (a, b) = (&t.a, &t.b);
    // b's ticket, from a run of b that then stops: a dials it while b is down, and listens for strangers.
    let b_bind = free_udp();
    let hb = start(&t.dev_b, b, &args(&b_bind, &[]));
    let tb = ticket(&t.dev_b, b);
    stop(&t.dev_b, b, hb);
    let ha = start(&t.dev_a, a, &args("127.0.0.1:0", &["--peer", &tb]));
    ticket(&t.dev_a, a);
    let to = addr_of(&t.dev_a, a);
    let (rt, ep) = stranger();
    rt.block_on(async {
        // Megabytes of junk on the stream: dropped at the first frame that isn't a handshake.
        let conn = ep.connect(to.clone(), ALPN).await.unwrap();
        let (mut send, _recv) = conn.open_bi().await.unwrap();
        let _ = send.write_all(&vec![0x41u8; 1024 * 1024]).await;
        closed_within(&conn, Duration::from_secs(5)).await;
        // A byte, then nothing: dropped once its time for a first frame is up.
        let conn = ep.connect(to.clone(), ALPN).await.unwrap();
        let (mut send, _recv) = conn.open_bi().await.unwrap();
        send.write_all(&[0]).await.unwrap();
        let took = closed_within(&conn, Duration::from_secs(15)).await;
        assert!(
            took >= Duration::from_secs(2) && took < Duration::from_secs(8),
            "{took:?}"
        );
        // A connection that opens no stream: dropped once its time to open one is up.
        let conn = ep.connect(to.clone(), ALPN).await.unwrap();
        let took = closed_within(&conn, Duration::from_secs(15)).await;
        assert!(took < Duration::from_secs(8), "{took:?}");
        // Another protocol isn't answered.
        assert!(ep.connect(to.clone(), b"something/else").await.is_err());
    });
    // Strangers keep connections from one address proving themselves; a's own dial to b still gets
    // through once b is up.
    let flooding = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let f = flooding.clone();
    let flood = std::thread::spawn(move || {
        rt.block_on(async {
            while f.load(std::sync::atomic::Ordering::Relaxed) {
                let mut held = Vec::new();
                for _ in 0..8 {
                    if let Ok(Ok(c)) =
                        tokio::time::timeout(Duration::from_secs(2), ep.connect(to.clone(), ALPN))
                            .await
                        && let Ok((mut s, r)) = c.open_bi().await
                    {
                        let _ = s.write_all(&[0]).await;
                        held.push((c, s, r));
                    }
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
                drop(held);
            }
        });
    });
    std::thread::sleep(Duration::from_millis(500));
    let hb = start(&t.dev_b, b, &args(&b_bind, &[]));
    wait("a's own dial to reach b through the flood", || {
        peers(&t.dev_a, a) == ["dev/b"]
    });
    flooding.store(false, std::sync::atomic::Ordering::Relaxed);
    flood.join().unwrap();
    assert!(
        status(&t.dev_a, a)["refused"]["turned_away"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert_eq!(status(&t.dev_a, a)["running"], true);
    stop(&t.dev_a, a, ha);
    stop(&t.dev_b, b, hb);
}
