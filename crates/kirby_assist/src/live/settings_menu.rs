//! Cached per-fighter menu selections and settings. No playback, target
//! acquisition, or combo reads; resolve response metadata only on edits.
use super::PROFILES;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::presets::{MenuPresets, PresetSlot};
use kirby_assist_core::fighters::fighter_profiles::{FighterProfile, FighterProfiles};
use kirby_assist_core::assistance::posture::TiltSettings;
use kirby_assist_core::settings_menu::{MenuPreferences, MenuRow, MenuSelection};
use kirby_assist_core::live_input::LiveConfig;
use std::collections::BTreeMap;

#[path = "settings_menu/persistence.rs"]
mod persistence;
use kirby_assist_core::assistance::reaction_rules::{AutomaticEvent, Resolved};
use kirby_assist_core::assistance::out_of_shield::AutomaticConfig;
#[cfg(test)]
#[allow(unused_imports)]
use persistence::request_single_save as request_saves;
#[cfg(not(test))]
use crate::reader_client::transport;

#[cfg(test)]
pub(super) mod transport {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ENABLED: AtomicBool = AtomicBool::new(false);
    pub(crate) struct Status { pub enabled: bool }
    pub(crate) fn status() -> Status { Status { enabled: ENABLED.load(Ordering::Relaxed) } }
    static READER: AtomicBool = AtomicBool::new(true);
    pub(crate) fn reader_available() -> bool { true }
    pub(crate) fn reader_enabled() -> bool { READER.load(Ordering::Relaxed) }
    pub(super) fn set_reader_enabled(value: bool) {
        READER.store(value, Ordering::Relaxed);
    }
    pub(super) fn set_enabled(value: bool) { ENABLED.store(value, Ordering::Relaxed); }
}

/// One mapper-frame snapshot consumed by the settings menu.
#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Default))]
pub(super) struct MenuInput {
    pub(super) available: bool,
    pub(super) gameplay: bool,
    pub(super) bindings_blocked: bool,
    pub(super) safety_jump: bool,
    pub(super) fighter_kind: Option<i32>,
    pub(super) buttons: u32,
    pub(super) physical: u32,
    pub(super) layout: kirby_assist_core::shared::native_input::ControlLayout,
    pub(super) base: AssistSettings,
    pub(super) mash_default: bool,
    pub(super) grab_default: bool,
    pub(super) tech_default: bool,
    pub(super) damage_defaults: [bool; 2],
    pub(super) training: bool,
}

impl MenuInput {
    fn for_gameplay(self, gameplay: bool) -> Self {
        Self {
            bindings_blocked: self.bindings_blocked || !gameplay,
            safety_jump: self.safety_jump && gameplay,
            training: self.training && gameplay,
            ..self
        }
    }

    fn prepare_bindings(&self, selection: &mut MenuSelection) {
        selection.block_binding_starts(self.bindings_blocked);
        selection.preserve_safety_jump(self.safety_jump);
        selection.set_binding_input(self.physical, self.layout);
    }

    /// Presentation-only input for a connected controller. A live route supplies
    /// its admitted fighter and any additional binding permissions.
    pub(super) fn from_controller(config: &LiveConfig, physical: u32, training: bool) -> Self {
        Self {
            available: true,
            gameplay: false,
            bindings_blocked: true,
            safety_jump: false,
            fighter_kind: None,
            buttons: config.control_layout.policy_buttons(physical),
            physical,
            layout: config.control_layout,
            base: config.assist,
            mash_default: config.controls.auto_mash,
            grab_default: config.auto_spot_dodge,
            tech_default: config.controls.auto_tech,
            damage_defaults: [config.auto_di.enabled, config.auto_sdi],
            training,
        }
    }
}

#[cfg(not(test))]
#[path = "settings_menu/menu.rs"]
/// In-game ImGui adapter for observing menu input and publishing views.
mod menu;
#[path = "settings_menu/save.rs"]
/// Serialized background worker and persistence implementation.
mod save;
#[path = "settings_menu/reload.rs"]
mod reload;
#[cfg(not(test))]
pub(crate) use reload::{live_load, live_save};

// Host adapters and worker tests share the same process-wide save globals.
// Serialize simulated mapper polling with worker tests just as STATE does in game.
#[cfg(test)]
/// Serializes host-side tests that share save-worker globals.
pub(super) fn save_test_guard() -> std::sync::MutexGuard<'static, ()> {
    save::WORKER_TEST.lock().unwrap()
}

/// Performs startup recovery of an interrupted saved-file update.
pub(super) fn recover_saved_file() {
    save::recover();
    let path = std::path::Path::new(kirby_assist_core::config::document::CONFIG_PATH);
    let settings = save::load_settings(path);
    if let Ok(mut state) = super::STATE.lock() {
        let menu = state.presentation.settings_menu.get_or_insert_with(SettingsMenu::default);
        match settings {
            Ok(settings) => {
                menu.preferences = settings;
                menu.saved_preferences = settings;
            }
            Err(error) => {
                menu.preferences.assistance_off = true;
                menu.settings_notice = Some(format!("Cannot load config.toml: {error}"));
            }
        }
    }
}

