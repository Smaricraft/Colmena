//! Shared helpers for the C-46, C-47 and C-50 tests.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use colmena_claude_hooks::{map_hook, HookEnv};
use colmena_contracts::{parse_event, Event, Timestamp};

pub fn fixture(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    fs::read(&path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

pub fn env() -> HookEnv {
    HookEnv {
        task: Some("005-T2a".into()),
        time: Timestamp::parse("2026-12-22T12:00:00.000Z").expect("fixed time"),
    }
}

pub fn map_fixture(name: &str) -> Event {
    let event = map_hook(&fixture(name), &env());
    let json = serde_json::to_string(&event).expect("serialize event");
    parse_event(&json).expect("mapped event must pass parse_event");
    event
}

pub fn map_json(json: &str) -> Event {
    let event = map_hook(json.as_bytes(), &env());
    let encoded = serde_json::to_string(&event).expect("serialize event");
    parse_event(&encoded).expect("mapped event must pass parse_event");
    event
}

pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}
