//! Unit tests of the pieces the kernel reads: rules and capabilities as the kernel decodes them, the
//! default constitution as a genesis the kernel adopts, manifests of files, and the small parsers.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "tests"
)]

use crate::constitution::{Charter, Toml, template};
use crate::{hex, hmac, json, keys, protocol, reverts, rules, schema, state, store};
use kernel::cbor::Value;
use kernel::rule::Seats;
use kernel::{Genesis, Rule};

#[test]
fn rules_read_as_the_kernel_reads_them() {
    let text = "all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]";
    let value = rules::parse(text).unwrap();
    let rule = Rule::read(value).unwrap();
    assert_eq!(rules::display(&rule), text);
    let Rule::All(terms) = &rule else { panic!() };
    let Rule::Count {
        seats: Seats::Range(r),
        at_least,
        apart,
        ..
    } = &terms[1]
    else {
        panic!()
    };
    assert_eq!(
        (r.from(), r.to()),
        (b"dev/".as_slice(), Some(b"dev0".as_slice()))
    );
    assert_eq!(*at_least, 1);
    assert!(apart.author() && !apart.sponsors());
    for text in [
        "any[by(owner, approve), share-of(approve, *, 2/3, author+subjects)]",
        "changes(rule/*, all[count(approve, *, 2), none(veto, subjects, subjects)])",
        "certified(judges/*, 2, met)",
        "count(ratify, lead, 1)",
    ] {
        let rule = Rule::read(rules::parse(text).unwrap()).unwrap();
        assert_eq!(rules::display(&rule), text);
    }
    for bad in [
        "count(approve, *, 0)",
        "all[]",
        "count(waive, *, 1)",
        "share-of(a, *, 3/2)",
        "met met",
        "nope",
    ] {
        assert!(rules::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_rule_lands_unruled_where_some_proposal_needs_no_ruling() {
    let read = |text: &str| Rule::read(rules::parse(text).unwrap()).unwrap();
    for (text, unruled) in [
        (
            "all[met, count(approve, dev/*, 1, author), none(veto, dev/*)]",
            false,
        ),
        ("all[met, none(veto, dev/*)]", true),
        (
            "all[met, none(veto, dev/*), changes(src/payments/*, count(approve, dev/*, 1, author))]",
            true,
        ),
        ("all[met, changes(*, count(approve, dev/*, 1))]", false),
        ("any[met, by(owner, approve)]", true),
        ("any[count(approve, *, 2), by(owner, approve)]", false),
        ("certified(judges/*, 2, met)", true),
        ("certified(judges/*, 2, count(approve, *, 1))", false),
    ] {
        assert_eq!(rules::lands_unruled(&read(text)), unruled, "{text}");
    }
}

#[test]
fn patterns_and_capabilities() {
    assert_eq!(rules::pattern("*").unwrap(), (Vec::new(), None));
    assert_eq!(
        rules::pattern("ci").unwrap(),
        (b"ci".to_vec(), Some(b"ci\0".to_vec()))
    );
    assert_eq!(
        rules::pattern("src/*").unwrap(),
        (b"src/".to_vec(), Some(b"src0".to_vec()))
    );
    assert_eq!(
        rules::pattern("a..m").unwrap(),
        (b"a".to_vec(), Some(b"m".to_vec()))
    );
    assert!(rules::pattern("m..a").is_err());
    assert_eq!(rules::after_prefix(&[0x61, 0xff]), Some(vec![0x62]));
    assert_eq!(rules::after_prefix(&[0xff]), None);
    let cap = rules::cap("rule/* main src/*").unwrap();
    let Value::Array(parts) = cap else { panic!() };
    assert_eq!(parts[0], Value::Bytes(b"rule/".to_vec()));
    assert_eq!(parts[2], Value::Bytes(b"main".to_vec()));
    assert_eq!(rules::cap("order *").unwrap(), {
        Value::Array(vec![
            Value::Bytes(b"order".to_vec()),
            Value::Bytes(b"order\0".to_vec()),
            Value::Null,
            Value::Bytes(Vec::new()),
            Value::Null,
        ])
    });
    assert!(rules::cap("just-one-word").is_err());
}

fn filled(keys: &[String]) -> String {
    template(Some(&keys[0]), "00112233445566778899aabbccddeeff")
        .replace("ed25519:REPLACE-with-the-second-member-key", &keys[1])
        .replace("ed25519:REPLACE-with-the-ci-key", &keys[2])
}

fn some_keys() -> Vec<String> {
    (0..3)
        .map(|i| {
            keys::Key::generate(&format!("k{i}"))
                .unwrap()
                .public_text()
                .unwrap()
        })
        .collect()
}

#[test]
fn the_default_constitution_is_a_genesis_the_kernel_adopts() {
    let toml = Toml::parse(&filled(&some_keys())).unwrap();
    let (bytes, questions) = toml.genesis().unwrap();
    let genesis = Genesis::read(&bytes).unwrap();
    assert_eq!(questions.len(), 1);
    let charter = Charter::read(&genesis).unwrap();
    let names: Vec<&str> = charter.seats.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["ci", "dev/a", "dev/b"]);
    assert_eq!(charter.commons, ["main"]);
    let tests = charter.obligation("tests").unwrap();
    assert_eq!(tests.kinds, vec![b"ci".to_vec()]);
    assert!(tests.by.contains(b"ci") && !tests.by.contains(b"dev/a"));
    assert!(charter.rules.contains_key("main") && charter.rules.contains_key("charter"));
    // The same file always gives the same ledger.
    assert_eq!(
        Toml::parse(&filled(&some_keys()))
            .unwrap()
            .genesis()
            .unwrap()
            .0
            .len(),
        bytes.len()
    );
    assert_eq!(toml.genesis().unwrap().0, bytes);
}

#[test]
fn a_constitution_the_kernel_refuses_is_explained() {
    let keys = some_keys();
    // Nobody may order the charter, so it can never change.
    let text = filled(&keys).replace(", \"order charter\"", "");
    let toml = Toml::parse(&text).unwrap();
    let (bytes, _) = toml.genesis().unwrap();
    assert!(Genesis::read(&bytes).is_none());
    let template_keys = template(None, "00112233445566778899aabbccddeeff");
    assert!(
        Toml::parse(&template_keys)
            .unwrap()
            .genesis()
            .unwrap_err()
            .0
            .contains("has no key yet")
    );
    assert!(Toml::parse("[[seat]]\nname = 1\n").is_err());
}

#[test]
fn union_is_the_same_either_way() {
    let mut a = store::Listing::new();
    a.insert("genesis".into(), "g".into());
    a.insert("events/1".into(), "x".into());
    let mut b = store::Listing::new();
    b.insert("genesis".into(), "g".into());
    b.insert("events/1".into(), "w".into());
    b.insert("events/2".into(), "y".into());
    assert_eq!(store::union(&a, &b).unwrap(), store::union(&b, &a).unwrap());
    b.insert("genesis".into(), "other".into());
    assert!(store::union(&a, &b).is_err());
}

#[test]
fn small_parsers() {
    assert_eq!(hex::decode("0aff"), Some(vec![10, 255]));
    assert_eq!(hex::decode("0g"), None);
    assert!(keys::parse_public("ed25519:00").is_err());
    let key = keys::Key::generate("t").unwrap();
    let back = keys::Key::parse(&key.file_text().unwrap(), "x").unwrap();
    assert_eq!(back.public_text().unwrap(), key.public_text().unwrap());
    assert_eq!(back.name, "t");
}

#[test]
fn manifests_change_by_name() {
    let d = |b: &[u8]| kernel::Digest::of("test", b);
    let a: kernel::Manifest = [(b"a".to_vec(), d(b"x"))].into_iter().collect();
    let b: kernel::Manifest = [(b"b".to_vec(), d(b"x"))].into_iter().collect();
    let change = state::diff(&a, &b);
    assert_eq!(
        change,
        vec![
            (b"a".to_vec(), Some(d(b"x")), None),
            (b"b".to_vec(), None, Some(d(b"x")))
        ]
    );
    assert_eq!(
        a.apply(&change).unwrap().root(kernel::Root::Full),
        b.root(kernel::Root::Full)
    );
    let entries = serde_json::json!([[hex::encode(b"a"), hex::digest(&d(b"x"))]]);
    assert_eq!(
        state::manifest_of(&entries)
            .unwrap()
            .root(kernel::Root::Full),
        a.root(kernel::Root::Full)
    );
    assert!(state::manifest_of(&serde_json::json!([["zz", "00"]])).is_err());
}

#[test]
fn schemas_check_what_they_say_and_refuse_what_they_cant() {
    let schema = serde_json::json!({
        "type": "object", "required": ["id"], "additionalProperties": false,
        "properties": {
            "id": { "type": "string", "maxLength": 4 },
            "n": { "type": "integer", "minimum": 1, "maximum": 3 },
            "level": { "enum": ["low", "high"] },
            "tags": { "type": "array", "maxItems": 2, "items": { "type": "string" } },
            "content": { "type": "object", "x-ratchet-opt-in": "store_content" }
        }
    });
    let no = |_: &str| false;
    let yes = |_: &str| true;
    let ok = |v: serde_json::Value| schema::check(&schema, &v, &no);
    assert!(ok(serde_json::json!({ "id": "ab", "n": 2, "level": "low", "tags": ["x"] })).is_ok());
    assert!(
        ok(serde_json::json!({}))
            .unwrap_err()
            .contains("body.id is required")
    );
    assert!(
        ok(serde_json::json!({ "id": "abcde" }))
            .unwrap_err()
            .contains("at most 4")
    );
    assert!(
        ok(serde_json::json!({ "id": "a", "n": 9 }))
            .unwrap_err()
            .contains("at most 3")
    );
    assert!(
        ok(serde_json::json!({ "id": "a", "level": "mid" }))
            .unwrap_err()
            .contains("not one of")
    );
    assert!(
        ok(serde_json::json!({ "id": "a", "tags": ["x", "y", "z"] }))
            .unwrap_err()
            .contains("at most 2")
    );
    assert!(
        ok(serde_json::json!({ "id": "a", "secret": 1 }))
            .unwrap_err()
            .contains("isn't in the schema")
    );
    assert!(
        ok(serde_json::json!({ "id": 1 }))
            .unwrap_err()
            .contains("is integer, not string")
    );
    let content = serde_json::json!({ "id": "a", "content": { "text": "customer words" } });
    assert!(
        ok(content.clone())
            .unwrap_err()
            .contains("store_content = true")
    );
    assert!(schema::check(&schema, &content, &yes).is_ok());
    assert!(schema::unsupported(&schema).is_none());
    assert!(schema::unsupported(&serde_json::json!({ "pattern": "^a" })).is_some());
    assert!(schema::unsupported(&serde_json::json!({ "additionalProperties": true })).is_some());
}

#[test]
fn bodies_go_between_json_and_cbor_in_one_encoding() {
    let a = serde_json::json!({ "b": 1, "a": [true, null, "x"] });
    let b = serde_json::json!({ "a": [true, null, "x"], "b": 1 });
    assert_eq!(
        kernel::cbor::encode(&json::to_cbor(&a).unwrap()),
        kernel::cbor::encode(&json::to_cbor(&b).unwrap())
    );
    assert_eq!(json::to_json(&json::to_cbor(&a).unwrap()), a);
    assert!(json::to_cbor(&serde_json::json!({ "f": 1.5 })).is_err());
}

#[test]
fn hmac_matches_rfc_4231() {
    // Test case 2 of RFC 4231.
    let mac = hmac::sha256(b"Jefe", b"what do ya want for nothing?");
    assert_eq!(
        hex::encode(&mac),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    // Test case 6: a key longer than a block.
    let mac = hmac::sha256(
        &[0xaa; 131],
        b"Test Using Larger Than Block-Size Key - Hash Key First",
    );
    assert_eq!(
        hex::encode(&mac),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
    assert!(
        hmac::equal(b"abc", b"abc") && !hmac::equal(b"abc", b"abd") && !hmac::equal(b"ab", b"abc")
    );
}

#[test]
fn kinds_live_in_namespaces() {
    assert!(protocol::may_define("linear", false, "linear.link"));
    assert!(protocol::may_define("linear", false, "linear"));
    assert!(!protocol::may_define("linear", false, "linearx.link"));
    assert!(!protocol::may_define("linear", false, "signal"));
    assert!(protocol::may_define("flow", true, "signal"));
    assert!(protocol::may_define("anyone", false, "x-acme.feedback"));
    assert!(!protocol::may_define("anyone", false, "x-.feedback"));
    assert!(!protocol::may_define("evidence", false, "evidence"));
    assert!(!protocol::may_define("ratchet", false, "ratchet.revision"));
    let mut d = protocol::Describe {
        protocol: 1,
        name: "linear".into(),
        ..Default::default()
    };
    assert!(d.problem().is_none());
    d.hooks.push("before-lunch".into());
    assert!(d.problem().unwrap().contains("unknown hook"));
    d.hooks.clear();
    d.protocol = 2;
    assert!(d.problem().unwrap().contains("speaks protocol 2"));
}

#[test]
fn a_variable_is_found_by_its_name_and_on_windows_in_any_case() {
    let vars: std::collections::BTreeMap<String, String> = [("Path", "/bin"), ("EMPTY", "")]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let env = crate::Env {
        vars,
        cwd: std::path::PathBuf::new(),
    };
    assert_eq!(env.var("Path"), Some("/bin"));
    assert_eq!(env.var("EMPTY"), None);
    assert_eq!(env.var("PATH"), cfg!(windows).then_some("/bin"));
    assert_eq!(crate::same_var("PATH", "Path"), cfg!(windows));
}

#[test]
fn a_change_is_put_back_where_a_later_block_restores_what_it_replaced() {
    let v = |s: &str| Some(kernel::Digest::of(kernel::id::EVENT, s.as_bytes()));
    let c = |n: &str, from: &str, to: &str| {
        let opt = |s: &str| if s.is_empty() { None } else { v(s) };
        (n.as_bytes().to_vec(), opt(from), opt(to))
    };
    let blocks: Vec<Vec<kernel::event::Change>> = vec![
        // 0 adds a and b; 1 changes a; 2 puts a back and changes b onward; 3 removes the file 0 added.
        vec![c("a", "", "a1"), c("b", "", "b1")],
        vec![c("a", "a1", "a2")],
        vec![c("a", "a2", "a1"), c("b", "b1", "b2")],
        vec![c("b", "b2", "b1")],
        // 4 brings a back to what 1 made it: undoing 2's revert puts back 2, not 0 or 1.
        vec![c("a", "a1", "a2")],
    ];
    let refs: Vec<&[kernel::event::Change]> = blocks.iter().map(Vec::as_slice).collect();
    let found = reverts::put_back(&refs);
    let names = |p: &reverts::PutBack| {
        p.names
            .iter()
            .map(|n| String::from_utf8_lossy(n).into_owned())
            .collect::<Vec<_>>()
    };
    assert!(found[0].is_empty(), "nothing set a or b back to absent");
    assert_eq!(found[1].len(), 1);
    assert_eq!(
        (found[1][0].by, names(&found[1][0])),
        (2, vec!["a".to_string()])
    );
    assert_eq!(
        (found[2][0].by, names(&found[2][0])),
        (3, vec!["b".to_string()])
    );
    assert_eq!(
        (found[2][1].by, names(&found[2][1])),
        (4, vec!["a".to_string()])
    );
    assert!(found[3].is_empty() && found[4].is_empty());
}