pub(super) fn missing_saved_file(error: &std::io::Error) -> bool {
    save::is_not_found(error)
}

#[derive(Clone, Copy)]
struct SceneSample {
    seen: std::time::Instant,
    ready: Option<bool>,
    training: bool,
}

static SCENE_SAMPLE: std::sync::Mutex<Option<SceneSample>> = std::sync::Mutex::new(None);

/// Publishes scene facts copied by a synchronous native hook, never by a worker.
pub(super) fn observe_scene(ready: Option<bool>, training: bool) {
    if let Ok(mut sample) = SCENE_SAMPLE.try_lock() {
        *sample = Some(SceneSample { seen: std::time::Instant::now(), ready, training });
    }
}

fn scene_sample(now: std::time::Instant) -> Option<SceneSample> {
    let sample = (*SCENE_SAMPLE.try_lock().ok()?)?;
    (now.saturating_duration_since(sample.seen) < std::time::Duration::from_millis(250)).then_some(sample)
}

/// Refreshes local controller presence for menu rendering.
pub(super) fn observe_menu_controller(now: std::time::Instant) {
    #[cfg(not(test))]
    menu::observe_menu_controller(now);
    #[cfg(test)]
    let _ = now;
}

pub(super) fn clear_master_presentation() {
    #[cfg(not(test))]
    menu::clear();
}

pub(super) fn show_master_status(enabled: bool) {
    #[cfg(not(test))]
    menu::show_master_status(enabled);
    #[cfg(test)]
    let _ = enabled;
}

// Loss of a local fighter callback (death/respawn) is not proof the match
// ended. Release retained session data only after the existing master match
// guard unlocks; the renderer handles that one-shot cleanup without new queries.
/// Defers battle-session cleanup until the master match guard is released.
static CLEANUP_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Reads the deferred cleanup request with acquire ordering.
pub(super) fn cleanup_pending() -> bool {
    CLEANUP_PENDING.load(std::sync::atomic::Ordering::Acquire)
}

// Run only from the existing mapper callback, before it acquires STATE.
// Applying a save result can allocate menu drafts; cleanup frees editor data.
// Neither belongs inside the shared ImGui/GPU command-submission callback.
/// Applies completed save results and eligible cleanup outside shared callbacks.
pub(super) fn poll_maintenance() {
    use std::sync::atomic::Ordering;
    #[cfg(not(test))]
    menu::finish_deferred_clear();
    let cleanup = cleanup_pending() && !super::MASTER_IN_MATCH.load(Ordering::Acquire);
    if !cleanup && !save::has_result() {
        return;
    }
    let Ok(mut state) = super::STATE.try_lock() else {
        return;
    };
    let cleanup =
        cleanup && !state.presentation.menu_battle_active && !super::MASTER_IN_MATCH.load(Ordering::Acquire);
    if let Some(menu) = state.presentation.settings_menu.as_mut() {
        if cleanup {
            menu.end_match();
        }
        if save::has_result() {
            menu.poll_save_result();
        }
    } else {
        // The owner may have been removed after Training ended. Join only an
        // already-finished worker and release its result instead of retaining it.
        drop(save::poll_completion());
        if cleanup {
            CLEANUP_PENDING.store(false, Ordering::Release);
        }
    }
}

#[derive(Default)]
/// Per-fighter menu selections and derived runtime caches.
pub(super) struct SettingsMenu {
    preferences: MenuPreferences,
    saved_preferences: MenuPreferences,
    settings_notice: Option<String>,
    reset_assistance: bool,
    /// Selections retained by native fighter kind.
    selections: BTreeMap<i32, MenuSelection>,
    /// Native fighter kind currently selected by the menu.
    kind: Option<i32>,
    recent_fighters: [Option<i32>; 4],
    pending_page: Option<u8>,
    pending_batch: Option<std::sync::Arc<Vec<save::Job>>>,
    clipboard: Option<std::sync::Arc<kirby_assist_core::sequence_config::Sequence>>,
    clipboard_fighter: Option<i32>,
    /// Buttons consumed by the menu on the latest input sample.
    pub consumed: u32,
    /// Native button mask selected for forwarding.
    pub native_buttons: u32,
    /// Built-in menu consumption mask from the latest selection input.
    pub builtin_consumed: u32,
    /// Whether the ledge-assist hold is active.
    pub ledge_held: bool,
    /// Whether the current selection is in gameplay scope.
    scope: bool,
    /// Maintenance can finish deletion between gameplay polls.
    recipe_deleted: bool,
    /// Cache of effective settings for the current selection.
    resolved: SelectionCache,
    /// Revision of the last successfully published view.
    view_revision: Option<u64>,
    /// Effective auto-mash value retained across selection resets.
    auto_mash: Option<bool>,
    // Retain a real release through first profile selection/session reset.
    /// Physical button/layout snapshot replayed after a fresh selection is initialized.
    passthrough_buttons: Option<(u32, kirby_assist_core::shared::native_input::ControlLayout)>,
    /// Defers the request to open the quick menu until selection input.
    open_requested: bool,
    /// Defers restoration of saved training state until gameplay resumes.
    resume_saved_state: bool,
}

