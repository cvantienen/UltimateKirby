//! Host-only filesystem tests for the explicit save worker; never touches SD.
// Mirror the adapter's two parent modules so production save publication
// resolves its existing globals; these stubs never access a Switch.
static SEQUENCES: std::sync::OnceLock<
    std::sync::Mutex<kirby_assist_core::sequence_config::SequenceLibrary>,
> = std::sync::OnceLock::new();
static SEQUENCES_UPDATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
// This target is the sole owner of the embedded save-worker suite.
macro_rules! owned_menu_tests {
    (save; $($items:item)*) => { $($items)* };
    ($suite:ident; $($items:item)*) => {};
}

#[path = "."]
mod live {
    #[allow(dead_code)]
    #[path = "../../../src/live/settings_menu/save.rs"]
    mod menu_save;
}
