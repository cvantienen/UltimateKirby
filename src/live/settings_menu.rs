//! Cached per-fighter menu selections and settings. No playback, target
//! acquisition, or combo reads; resolve response metadata only on edits.
//! Technical: Manages cached per-fighter menu state, edit handling, and publication
//! of the selected runtime settings.
//! Plain English: This module keeps the in-game settings menu and current choices
//! up to date.
use super::PROFILES;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::presets::MenuPresets;
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfile;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::posture::TiltSettings;
use kirby_assist_core::settings_menu::MenuSelection;
use kirby_assist_core::live_input::LiveConfig;
use std::collections::BTreeMap;

#[path = "settings_menu/cache.rs"]
mod cache;
#[path = "settings_menu/persistence.rs"]
mod persistence;
use cache::{ResolvedSettings, RuleCache};
#[cfg(test)]
#[allow(unused_imports)]
use persistence::request_single_save as request_saves;
use preferences::update_appearance;

/// One mapper-frame snapshot consumed by the settings menu.
#[derive(Clone, Copy)]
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
#[path = "settings_menu/preferences.rs"]
mod preferences;
#[path = "settings_menu/save.rs"]
/// Serialized background worker and persistence implementation.
mod save;

// Host adapters and worker tests share the same process-wide save globals.
// Serialize simulated mapper polling with worker tests just as STATE does in game.
#[cfg(test)]
/// Serializes host-side tests that share save-worker globals.
pub(super) fn save_test_guard() -> std::sync::MutexGuard<'static, ()> {
    save::WORKER_TEST.lock().unwrap()
}

/// Performs startup recovery of an interrupted saved-file update.
pub(super) fn recover_saved_file() {
    if let Err(error) = preferences::recover(kirby_assist_core::central_config::CONFIG_PATH) {
        println!("[kirby_assist] startup: shared configuration recovery deferred ({error})");
    }
    save::recover()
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
        *sample = Some(SceneSample {
            seen: std::time::Instant::now(),
            ready,
            training,
        });
    }
}

fn scene_sample(now: std::time::Instant) -> Option<SceneSample> {
    let sample = (*SCENE_SAMPLE.try_lock().ok()?)?;
    (now.saturating_duration_since(sample.seen) < std::time::Duration::from_millis(250))
        .then_some(sample)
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
    if !cleanup && !save::has_result() && !preferences::has_result() {
        return;
    }
    let Ok(mut state) = super::STATE.try_lock() else {
        return;
    };
    let cleanup = cleanup
        && !state.presentation.menu_battle_active
        && !super::MASTER_IN_MATCH.load(Ordering::Acquire);
    if let Some(menu) = state.presentation.settings_menu.as_mut() {
        if cleanup {
            menu.end_match();
        }
        if save::has_result() {
            menu.poll_save_result();
        }
        menu.poll_appearance_result();
    } else {
        // The owner may have been removed after Training ended. Join only an
        // already-finished worker and release its result instead of retaining it.
        drop(save::poll());
        drop(preferences::poll(Default::default()));
        if cleanup {
            CLEANUP_PENDING.store(false, Ordering::Release);
        }
    }
}

