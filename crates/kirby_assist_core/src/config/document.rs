//! SD storage limits and bounded reads for fighter and template documents.
use std::io::{self, Read};

pub const MAX_AGGREGATE_BYTES: u64 = 4 * 1024 * 1024;
pub const CONFIG_PATH: &str = "sd:/ultimate/kirby_assist/config.toml";
pub const TEMPLATES_PATH: &str = "sd:/ultimate/kirby_assist/templates.toml";
pub const FIGHTERS_PATH: &str = "sd:/ultimate/kirby_assist/fighters";

/// Bound the read itself, even if the file grows. `None` means it exceeded the limit.
pub fn read_bounded_bytes(reader: impl std::io::Read) -> std::io::Result<Option<Vec<u8>>> {
    use crate::sequence_config::MAX_FILE_BYTES;
    let mut bytes = Vec::new();
    reader.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= MAX_FILE_BYTES).then_some(bytes))
}

pub fn read_bounded_text(reader: impl Read) -> io::Result<String> {
    use crate::sequence_config::MAX_FILE_BYTES;
    let bytes = read_bounded_bytes(reader)?.ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, format!("file exceeds {MAX_FILE_BYTES} bytes"))
    })?;
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

#[cfg(test)]
#[path = "../../tests/unit/central_config.rs"]
mod tests;
