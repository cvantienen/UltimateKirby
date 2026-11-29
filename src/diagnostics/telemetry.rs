//! Compatibility API for the sole always-on worker; no independent sockets or permission leases.
use kirby_assist_core::telemetry::Sample;
/// Streaming is always enabled, including silent builds.
pub(crate) fn enabled() -> bool {
    true
}
/// Reports the current desktop lease without coupling it to Training state.
pub(crate) fn ready() -> bool {
    super::continuous::ready()
}
/// Supplies informational status to existing menus.
pub(crate) fn status() -> Option<String> {
    super::continuous::status()
}
/// Returns the one worker's restart identity.
pub(crate) fn session() -> u64 {
    super::continuous::session()
}
/// Training permission revocation does not stop read-only streams.
pub(crate) fn revoke() {}
/// Compatibility notification; stream scheduling is independent of gameplay modes.
pub(crate) fn observe(_: bool) {}
/// Enqueues existing rich fields without altering their identities or values.
pub(crate) fn publish(sample: Sample) {
    super::continuous::publish(sample);
}
/// Existing menu actions explain the fixed policy instead of stopping networking.
pub(crate) fn toggle() -> Result<(), String> {
    Err("Always-on stream: Switch4244 → desktop4245 (cannot be disabled)".into())
}
