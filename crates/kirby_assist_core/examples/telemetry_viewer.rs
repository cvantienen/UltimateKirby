//! Legacy entrypoint: detailed telemetry now shares the desktop broker, never binds a UDP socket.
fn main() {
    eprintln!("Standalone UDP receiver removed to avoid competing for desktop port 4245. Run python3 tools/workbench.py, then open Connections → Start telemetry + capture and Connect Switch explicitly. Workbench includes its own shared broker and detailed viewer; no external AutoSmash service is required.");
    std::process::exit(1);
}
