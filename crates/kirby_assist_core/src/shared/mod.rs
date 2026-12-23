pub use crate::assistance::{controller, survival};
pub mod input {
    pub mod live_input;
    pub mod manual_controls;
    pub mod native_input;
}
pub use input::native_input;
pub mod observations;
pub mod reliability;
pub mod timing;

pub mod filesystem {
    use std::io::{Error, ErrorKind};

    // Skyline can expose a Horizon result as a raw code or an Other message.
    pub fn is_not_found(error: &Error) -> bool {
        error.kind() == ErrorKind::NotFound || error.raw_os_error() == Some(0x202)
            || error.kind() == ErrorKind::Other && error.to_string() == "Result code: 514"
    }

    pub fn already_exists(error: &Error) -> bool {
        error.kind() == ErrorKind::AlreadyExists || error.raw_os_error() == Some(0x402)
            || error.kind() == ErrorKind::Other && error.to_string() == "Result code: 1026"
    }

    pub fn exists(path: impl AsRef<std::path::Path>) -> std::io::Result<bool> {
        match std::fs::metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if is_not_found(&error) => Ok(false),
            Err(error) => Err(error),
        }
    }
}
