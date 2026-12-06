//! Host-only formatter: stdin -> stdout, validated before and after layout.
use kirby_assist_core::sequence_config::{layout, persist, MAX_FILE_BYTES};
use std::io::{self, Read, Write};

fn organize() -> Result<(), String> {
    let mut source = String::new();
    io::stdin()
        .take(MAX_FILE_BYTES + 1)
        .read_to_string(&mut source)
        .map_err(|error| error.to_string())?;
    persist::validate_output(&source)?;
    let output = layout::organize(&source)?;
    persist::validate_output(&output)?;
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|error| error.to_string())
}

fn main() {
    if let Err(error) = organize() {
        eprintln!("Invalid sequences.txt: {error}");
        std::process::exit(1);
    }
}