/// One cache per active fighter. Rule changes invalidate settings, but moving
/// the selection or toggling preview never recompiles the reaction library.
#[derive(Default)]
struct SelectionCache {
    revision: Option<(i32, u64, bool)>,
    rules: Option<Box<Resolved>>,
    playback: Option<PlaybackKey>,
    settings: Option<AssistSettings>,
}

#[derive(PartialEq)]
struct PlaybackKey {
    choices: [usize; PresetSlot::COUNT],
    preview: Option<PresetSlot>,
    testing: bool,
    drafts: bool,
}

impl SelectionCache {
    fn revision(kind: i32, selection: &MenuSelection) -> (i32, u64, bool) {
        (kind, selection.recipe_revision, selection.uses_recipe_drafts())
    }

    fn rules_for(&self, kind: i32, selection: &MenuSelection) -> Option<&Resolved> {
        if self.revision != Some(Self::revision(kind, selection)) { return None; }
        self.rules.as_deref()
    }

    fn refresh_rules(&mut self, kind: i32, selection: &mut MenuSelection, options: &MenuPresets) {
        let revision = Self::revision(kind, selection);
        if self.revision == Some(revision) { return; }
        self.revision = Some(revision);
        self.playback = None;
        self.rules = match selection.resolve_reactions(options) {
            Ok(rules) if rules.len > 0 => Some(Box::new(rules)),
            Ok(_) => None,
            Err(error) => {
                selection.save_status = Some(error);
                selection.view_changed();
                None
            }
        };
    }

    fn refresh_settings(&mut self, selection: &MenuSelection, profile: &FighterProfile, base: AssistSettings) {
        let key = PlaybackKey {
            choices: selection.choices,
            preview: selection.preview_slot,
            testing: selection.testing_sequence(),
            drafts: selection.uses_recipe_drafts(),
        };
        if self.playback.as_ref() == Some(&key) { return; }
        self.settings = Some(selection.settings(&profile.menu_options, profile.apply(base)));
        self.playback = Some(key);
    }
}

fn route_preferences(
    selection: &mut MenuSelection, options: &MenuPresets, input: MenuInput,
    preferences: &mut MenuPreferences, saved: &MenuPreferences, reset: &mut bool, notice: &mut Option<String>,
) -> u32 {
    selection.sync_appearance(preferences.appearance);
    selection.favorite_fighters = preferences.favorite_fighters;
    if selection.assistance_off != preferences.assistance_off {
        selection.assistance_off = preferences.assistance_off;
        selection.appearance_status = None;
        selection.content_changed();
    }
    let mask = route_input(selection, options, input);
    *reset |= preferences.assistance_off != selection.assistance_off;
    preferences.favorite_fighters = selection.favorite_fighters;
    preferences.appearance = selection.appearance;
    preferences.assistance_off = selection.assistance_off;
    if selection.preferences_modified != (*preferences != *saved) {
        selection.preferences_modified = *preferences != *saved;
        selection.content_changed();
    }
    if !selection.menu_hidden && (selection.appearance_page() || selection.tcp_page()) {
        if let Some(message) = notice.take() {
            selection.appearance_status = Some(message);
            selection.content_changed();
        }
    }
    mask
}

