//! Bounded wire format for copied, fixed-capacity reader and assist messages.
//! Increment the version whenever either side changes the serialized schema.
use bincode::Options;
pub use serde;
use serde::{de::DeserializeOwned, Serialize};

pub const MAX_BYTES: usize = 16 * 1024;
const VERSION: u16 = 1;

fn options() -> impl Options {
    bincode::DefaultOptions::new()
        .with_little_endian()
        .with_fixint_encoding()
        .with_limit(MAX_BYTES as u64)
        .reject_trailing_bytes()
}

/// Returns the initialized prefix length. Discard the output on failure.
pub fn encode<T: Serialize>(value: &T, output: &mut [u8]) -> Option<usize> {
    let capacity = output.len().min(MAX_BYTES);
    let mut remaining = &mut output[..capacity];
    options()
        .serialize_into(&mut remaining, &(VERSION, value))
        .ok()?;
    Some(capacity - remaining.len())
}

/// Only decode fixed-capacity message types; serde containers can allocate.
pub fn decode<T: DeserializeOwned>(input: &[u8]) -> Option<T> {
    if input.len() > MAX_BYTES {
        return None;
    }
    let payload = input.strip_prefix(&VERSION.to_le_bytes())?;
    options().deserialize(payload).ok()
}

pub mod api;
pub mod facts;
mod reflection;
pub mod tech_types;
