//! The published vectors are exactly what the kernel writes today. `vectors/check.py` reads them
//! independently.
#![allow(clippy::unwrap_used)]

use std::process::Command;

#[test]
fn published_events_are_current() {
    let made = Command::new(env!("CARGO_BIN_EXE_vectors"))
        .output()
        .unwrap();
    assert!(made.status.success());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/events.json");
    let published = std::fs::read(path).unwrap();
    assert!(
        made.stdout == published,
        "run the `vectors` binary and check the difference"
    );
}

/// Kernel version 3's share bytes, `vectors/v3/events.json`, from the `vectors3` binary.
#[test]
fn published_version_3_events_are_current() {
    let made = Command::new(env!("CARGO_BIN_EXE_vectors3"))
        .output()
        .unwrap();
    assert!(made.status.success());
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/v3/events.json");
    let published = std::fs::read(path).unwrap();
    assert!(
        made.stdout == published,
        "run the `vectors3` binary and check the difference"
    );
}