/// Routes local edits and permits live recipe tests only in Training gameplay.
pub(super) fn route_input(selection: &mut MenuSelection, options: &MenuPresets, input: MenuInput) -> u32 {
    let input = input.for_gameplay(!selection.assistance_off);
    let MenuInput { bindings_blocked, buttons, training, .. } = input;
    // Scene permission was copied before the caller acquired STATE. Do
    // not call native game functions from this locked menu adapter.
    input.prepare_bindings(selection);
    #[cfg(not(test))]
    if selection.appearance_page() {
        selection.sync_menu_controllers(
            super::master_switch::player() as u8,
            super::master_switch::CONNECTED.load(std::sync::atomic::Ordering::Acquire),
        );
    }
    if selection.tcp_page() {
        selection.sync_reader_controls(transport::reader_available(), !transport::reader_enabled());
    }
    let choices_before = (selection.choices, selection.recipe_revision);
    let consumed = if selection.waits_for_save(save::busy())
        && (save::live_saving() || selection.editing_allowed() && selection.preview_allowed() == training)
    {
        selection.wait_for_save(buttons)
    } else {
        selection.input_with_permissions(buttons, options, true, training)
    };
    #[cfg(not(test))]
    if std::mem::take(&mut selection.editor_toggle_requested) && !selection.menu_hidden && selection.tcp_page() {
        super::live_editor::toggle();
    }
    let toggle_reader = std::mem::take(&mut selection.reader_toggle_requested);
    let toggle_tcp = std::mem::take(&mut selection.telemetry_toggle_requested);
    #[cfg(not(test))]
    if !selection.menu_hidden && selection.appearance_page() {
        if let Some(next) = selection.player_request.take() {
            super::master_switch::request(next);
        }
    }
    if !selection.menu_hidden && selection.tcp_page() {
        let available = transport::reader_available();
        if available && toggle_reader {
            transport::set_reader_enabled(!transport::reader_enabled());
        } else if available && toggle_tcp {
            transport::set_enabled(!transport::status().enabled);
        }
        selection.sync_reader_controls(available, !transport::reader_enabled());
    }
    if std::mem::take(&mut selection.save_settings_requested) {
        let settings = MenuPreferences {
            appearance: selection.appearance.validated(),
            assistance_off: selection.assistance_off,
            favorite_fighters: selection.favorite_fighters,
        };
        selection.appearance_status = Some(save::request_settings(settings, input.available));
        selection.content_changed();
    }
    if !training && !bindings_blocked && selection.preview_slot.is_some_and(|slot| !slot.is_button()) {
        selection.preview_slot = None;
    }
    // capture_binding_input already refreshed these once. Repeat only when
    // this menu input actually changed a choice or its recipe metadata.
    if choices_before != (selection.choices, selection.recipe_revision) {
        selection.refresh_native_bindings(options);
    }
    consumed
}

#[cfg(not(test))]
fn publish_changed(revision: &mut Option<u64>, profile: &FighterProfile, selection: &MenuSelection, mash: bool) {
    if *revision != Some(selection.revision) && menu::publish(profile, selection, mash) {
        *revision = Some(selection.revision);
    }
}

// Both live and retained menu pages edit the same session preference.
fn apply_mash_toggle(value: &mut Option<bool>, default: bool, selection: &MenuSelection) {
    let enabled = value.get_or_insert(default);
    if selection.toggle_mash {
        *enabled = !*enabled;
    }
}

impl SettingsMenu {
    #[cfg(test)]
    pub(super) fn test_view_revision(&self) -> Option<(u64, u64)> {
        self.current().map(|s| (s.revision, s.content_revision))
    }
    /// Returns the selection for the currently selected fighter.
    pub(super) fn visible(&self) -> bool {
        self.current().is_some_and(|s| !s.menu_hidden)
    }

    fn current(&self) -> Option<&MenuSelection> {
        self.kind.and_then(|kind| self.selections.get(&kind))
    }
    /// Returns the mutable selection for the currently selected fighter.
    fn current_mut(&mut self) -> Option<&mut MenuSelection> {
        let kind = self.kind?;
        self.selections.get_mut(&kind)
    }
    /// The active selection while its fighter is in gameplay scope.
    fn scoped(&self) -> Option<&MenuSelection> {
        self.current().filter(|_| self.scope)
    }
    /// Native fighter changes can precede the next mapper/menu poll. Never
    /// expose a previous fighter's automatic rules or ranges in that gap.
    pub fn for_fighter(&self, kind: i32) -> Option<&Self> {
        (self.kind == Some(kind)).then_some(self)
    }

