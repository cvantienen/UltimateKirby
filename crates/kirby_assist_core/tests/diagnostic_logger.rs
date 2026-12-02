#![allow(unexpected_cfgs)]
// Exercise the real RAM logger and recorders on the host.
#[allow(dead_code)]
#[path = "../../../src/diagnostics/logging.rs"]
mod diagnostic_logger;
use diagnostic_logger as logging;

// Logger tests exercise RAM output without starting the separate UDP worker.
mod continuous {
    pub fn set_log_session(_: u64) {}
    pub fn log_ticket() -> u64 { 0 }
    pub fn publish_log_with_ticket(_: u64, _: &str, _: u64) {}
}
#[allow(dead_code)]
#[path = "../../../src/diagnostics/calibration.rs"]
mod calibration;
#[allow(dead_code)]
#[path = "../../../src/diagnostics/grab_diagnostics.rs"]
mod grab_diagnostics;
