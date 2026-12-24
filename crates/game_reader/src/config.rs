//! Read once at startup. A missing, malformed or oversized file never opens a listener.
use std::io::Read;

const PATH: &str = "sd:/ultimate/game_reader/telemetry.conf";

pub(crate) fn tcp_enabled() -> bool {
    std::fs::File::open(PATH).is_ok_and(enabled)
}

fn enabled(source: impl Read) -> bool {
    let mut text = String::new();
    matches!(source.take(129).read_to_string(&mut text), Ok(0..=128)) && text.trim() == "tcp=true"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_bounded_opt_in_enables_networking() {
        assert!(enabled(&b"tcp=true\r\n"[..]));
        for text in [
            "",
            "tcp=false",
            "true",
            "tcp=true\ntcp=false",
            "tcp=true\nextra",
        ] {
            assert!(!enabled(text.as_bytes()));
        }
        assert!(!enabled(format!("tcp=true{}", " ".repeat(121)).as_bytes()));
        assert!(!enabled(&b"tcp=true\xff"[..]));
    }
}