    pub(super) fn binding_status(&self) -> &'static str {
        self.scoped().map_or("Waiting for local fighter", MenuSelection::binding_status)
    }

    /// Returns the active preview slot from the current selection.
    pub fn preview_slot(&self) -> Option<PresetSlot> {
        self.current().and_then(|s| s.preview_slot)
    }
    /// Polls the save worker and reconciles a completed result.
    pub(super) fn poll_save_result(&mut self) {
        match save::poll_completion() {
            Some(save::Completion::Fighter(result)) => self.apply_save_result(*result, PROFILES.get()),
            Some(save::Completion::Settings(result)) => {
                if let Ok(saved) = &result { self.saved_preferences = *saved; }
                self.settings_notice = Some(match result {
                    Ok(saved) if saved == self.preferences => "Saved config.toml".into(),
                    Ok(_) => "Saved earlier settings; newer edits unsaved".into(),
                    Err(error) => format!("Save failed: {error}"),
                });
            }
            None => {}
        }
    }
    pub(super) fn assistance_off(&self) -> bool {
        self.preferences.assistance_off
    }

    pub(super) fn take_assistance_reset(&mut self) -> bool {
        std::mem::take(&mut self.reset_assistance)
    }

    /// Combines the base enablement with current ledge/sequence holds.
    pub fn sequence_enabled(&self, base: bool) -> bool {
        base || self.ledge_held || self.scoped().is_some_and(|s| s.preview_slot.is_some())
    }
    /// Queries whether the scoped selection reserves automatic modes.
    pub fn reserves_automatic_modes(&self) -> bool {
        self.scoped().is_some_and(|s| s.reserves_automatic_modes())
    }
    /// Ends the current selection's preview and updates its revision.
    pub fn record_preview_result(&mut self, (step, reason): (u8, &'static str)) {
        if let Some(selection) = self.current_mut() {
            selection.end_playback(Some((step, reason)));
        }
    }
    pub fn finish_preview(&mut self) {
        if let Some(selection) = self.current_mut() {
            selection.end_playback(None);
        }
    }
    /// Reads ledge-trump hold state only from the scoped selection.
    pub fn ledge_trump_held(&self) -> bool {
        self.scoped().is_some_and(MenuSelection::ledge_trump_held)
    }
    pub fn button_repeat_released(&self) -> bool {
        self.scoped().is_some_and(MenuSelection::button_repeat_released)
    }
    pub fn counter_bound(&self) -> bool {
        self.scoped().is_some_and(MenuSelection::counter_bound)
    }
    pub fn counter_held(&self) -> bool {
        self.scoped().is_some_and(MenuSelection::counter_held)
    }
    /// Reads hold-only spacing state from the scoped selection.
    pub fn auto_spacing_held(&self) -> bool {
        !self.counter_held() && self.scoped().is_some_and(MenuSelection::auto_spacing_held)
    }
    pub fn safety_jump_pressed(&self) -> bool {
        self.scoped().is_some_and(MenuSelection::safety_jump_pressed)
    }
    /// Use the same filtered controls in fighter decisions and mapper arbitration.
    pub fn gameplay_buttons(&self) -> u32 {
        kirby_assist_core::settings_menu::observation_buttons(
            self.native_buttons,
            self.consumed & !self.builtin_consumed,
        )
    }
    /// On a missed observation, fighter bindings pass through but navigation stays local.
    pub(super) fn navigation_consumed(&self) -> u32 {
        self.current().map_or(0, |s| s.navigation_consumed & self.consumed)
    }

    pub fn auto_shield_active(&self) -> bool {
        !self.counter_held() && self.scoped().is_some_and(|m| m.auto_shield)
    }
    pub fn manual_assist(&self) -> bool {
        self.scoped().is_some_and(|s| s.manual_assist)
    }
    pub fn combo_assist(&self) -> bool {
        self.scoped().is_some_and(|s| s.combo_assist)
    }
    /// Copies independent damage-stick preferences for the observed fighter.
    pub fn damage_sticks(&self, kind: i32, defaults: [bool; 2]) -> [bool; 2] {
        self.selections.get(&kind).map_or(defaults, |s| s.tuning.damage_sticks(defaults))
    }
    /// Returns the effective Auto Tech mode with startup fallback.
    pub fn auto_tech(&self, startup_default: bool) -> bool {
        self.current().map_or(startup_default, |s| s.auto_tech)
    }
    /// Reads grab-dodge enablement from the scoped selection.
    pub fn grab_dodge_enabled(&self) -> bool {
        self.scoped().and_then(|s| s.tuning_toggle(MenuRow::GrabDodge)) == Some(true)
    }
    /// Reads out-of-shield assistance from the scoped selection.
    pub fn out_of_shield_enabled(&self) -> bool {
        self.scoped().and_then(|s| s.tuning_toggle(MenuRow::OutOfShield)) == Some(true)
    }
    /// Defers training ledge-hold restoration until gameplay input.
    pub fn resume_saved_state(&mut self) {
        self.resume_saved_state = true;
    }
    /// Returns idle crouch and the directions enabled by the Auto Tilt switch.
    pub fn posture_modes(&self) -> (bool, TiltSettings) {
        let Some((kind, selection)) = self.kind.zip(self.scoped()) else {
            return (false, TiltSettings::default());
        };
        let tilts = if selection.manual_assist && selection.tilt_turn {
            selection.tuning.tilt_turn()
        } else {
            TiltSettings::default()
        };
        (
            selection.manual_assist
                && kirby_assist_core::config::button_bindings::Mode::IdleCrouch.supports(kind)
                && selection.idle_crouch,
            tilts,
        )
    }
    /// Schedules the quick menu to open on the next input update.
    pub fn request_open(&mut self) {
        self.open_requested = true;
    }
    /// Returns stored tuning for `kind` only when it is the active fighter.
    pub fn fighter_tuning(&self, kind: i32) -> kirby_assist_core::config::fighter::Tuning {
        self.for_fighter(kind).and_then(Self::current).map_or(Default::default(), |s| s.tuning)
    }
    /// Returns resolved rules only when they contain enabled menu controls.
    pub fn rule_config(&self) -> Option<&Resolved> {
        if !self.scoped()?.auto_react {
            return None;
        }
        self.automatic_rules().filter(|r| r.has_simple_events())
    }
    pub fn automatic_rules(&self) -> Option<&Resolved> {
        self.resolved.rules_for(self.kind?, self.scoped()?)
    }

    /// Grab avoidance owns its follow-up toggle independently of Auto react.
    /// Only its own event recipe may punish a confirmed grab dodge.
    pub fn grab_dodge_sequence(&self) -> Option<&kirby_assist_core::sequence_config::Sequence> {
        if !self.grab_dodge_enabled() {
            return None;
        }
        self.automatic_rules()?.automatic_sequence(AutomaticEvent::GrabDodged)
    }

    pub fn automatic_sequences(&self) -> AutomaticConfig<'_> {
        let Some(rules) = self.automatic_rules() else { return AutomaticConfig::default() };
        AutomaticConfig {
            shield_grab: rules.automatic_sequence(AutomaticEvent::ShieldGrab),
            backup: rules.automatic_sequence(AutomaticEvent::ShieldBackup),
        }
    }

    pub fn automatic_limits(&self) -> [Option<(f32, f32)>; 3] {
        let actions = self.automatic_sequences();
        [None, actions.shield_grab, actions.backup].map(|entry| {
            entry.map(|sequence| (sequence.reaction.max, sequence.reaction.height))
        })
    }
    /// Records physical passthrough input for the selected fighter's binding state.
    pub fn observe_passthrough(
        &mut self,
        buttons: u32,
        layout: kirby_assist_core::shared::native_input::ControlLayout,
    ) {
        self.passthrough_buttons = Some((buttons, layout));
        for selection in self.selections.values_mut() {
            selection.observe_physical_passthrough(buttons, layout);
        }
    }
    /// Returns retained auto-mash state or the startup default.
    pub fn auto_mash(&self, startup_default: bool) -> bool {
        self.auto_mash.unwrap_or(startup_default)
    }
    fn pass_through(&mut self, buttons: u32) {
        self.consumed = 0;
        self.builtin_consumed = 0;
        self.native_buttons = buttons;
        self.scope = false;
        self.ledge_held = false;
    }

    /// Drops current scope, pending actions, and derived caches without deleting profiles.
    pub fn invalidate(&mut self) {
        self.recipe_deleted = false;
        self.ledge_held = false;
        self.scope = false;
        if let Some(selection) = self.current_mut() {
            selection.end_playback(None);
            selection.cancel_actions();
        }
        // Saved metadata remains valid through damage, death and respawn.
    }
    /// Enters match scope and initializes state for the observed session.
    pub fn begin_match(&mut self) {
        // A positively observed new battle supersedes deferred cleanup for the
        // previous battle. Never let the render callback discard its new menu.
        CLEANUP_PENDING.store(false, std::sync::atomic::Ordering::Release);
        self.invalidate();
        self.consumed = 0;
        for selection in self.selections.values_mut() {
            selection.begin_match();
        }
        self.view_revision = None;
    }
    /// Ends match scope and conditionally releases retained session data.
    pub fn end_match(&mut self) {
        self.display_battle(false);
        self.resume_saved_state = false;
        self.open_requested = false;
        self.pending_page = None;
        self.invalidate();
        self.consumed = 0;
        self.release_selection(false);
        self.kind = None;
        CLEANUP_PENDING.store(false, std::sync::atomic::Ordering::Release);
        self.passthrough_buttons = None;
        self.resolved = SelectionCache::default();
        self.view_revision = None;
        #[cfg(not(test))]
        menu::clear();
    }
    /// Updates ImGui battle visibility without affecting menu state.
    pub fn display_battle(&self, active: bool) {
        #[cfg(not(test))]
        menu::set_battle_active(active);
        #[cfg(test)]
        let _ = active;
    }
    /// Routes menu-only physical input while a match and its selected controller
    /// remain valid but the local fighter callback is temporarily absent.
    /// This retains the current selection and presentation without authorizing
    /// gameplay settings, native input injection, or new binding activation.
    pub fn input_retained_presentation(&mut self, input: MenuInput) -> u32 {
        // A scene can outlive its fighter selection. Bootstrap a menu, never a gameplay route.
        if input.available && self.current().is_none() {
            self.input(MenuInput {
                fighter_kind: None,
                gameplay: false,
                ..input.for_gameplay(false)
            });
            return self.consumed;
        }
        let active = self.kind.filter(|_| input.available).and_then(|kind| {
            Some((kind, PROFILES.get()?.profile(kind)?, self.selections.get_mut(&kind)?))
        });
        let Some((kind, profile, selection)) = active else {
            self.pass_through(input.buttons);
            return 0;
        };
        selection.set_fighter_browser(false, &[]);
        self.scope = false;
        self.consumed = route_preferences(selection, &profile.menu_options, input.for_gameplay(false),
            &mut self.preferences, &self.saved_preferences, &mut self.reset_assistance, &mut self.settings_notice);
        apply_mash_toggle(&mut self.auto_mash, input.mash_default, selection);
        self.builtin_consumed = selection.builtin_consumed;
        self.native_buttons = input.buttons;
        self.ledge_held = false;
        self.resolved = SelectionCache::default();
        persistence::request_saves(selection, kind, &profile.menu_options, input.available, &mut self.pending_batch);
        #[cfg(not(test))]
        {
            menu::publish_battle_hud(selection);
            publish_changed(&mut self.view_revision, profile, selection, self.auto_mash.unwrap_or(input.mash_default));
        }
        self.consumed
    }

    /// Routes one physical-input sample, refreshes derived caches, and publishes changed views.
    /// Returns true when navigation or a tool change requires releasing old proposals.
    pub fn input(&mut self, input: MenuInput) -> bool {
        let MenuInput { available, gameplay, fighter_kind: kind, physical, buttons, layout, .. } = input;
        let profiles = PROFILES.get();
        let live_profile = kind.and_then(|k| profiles?.profile(k));
        let fighter_present = live_profile.is_some();
        let browsing = !fighter_present && !gameplay && available
            && !super::MASTER_IN_MATCH.load(std::sync::atomic::Ordering::Acquire);
        let request = self.current_mut().and_then(|s| s.fighter_request.take());
        let requested = request.filter(|&id| browsing && profiles.is_some_and(|p| p.profile(id).is_some()));
        let kind = if fighter_present {
            self.pending_page = None;
            kind
        } else if let Some(id) = requested {
            if self.kind != Some(id) {
                self.pending_page = self.current().map(MenuSelection::current_page);
            }
            Some(id)
        } else {
            self.kind
                .or_else(|| self.selections.keys().next().copied())
                .or_else(|| profiles?.all_profiles().next().map(|profile| profile.fighter_kind))
        };
        let profile = live_profile.or_else(|| profiles?.profile(kind?));
        let gameplay = gameplay && fighter_present;

        let (Some(kind), Some(profile)) = (kind, profile.filter(|_| available)) else {
            #[cfg(not(test))]
            menu::clear_battle_hud();
            self.invalidate();
            self.observe_passthrough(physical, layout);
            self.pass_through(buttons);
            return false;
        };
        if self.kind != Some(kind) {
            self.switch_fighter(kind);
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = self.selections.entry(kind) {
            let Some(selection) = new_selection_from_library(profile, kind, input.grab_default, input.tech_default, super::SEQUENCES.get())
            else {
                self.pass_through(buttons);
                return false;
            };
            entry.insert(selection);
        }
        self.poll_save_result();
        self.scope = gameplay;
        let selection = self.selections.get_mut(&kind).unwrap();
        selection.set_fighter_browser(browsing, if browsing { fighter_roster() } else { &[] });
        if let Some(page) = self.pending_page.take().filter(|_| browsing) {
            selection.reset_inputs();
            selection.set_training_category(page);
            selection.menu_hidden = false;
        }
        selection.recent_fighters = self.recent_fighters;
        if selection.clipboard.is_none() && self.clipboard.is_some() {
            selection.clipboard.clone_from(&self.clipboard);
            selection.clipboard_fighter = self.clipboard_fighter;
        }
        selection.set_damage_defaults(input.damage_defaults);
        // Apply after new-profile/reset_inputs, which deliberately disarms L.
        if let Some((buttons, layout)) = self.passthrough_buttons.take() {
            selection.observe_physical_passthrough(buttons, layout);
        }
        if self.resume_saved_state && gameplay {
            selection.resume_training_ledge_hold();
            self.resume_saved_state = false;
        }
        let options = &profile.menu_options;
        let route = input.for_gameplay(gameplay);
        self.consumed = route_preferences(selection, options, route,
            &mut self.preferences, &self.saved_preferences, &mut self.reset_assistance, &mut self.settings_notice);
        self.scope &= !self.preferences.assistance_off;
        #[cfg(not(test))]
        if fighter_present {
            menu::publish_battle_hud(selection);
        } else {
            menu::clear_battle_hud();
        }
        if self.open_requested {
            self.open_requested = false;
            // A Training modal can interrupt any editor or page. Restore the
            // binding choices and page flags before entering the quick menu.
            let page = u8::from(selection.current_page() == 1);
            selection.set_training_category(page);
            selection.show_quick();
            selection.refresh_native_bindings(options);
        }
        self.native_buttons = selection.native_buttons(buttons);
        self.builtin_consumed = selection.builtin_consumed;
        self.resolved.refresh_rules(kind, selection, options);
        apply_mash_toggle(&mut self.auto_mash, input.mash_default, selection);
        let deleted = gameplay && !input.bindings_blocked && std::mem::take(&mut self.recipe_deleted);
        let changed = selection.cancel_pending || deleted;
        if !gameplay && !input.bindings_blocked {
            selection.end_playback(None);
            selection.cancel_actions();
        }
        self.ledge_held = self.scope && (selection.preview_slot.is_some() || selection.ledge_held(buttons));
        self.resolved.refresh_settings(selection, profile, input.base);
        persistence::request_saves(selection, kind, options, available, &mut self.pending_batch);

        #[cfg(not(test))]
        publish_changed(&mut self.view_revision, profile, selection, self.auto_mash.unwrap_or(input.mash_default));
        changed
    }
    fn release_selection(&mut self, hide: bool) {
        let Some(selection) = self.kind.and_then(|kind| self.selections.get_mut(&kind)) else { return };
        selection.reset_inputs();
        selection.menu_hidden |= hide;
        if selection.clipboard.is_some() {
            self.clipboard = selection.clipboard.take();
            self.clipboard_fighter = selection.clipboard_fighter.take();
        }
    }

    /// Clear live inputs and retain unsaved work across fighter changes.
    fn switch_fighter(&mut self, kind: i32) {
        #[cfg(not(test))]
        menu::clear_battle_hud();
        self.invalidate();
        if let Some(previous) = self.kind {
            let index = self.recent_fighters.iter().position(|id| *id == Some(previous)).unwrap_or(3);
            self.recent_fighters[..=index].rotate_right(1);
            self.recent_fighters[0] = Some(previous);
            self.release_selection(true);
        }
        // Retain only unfinished work or the recipient of an outstanding save.
        let pending = save::busy() || save::has_result();
        self.selections.retain(|id, s| *id == kind || s.has_edits() || s.has_pending_rename() || pending);
        self.kind = Some(kind);
        self.resolved = SelectionCache::default();
        self.view_revision = None;
        if let Some(selection) = self.selections.get_mut(&kind) {
            selection.reset_inputs();
        }
    }
    /// Returns scoped resolved settings when available, otherwise applies startup settings.
    pub fn settings(&self, kind: Option<i32>, startup: &AssistSettings) -> AssistSettings {
        if self.scope && self.kind == kind {
            if let Some(resolved) = self.resolved.settings.as_ref() {
                return AssistSettings { enabled: self.sequence_enabled(startup.enabled), ..*resolved };
            }
            let base = super::settings_for_fighter(kind, *startup);
            return AssistSettings { enabled: self.sequence_enabled(base.enabled), ..base };
        }
        super::settings_for_fighter(kind, *startup)
    }
}
fn fighter_roster() -> &'static [(i32, &'static str)] {
    static ROSTER: std::sync::OnceLock<Vec<(i32, &'static str)>> = std::sync::OnceLock::new();
    let Some(profiles) = PROFILES.get() else { return &[]; };
    ROSTER.get_or_init(|| {
        let mut list: Vec<_> = profiles.all_profiles().map(|p| (p.fighter_kind, p.name)).collect();
        list.sort_unstable_by_key(|entry| entry.1);
        list
    })
}
fn selection_from_catalog(
    profile: &FighterProfile, kind: i32, catalog: &kirby_assist_core::sequence_config::Catalog,
) -> MenuSelection {
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.load_saved_recipes(&profile.menu_options, catalog, kind);
    selection.tuning = catalog.tuning.get(&kind).copied().unwrap_or_default();
    selection.saved_tuning = selection.tuning;
    selection
}

/// Creates a menu selection initialized from saved recipes and tuning.
fn new_selection_from_library(
    profile: &FighterProfile,
    kind: i32,
    grab_default: bool,
    tech_default: bool,
    saved: Option<&std::sync::Mutex<kirby_assist_core::sequence_config::SequenceLibrary>>,
) -> Option<MenuSelection> {
    let mut selection = if let Some(saved) = saved {
        let library = match saved.try_lock() {
            Ok(library) => library,
            Err(std::sync::TryLockError::Poisoned(error)) => error.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        };
        let catalog = library.for_fighter(kind);
        drop(library);
        selection_from_catalog(profile, kind, &catalog)
    } else {
        let mut selection = MenuSelection::new(&profile.menu_options);
        selection.apply_fighter_bindings(&profile.menu_options, kind);
        selection
    };
    selection.tuning_values[kirby_assist_core::config::fighter::GRAB_DODGE_DEFAULT] = f32::from(grab_default);
    #[cfg(not(test))]
    {
        selection.native_body_available = crate::reader_client::hurtboxes::verified();
    }
    selection.auto_tech = tech_default;
    Some(selection)
}

/// Installs the renderer callbacks in the Standard plugin.
pub(super) fn install() {
    #[cfg(not(test))]
    menu::install();
}

#[cfg(test)]
owned_menu_tests! { adapter;
    #[path = "../../tests/unit/live/settings_menu/save_completion_tests.rs"]
    /// Host regressions for save-result reconciliation and completion behavior.
    mod save_completion_tests;
}
