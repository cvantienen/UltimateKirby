//! Run with rustc --edition=2021 --test tests/standalone.rs on a desktop host.
#![allow(dead_code)]
#[path = "../src/config.rs"]
mod config;
#[path = "../src/game_reader/transport.rs"]
mod transport;