/// Advances the general selection revision with wrapping arithmetic.
fn bump_revision(selection: &mut MenuSelection) {
    selection.revision = selection.revision.wrapping_add(1);
}
/// Advances both general and visible-content revisions.
fn bump_content(selection: &mut MenuSelection) {
    bump_revision(selection);
    selection.content_revision = selection.content_revision.wrapping_add(1);
}
#[derive(Default)]
/// Per-fighter menu selections and derived runtime caches.
pub(super) struct SettingsMenu {
    appearance: kirby_assist_core::settings_menu::Appearance,
    appearance_status: Option<String>,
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
    resolved: ResolvedSettings,
    /// Revision of the last successfully published view.
    view_revision: Option<u64>,
    /// Cache for resolved automatic reaction recipes.
    rules: RuleCache,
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
/// Keep physical binding edges intact, but never reserve Minus or open navigation.
pub(super) fn bindings_only(
    selection: &mut MenuSelection,
    options: &MenuPresets,
    input: MenuInput,
) -> u32 {
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    selection.menu_hidden = true;
    selection.block_binding_starts(input.bindings_blocked);
    selection.preserve_safety_jump(input.safety_jump);
    selection.set_binding_input(input.physical, input.layout);
    selection.input_with_permissions(input.buttons & !MAPPER_MINUS, options, false, false)
        & !MAPPER_MINUS
}

/// Routes local edits and permits live recipe tests only in Training gameplay.
pub(super) fn route_input(
    selection: &mut MenuSelection,
    options: &MenuPresets,
    input: MenuInput,
) -> u32 {
    let MenuInput { bindings_blocked, safety_jump, buttons, physical, layout, training, .. } = input;
    // Scene permission was copied before the caller acquired STATE. Do
    // not call native game functions from this locked menu adapter.
    selection.block_binding_starts(bindings_blocked);
    selection.preserve_safety_jump(safety_jump);
    selection.set_binding_input(physical, layout);
    let choices_before = (selection.choices, selection.recipe_revision);
    let consumed = if selection.waits_for_save(save::busy())
        && selection.editing_allowed() && selection.preview_allowed() == training
    {
        selection.wait_for_save(buttons)
    } else {
        selection.input_with_permissions(buttons, options, true, training)
    };
    if !training
        && !bindings_blocked
        && selection.preview_slot.is_some_and(|slot| !slot.is_button())
    {
        selection.preview_slot = None;
    }
    // capture_binding_input already refreshed these once. Repeat only when
    // this menu input actually changed a choice or its recipe metadata.
    if choices_before != (selection.choices, selection.recipe_revision) {
        selection.refresh_native_bindings(options);
    }
    consumed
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
    pub(super) fn load_appearance(&mut self) {
        (self.appearance, self.appearance_status) = preferences::load();
    }

    /// Returns the selection for the currently selected fighter.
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
        if let Some(result) = save::poll() {
            self.apply_save_result(result, PROFILES.get());
        }
    }
    fn poll_appearance_result(&mut self) {
        if let Some(message) = preferences::poll(self.appearance) {
            self.appearance_status = Some(message.clone());
            if let Some(selection) = self.current_mut() {
                selection.appearance_status = Some(message);
                bump_content(selection);
            }
        }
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
    /// Reads hold-only spacing state from the scoped selection.
    pub fn auto_spacing_held(&self) -> bool {
        self.scoped().is_some_and(MenuSelection::auto_spacing_held)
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
    pub fn auto_shield_active(&self, ledge_active: bool, ledge_shield: bool) -> bool {
        self.scoped()
            .is_some_and(|m| m.auto_shield_active(ledge_active, ledge_shield))
    }
    pub fn manual_assist(&self) -> bool {
        self.current().is_none_or(|s| s.manual_assist)
    }
    pub fn combo_assist(&self) -> bool {
        self.current().is_none_or(|s| s.combo_assist)
    }
    pub fn counter_held(&self) -> bool {
        self.scoped().is_some_and(MenuSelection::counter_held)
    }
    /// Copies independent damage-stick preferences for the observed fighter.
    pub fn damage_sticks(&self, kind: i32, defaults: [bool; 2]) -> [bool; 2] {
        self.selections.get(&kind).map_or(defaults, |s| {
            [
                s.tuning.0[kirby_assist_core::fighters::fighter_tuning::AUTO_DI_DEFAULT]
                    .map_or(defaults[0], |v| v == 1.0),
                s.tuning.0[kirby_assist_core::fighters::fighter_tuning::AUTO_SDI_DEFAULT]
                    .map_or(defaults[1], |v| v == 1.0),
            ]
        })
    }
    /// Returns the effective Auto Tech mode with startup fallback.
    pub fn auto_tech(&self, startup_default: bool) -> bool {
        self.current().map_or(startup_default, |s| s.auto_tech)
    }
    /// Reads grab-dodge enablement from the scoped selection.
    pub fn grab_dodge_enabled(&self) -> bool {
        self.scoped().is_some_and(|s| s.grab_dodge)
    }
    /// Reads out-of-shield assistance from the scoped selection.
    pub fn out_of_shield_enabled(&self) -> bool {
        self.scoped().is_some_and(|s| s.out_of_shield)
    }
    /// Defers training ledge-hold restoration until gameplay input.
    pub fn resume_saved_state(&mut self) {
        self.resume_saved_state = true;
    }
    /// Returns idle crouch and the directions enabled by the Auto Tilt switch.
    pub fn posture_modes(&self, config: &LiveConfig) -> (bool, TiltSettings) {
        let Some((kind, selection)) = self.kind.zip(self.scoped()) else {
            return (false, TiltSettings::default());
        };
        let tilts = if selection.manual_assist && selection.tilt_turn {
            config.auto_tilt_settings(Some((kind, selection.tuning)))
        } else {
            TiltSettings::default()
        };
        (
            selection.manual_assist
                && kind == kirby_assist_core::fighters::fighter_kinds::KIRBY
                && selection.idle_crouch,
            tilts,
        )
    }
    /// Schedules the quick menu to open on the next input update.
    pub fn request_open(&mut self) {
        self.open_requested = true;
    }
    /// Returns stored tuning for `kind` only when it is the active fighter.
    pub fn fighter_tuning(&self, kind: i32) -> kirby_assist_core::fighters::fighter_tuning::Tuning {
        self.for_fighter(kind)
            .and_then(Self::current)
            .map_or(Default::default(), |s| s.tuning)
    }
    /// Builds a fighter-specific reflect configuration for a live selection.
    pub fn reflect_config(
        &self,
        kind: i32,
    ) -> Option<kirby_assist_core::fighters::game_and_watch::Config> {
        let selection = self.for_fighter(kind)?.scoped()?;
        if selection.reflect_unavailable || !selection.auto_reflect {
            return None;
        }
        kirby_assist_core::fighters::game_and_watch::Config::for_fighter(kind, selection.tuning)
    }
    /// Builds an enabled counter from this fighter's saved settings.
    pub fn counter_config(
        &self,
        kind: i32,
    ) -> Option<kirby_assist_core::policies::counter::Config> {
        let selection = self.for_fighter(kind)?.scoped()?;
        if !selection.counter_held() {
            return None;
        }
        kirby_assist_core::policies::counter::Config::for_fighter(kind, selection.tuning)
    }
    /// Returns resolved rules only when they contain enabled menu controls.
    pub fn rule_config(&self) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
        if !self.scoped()?.roll_rules {
            return None;
        }
        self.current_rules().filter(|r| r.has_simple_events())
    }
    /// Selects cached rules matching the current scoped recipe revision.
    fn current_rules(&self) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
        let revision = self.scoped()?.recipe_revision;
        self.rules.get(self.kind?, revision)
    }
    /// Grab avoidance owns its follow-up toggle independently of Auto react.
    /// Only its own event recipe may punish a confirmed grab dodge.
    pub fn grab_dodge_sequence(&self) -> Option<&kirby_assist_core::sequence_config::Sequence> {
        if !self.scoped()?.grab_dodge {
            return None;
        }
        self.current_rules()?.automatic_sequence(
            kirby_assist_core::policies::reaction_rules::AutomaticEvent::GrabDodged,
        )
    }
    /// All Auto react recipes share a revision cache, independent of the
    /// individual mode switches that continue to control their admission.
    /// Builds the automatic-action view over the cached resolved recipes.
    pub fn automatic_sequences(
        &self,
    ) -> kirby_assist_core::policies::out_of_shield::AutomaticConfig<'_> {
        let rules = self.current_rules();
        kirby_assist_core::policies::out_of_shield::AutomaticConfig {
            shield_grab: rules.and_then(|r| {
                r.automatic_sequence(
                    kirby_assist_core::policies::reaction_rules::AutomaticEvent::ShieldGrab,
                )
            }),
            backup: rules.and_then(|r| {
                r.automatic_sequence(
                    kirby_assist_core::policies::reaction_rules::AutomaticEvent::ShieldBackup,
                )
            }),
        }
    }
    /// Returns configured time/distance limits for the three automatic recipes.
    pub fn automatic_limits(&self) -> [Option<(f32, f32)>; 3] {
        let r = self.automatic_sequences();
        [None, r.shield_grab, r.backup].map(|s| s.map(|s| (s.reaction.max, s.reaction.height)))
    }
    /// Returns cached resolved rules when at least one mode is enabled.
    pub fn automatic_rules(
        &self,
    ) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
        self.current_rules()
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
        if let Some(selection) = self.current_mut() {
            selection.reset_inputs();
        }
        if let Some(s) = self.kind.and_then(|k| self.selections.get_mut(&k)) {
            if s.clipboard.is_some() {
                self.clipboard = s.clipboard.take();
                self.clipboard_fighter = s.clipboard_fighter.take();
            }
        }
        self.kind = None;
        self.rules.clear();
        CLEANUP_PENDING.store(false, std::sync::atomic::Ordering::Release);
        self.passthrough_buttons = None;
        self.resolved = ResolvedSettings::default();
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
    /// True releases old proposals when navigating or changing a tool.
    /// Routes menu-only physical input while a match and its selected controller
    /// remain valid but the local fighter callback is temporarily absent.
    /// This retains the current selection and presentation without authorizing
    /// gameplay settings, native input injection, or new binding activation.
    pub fn input_retained_presentation(&mut self, input: MenuInput) -> u32 {
        let profile = self
            .kind
            .filter(|_| input.available)
            .and_then(|kind| Some((kind, PROFILES.get()?.profile(kind)?)))
            .filter(|(kind, _)| self.selections.contains_key(kind));
        let Some((kind, profile)) = profile else {
            self.consumed = 0;
            self.builtin_consumed = 0;
            self.native_buttons = input.buttons;
            self.scope = false;
            self.ledge_held = false;
            return 0;
        };
        let selection = self.selections.get_mut(&kind).unwrap();
        selection.set_fighter_browser(false, &[]);
        selection.appearance = self.appearance;
        if selection.appearance_status != self.appearance_status {
            selection.appearance_status.clone_from(&self.appearance_status);
        }
        self.scope = false;
        self.consumed = route_input(
            selection,
            &profile.menu_options,
            MenuInput { bindings_blocked: true, safety_jump: false, training: false, ..input },
        );
        update_appearance(selection, &mut self.appearance, &mut self.appearance_status);
        apply_mash_toggle(&mut self.auto_mash, input.mash_default, selection);
        self.builtin_consumed = selection.builtin_consumed;
        self.native_buttons = input.buttons;
        self.ledge_held = false;
        self.rules.clear();
        self.resolved = ResolvedSettings::default();
        persistence::request_saves(selection, kind, &profile.menu_options, input.available, &mut self.pending_batch);
        #[cfg(not(test))]
        {
            menu::publish_battle_hud(selection);
            if self.view_revision != Some(selection.revision)
                && menu::publish(
                    profile,
                    selection,
                    self.auto_mash.unwrap_or(input.mash_default),
                )
            {
                self.view_revision = Some(selection.revision);
            }
        }
        self.consumed
    }

    /// Routes one physical-input sample, refreshes derived caches, and publishes changed views.
    pub fn input(&mut self, input: MenuInput) -> bool {
        self.input_with_menu(input, true)
    }

    /// Diagnostic assistance can run with gameplay bindings but no menu worker or renderer.
    pub(super) fn input_with_menu(&mut self, input: MenuInput, menu_enabled: bool) -> bool {
        let MenuInput {
            available,
            gameplay,
            bindings_blocked,
            safety_jump,
            fighter_kind: kind,
            buttons,
            physical,
            layout,
            base,
            mash_default,
            grab_default,
            tech_default,
            damage_defaults,
            training,
        } = input;
        let profiles = PROFILES.get();
        let live_profile = kind.and_then(|k| profiles?.profile(k));
        let fighter_present = live_profile.is_some();
        let browsing = !fighter_present && !gameplay && menu_enabled && available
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
                .or(Some(kirby_assist_core::fighters::fighter_kinds::KIRBY))
        };
        let profile = live_profile.or_else(|| profiles?.profile(kind?));
        let gameplay = gameplay && fighter_present;
        let available = available && profile.is_some() && (menu_enabled || gameplay);

        let (Some(kind), Some(profile)) = (kind, profile.filter(|_| available)) else {
            #[cfg(not(test))]
            menu::clear_battle_hud();
            self.invalidate();
            self.observe_passthrough(physical, layout);
            self.consumed = 0;
            self.builtin_consumed = 0;
            self.native_buttons = buttons;
            return false;
        };
        if self.kind != Some(kind) {
            self.switch_fighter(kind);
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = self.selections.entry(kind) {
            let Some(selection) = new_selection_from_library(profile, kind, &base, grab_default, tech_default, super::SEQUENCES.get())
            else {
                self.scope = false;
                self.consumed = 0;
                self.builtin_consumed = 0;
                self.native_buttons = buttons;
                self.ledge_held = false;
                return false;
            };
            entry.insert(selection);
        }
        self.poll_save_result();
        self.scope = gameplay;
        let selection = self.selections.get_mut(&kind).unwrap();
        selection.appearance = self.appearance;
        if selection.appearance_status != self.appearance_status {
            selection.appearance_status.clone_from(&self.appearance_status);
        }
        selection.set_fighter_browser(browsing, if browsing { fighter_roster() } else { &[] });
        selection.y_fighter_kind = kind;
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
        let damage_before = selection.damage_sticks();
        selection.tuning_values[kirby_assist_core::fighters::fighter_tuning::AUTO_DI_DEFAULT] =
            f32::from(damage_defaults[0]);
        selection.tuning_values[kirby_assist_core::fighters::fighter_tuning::AUTO_SDI_DEFAULT] =
            f32::from(damage_defaults[1]);
        if selection.damage_sticks() != damage_before {
            bump_content(selection);
        }
        // Apply after new-profile/reset_inputs, which deliberately disarms L.
        if let Some((buttons, layout)) = self.passthrough_buttons.take() {
            selection.observe_physical_passthrough(buttons, layout);
        }
        if self.resume_saved_state && gameplay {
            selection.resume_training_ledge_hold();
            self.resume_saved_state = false;
        }
        let options = &profile.menu_options;
        let route = MenuInput {
            bindings_blocked: bindings_blocked || !gameplay,
            safety_jump: safety_jump && gameplay,
            training: training && gameplay,
            ..input
        };
        self.consumed = if menu_enabled {
            route_input(selection, options, route)
        } else {
            self.open_requested = false;
            bindings_only(selection, options, route)
        };
        if menu_enabled {
            update_appearance(selection, &mut self.appearance, &mut self.appearance_status);
        }
        #[cfg(not(test))]
        if menu_enabled && fighter_present {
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
        self.rules.refresh(kind, selection, options);
        apply_mash_toggle(&mut self.auto_mash, mash_default, selection);
        let deleted = gameplay && !bindings_blocked && std::mem::take(&mut self.recipe_deleted);
        let changed = selection.cancel_pending || deleted;
        if !gameplay && !bindings_blocked {
            selection.end_playback(None);
            selection.cancel_actions();
        }
        self.ledge_held = gameplay
            && (selection.preview_slot.is_some() || selection.ledge_held(buttons));
        self.resolved.refresh(selection, profile, base);
        if menu_enabled {
            persistence::request_saves(selection, kind, options, available, &mut self.pending_batch);
        }

        #[cfg(not(test))]
        if menu_enabled && self.view_revision != Some(selection.revision)
            && menu::publish(profile, selection, self.auto_mash.unwrap_or(mash_default))
        {
            self.view_revision = Some(selection.revision);
        }
        changed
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
            if let Some(s) = self.selections.get_mut(&previous) {
                s.reset_inputs();
                s.menu_hidden = true;
                if s.clipboard.is_some() {
                    self.clipboard = s.clipboard.take();
                    self.clipboard_fighter = s.clipboard_fighter.take();
                }
            }
        }
        // Retain only unfinished work or the recipient of an outstanding save.
        let pending = save::busy() || save::has_result();
        self.selections.retain(|id, s| *id == kind || s.has_edits() || pending);
        self.kind = Some(kind);
        self.rules.clear();
        self.resolved = ResolvedSettings::default();
        self.view_revision = None;
        if let Some(selection) = self.selections.get_mut(&kind) {
            selection.reset_inputs();
        }
    }
    /// Manual walking only reads movement fields. Fighter profiles change
    /// identity and grab data, so startup movement is safe during a switch.
    pub fn walk_settings<'a>(&'a self, kind: Option<i32>, startup: &'a AssistSettings) -> &'a AssistSettings {
        if self.scope && self.kind == kind {
            self.resolved.settings.as_ref().unwrap_or(startup)
        } else {
            startup
        }
    }

    /// Returns scoped resolved settings when available, otherwise applies startup settings.
    pub fn settings(&self, kind: Option<i32>, startup: &AssistSettings) -> AssistSettings {
        if self.scope && self.kind == kind {
            if let Some(resolved) = self.resolved.settings.as_ref() {
                return AssistSettings {
                    enabled: self.sequence_enabled(startup.enabled),
                    ..*resolved
                };
            }
            let base = super::settings_for_fighter(kind, *startup);
            return AssistSettings {
                enabled: self.sequence_enabled(base.enabled),
                ..base
            };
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
/// Creates a menu selection initialized from saved recipes and tuning.
fn new_selection_from_library(
    profile: &FighterProfile,
    kind: i32,
    base: &AssistSettings,
    grab_default: bool,
    tech_default: bool,
    saved: Option<&std::sync::Mutex<kirby_assist_core::sequence_config::SequenceLibrary>>,
) -> Option<MenuSelection> {
    let mut s = MenuSelection::new(&profile.menu_options);

    if let Some(saved) = saved {
        let library = match saved.try_lock() {
            Ok(library) => library,
            Err(std::sync::TryLockError::Poisoned(error)) => error.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        };
        let catalog = library.for_fighter(kind);
        s.load_saved_recipes(&profile.menu_options, &catalog, kind);
        s.tuning = library.tuning.get(&kind).copied().unwrap_or_default();
    }
    s.saved_tuning = s.tuning;
    s.tuning_values =
        kirby_assist_core::fighters::fighter_tuning::Tuning::values(profile.apply(*base));
    s.tuning_values[kirby_assist_core::fighters::fighter_tuning::GRAB_DODGE_DEFAULT] =
        if grab_default { 1.0 } else { 0.0 };
    s.grab_dodge = s.tuning.grab_dodge_default(grab_default);
    s.out_of_shield = s.tuning.oos_default();
    #[cfg(not(test))]
    {
        s.reflect_unavailable = !crate::game_reader::PROJECTILE_CAPABILITIES_AVAILABLE;
    }
    s.auto_reflect =
        s.tuning.0[kirby_assist_core::fighters::fighter_tuning::REFLECT_DEFAULT] == Some(1.);
    s.auto_tech = tech_default;
    Some(s)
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
