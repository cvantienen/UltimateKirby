#![allow(dead_code)]
// Compatibility wrappers are tested against the production unified worker.
mod lan {
    use std::net::SocketAddr;
    pub fn accept_unified_datagram(_: &[u8], _: SocketAddr, _: u64, _: bool) -> Option<Vec<u8>> {
        None
    }
    pub fn pump_unified(_: Option<(SocketAddr, u64)>) -> Option<(SocketAddr, Vec<u8>)> {
        None
    }
}
#[path = "../../../src/diagnostics/continuous.rs"]
mod continuous;
#[path = "../../../src/diagnostics/telemetry.rs"]
mod telemetry;
#[test]
fn compatibility_toggle_cannot_disable_the_always_on_stream() {
    assert!(telemetry::enabled());
    assert!(telemetry::toggle().unwrap_err().contains("Always-on"));
    telemetry::revoke();
    telemetry::observe(false);
    assert!(telemetry::enabled());
}
