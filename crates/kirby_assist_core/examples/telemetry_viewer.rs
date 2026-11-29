//! Legacy entrypoint: detailed telemetry now shares the desktop broker, never binds a UDP socket.
fn main() {
    eprintln!("Standalone UDP receiver removed to avoid competing for desktop port 4245. Start the shared dashboard broker, then open Workbench Connections → Start telemetry receiver. The detailed viewer and terminal UI use its protected loopback bridge; KIRBY_BROKER_URL selects a nondefault local HTTP port.");
    std::process::exit(1);
}
