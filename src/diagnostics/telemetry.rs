//! Compatibility API for the menu-controlled shared UDP worker.
use kirby_assist_core::telemetry::Sample;
/// Reports raw-data transmission permission in either build variant.
pub(crate) fn enabled() -> bool {
    super::continuous::raw_enabled()
}
/// Reports the current desktop lease without coupling it to Training state.
pub(crate) fn ready() -> bool {
    super::continuous::raw_enabled() && super::continuous::ready()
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
/// Toggles all UDP traffic; editor permissions are revoked when switched off.
pub(crate) fn toggle() -> Result<(), String> {
    super::continuous::toggle()
}
