#![allow(dead_code)]
// The transport queue harness has no editor or filesystem; production uses lan's bounded dispatcher.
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
