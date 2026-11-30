#![allow(dead_code)]
// Compatibility wrappers are tested against the production unified worker.
mod lan {
    use std::net::SocketAddr;
    pub fn revoke() {}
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
fn compatibility_api_preserves_the_initially_disabled_master_toggle() {
    let _serial = continuous::TEST_STATE.lock().unwrap();
    assert!(!telemetry::enabled());
    assert!(!telemetry::ready());
    assert!(telemetry::status().unwrap().contains("OFF"));
    telemetry::revoke();
    telemetry::observe(false);
    assert!(!telemetry::enabled());
}
