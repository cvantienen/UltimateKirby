//! Cached per-fighter menu selections and settings. No playback, target
//! acquisition, or combo reads; resolve response metadata only on edits.
//! Technical: Manages cached per-fighter menu state, edit handling, and publication
//! of the selected runtime settings.
//! Plain English: This module keeps the in-game settings menu and current choices
//! up to date.
use super::PROFILES;
use kirby_assist_core::fighters::fighter_profiles::presets::MenuPresets;
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfile;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::settings_menu::MenuSelection;
use std::collections::BTreeMap;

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
pub(super) fn recover_saved_file() -> Result<(), String> {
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
        *sample = Some(SceneSample { seen: std::time::Instant::now(), ready, training });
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
    save::reap_retired_libraries();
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
        drop(save::poll());
        if cleanup {
            CLEANUP_PENDING.store(false, Ordering::Release);
        }
    }
}

/// Settings last resolved for the active fighter. They are rebuilt only when
/// the choices, recipe revision or preview slot that produced them change.
#[derive(Default)]
struct ResolvedSettings {
    /// Last settings value materialized from menu choices.
    settings: Option<AssistSettings>,
    /// Choice array used to produce `settings`.
    choices: Option<[usize; PresetSlot::COUNT]>,
    /// Recipe revision used to produce `settings`.
    recipe_revision: Option<u64>,
    /// Active preview slot used to produce `settings`.
    preview: Option<PresetSlot>,
}
impl ResolvedSettings {
    /// Checks all cache-key components against the current selection.
    fn is_current(&self, selection: &MenuSelection) -> bool {
        self.choices == Some(selection.choices)
            && self.recipe_revision == Some(selection.recipe_revision)
            && self.preview == selection.preview_slot
    }
    /// Recomputes effective settings only when the selection cache key changes.
    fn refresh(
        &mut self,
        selection: &MenuSelection,
        profile: &FighterProfile,
        base: AssistSettings,
    ) {
        if self.is_current(selection) {
            return;
        }
        self.settings = Some(selection.settings(&profile.menu_options, profile.apply(base)));
        self.choices = Some(selection.choices);
        self.recipe_revision = Some(selection.recipe_revision);
        self.preview = selection.preview_slot;
    }
}

/// Automatic reaction rules resolved for one fighter's recipe revision.
#[derive(Default)]
struct RuleCache {
    /// Fighter kind and recipe revision used for the cached rule set.
    stamp: Option<(i32, u64)>,
    /// Owned resolved rules for the current cache stamp.
    rules: Option<Box<kirby_assist_core::policies::reaction_rules::Resolved>>,
}
impl RuleCache {
    /// Returns rules only when both fighter and revision match the cache stamp.
    fn get(
        &self,
        kind: i32,
        revision: u64,
    ) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
        (self.stamp == Some((kind, revision))).then_some(())?;
        self.rules.as_deref()
    }
    /// Drops the cache and stamp together.
    fn clear(&mut self) {
        *self = Self::default();
    }
    /// Resolves reaction recipes on cache misses and applies enabled controls.
    fn refresh(&mut self, kind: i32, selection: &mut MenuSelection, options: &MenuPresets) {
        if self.stamp != Some((kind, selection.recipe_revision)) {
            self.stamp = Some((kind, selection.recipe_revision));
            let resolved = if selection.has_reactions {
                selection.resolve_reactions(options)
            } else {
                Ok(Default::default())
            };
            self.rules = match resolved {
                Ok(r) if r.len > 0 => Some(Box::new(r)),
                Ok(_) => None,
                Err(e) => {
                    selection.save_status = Some(e);
                    bump_revision(selection);
                    None
                }
            };
        }
        if let Some(rules) = self.rules.as_mut() {
            rules.set_enabled_controls(selection.reaction_enabled_controls());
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
/// Clears an active preview and advances the revision when one existed.
fn end_preview(selection: &mut MenuSelection) {
    if selection.preview_slot.take().is_some() {
        bump_revision(selection);
    }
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
    /// Presentation pages never suspend the active fighter's saved assist configuration.
    fn live(&self) -> Option<&MenuSelection> {
        self.scoped()
    }
    /// Native fighter changes can precede the next mapper/menu poll. Never
    /// expose a previous fighter's automatic rules or ranges in that gap.
    pub fn for_fighter(&self, kind: i32) -> Option<&Self> {
        (self.kind == Some(kind)).then_some(self)
    }

    /// Finds a cached display label for a saved menu choice.

    /// Returns the active preview slot from the current selection.
    pub fn preview_slot(&self) -> Option<PresetSlot> {
        self.current().and_then(|s| s.preview_slot)
    }
    /// Polls the save worker and reconciles a completed result.
    pub(super) fn poll_save_result(&mut self) -> bool {
        save::poll().is_some_and(|result| self.apply_save_result(result, PROFILES.get()))
    }
    /// Reconcile a finished save with the selection that requested it. Returns
    /// true when a delete changed the active fighter's saved-file list.
    fn apply_save_result(
        &mut self,
        result: save::ResultMessage,
        profiles: Option<&FighterProfiles>,
    ) -> bool {
        let result_kind = result.kind;
        let Some(saved) = self.selections.get_mut(&result_kind) else {
            return false;
        };
        if let Some(tuning) = result.tuning {
            if result.success {
                saved.saved_tuning = tuning;
            }
            saved.save_status = Some(if result.success && saved.tuning != tuning {
                "Saved earlier fighter settings; newer edits are unsaved".into()
            } else {
                result.message
            });
            bump_content(saved);
            return false;
        }
        let profile = profiles.and_then(|p| p.profile(result_kind));
        // A completed save can arrive after a new match/profile reload.
        // Numeric draft indices are not identities: never mutate a new
        // template or different recipe that now occupies the old index.
        let same_recipe = profile
            .and_then(|p| saved.choice(&p.menu_options, result.slot, result.index))
            .is_some_and(|c| result.choice.as_deref() == Some(c.id));
        if result.success && !same_recipe {
            saved.save_status = Some(result.message);
            bump_content(saved);
            return false;
        }
        let file_list_changed = result.success && result.deleted && Some(result_kind) == self.kind;
        if result.success && result.deleted {
            saved.cancel_actions();
        }
        let snapshot = result
            .snapshot
            .as_ref()
            .map(|(sequence, name)| (*sequence, name.as_deref()));
        let snapshot_matches = match snapshot {
            None => saved.recipe_revision == result.revision,
            Some((sequence, name)) => profile.is_some_and(|profile| {
                saved.saved_recipe_matches(
                    &profile.menu_options,
                    result.slot,
                    result.index,
                    sequence,
                    name,
                )
            }),
        };
        if result.success && !result.deleted && snapshot_matches {
            saved.mark_recipe_saved(result.slot, result.index);
        }
        if let Some(profile) = profile.filter(|_| result.success) {
            saved.complete_saved_snapshot(
                &profile.menu_options,
                result.slot,
                result.index,
                result.deleted,
                snapshot.map(|(sequence, _)| sequence),
                snapshot.and_then(|(_, name)| name),
            );
            if saved.lightweight {
                saved.release_training_tools(&profile.menu_options);
            }
            if self.kind == Some(result_kind) {
                self.resolved.recipe_revision = None;
                self.rules.stamp = None;
                self.view_revision = None;
            }
        }
        let current = saved.row.slot() == Some(result.slot)
            && saved.choices[result.slot as usize] == result.index;
        saved.save_status = Some(if !current {
            format!("{:?}: {}", result.slot, result.message)
        } else if !snapshot_matches
            && (result.message.starts_with("Saved") || result.message.starts_with("Already saved"))
        {
            "Saved earlier snapshot; newer edits are unsaved".into()
        } else {
            result.message
        });
        bump_content(saved);
        file_list_changed
    }
    /// Combines the base enablement with current ledge/sequence holds.
    pub fn sequence_enabled(&self, base: bool) -> bool {
        base || self.ledge_held || self.scoped().is_some_and(|s| s.sequence_enabled(false))
    }
    /// Queries whether the scoped selection reserves automatic modes.
    pub fn reserves_automatic_modes(&self) -> bool {
        self.scoped().is_some_and(|s| s.reserves_automatic_modes())
    }
    /// Ends the current selection's preview and updates its revision.
    pub fn finish_preview(&mut self) {
        if let Some(selection) = self.current_mut() {
            end_preview(selection);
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
    pub fn auto_shield_active(&self, ledge_active: bool, ledge_shield: bool) -> bool {
        self.scoped().is_some_and(|m| m.auto_shield_active(ledge_active, ledge_shield))
    }
    pub fn defensive_owner(&self) -> Option<kirby_assist_core::shared::controller::action_owner::Owner> {
        self.scoped().and_then(MenuSelection::defensive_owner)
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
    /// Returns effective idle-crouch and tilt-turn modes for the current fighter.
    pub fn posture_modes(&self) -> (bool, bool) {
        let Some((kind, s)) = self.kind.zip(self.scoped()) else {
            return (false, false);
        };
        (
            kind == kirby_assist_core::fighters::fighter_kinds::KIRBY && s.idle_crouch,
            s.tilt_turn && s.tuning.tilt_turn(kind).any(),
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
        let selection = self.for_fighter(kind)?.live()?;
        if !selection.auto_reflect {
            return None;
        }
        kirby_assist_core::fighters::game_and_watch::Config::for_fighter(kind, selection.tuning)
    }
    /// Builds an enabled counter from this fighter's saved settings.
    pub fn counter_config(&self, kind: i32) -> Option<kirby_assist_core::fighters::auto_counter::Config> {
        let selection = self.for_fighter(kind)?.live()?;
        if !selection.counter_held() {
            return None;
        }
        kirby_assist_core::fighters::auto_counter::Config::for_fighter(kind, selection.tuning)
    }
    /// Returns configured dodge lookahead or the core default.
    pub fn dodge_lookahead(&self) -> f32 {
        self.current()
            .map_or(kirby_assist_core::policies::spot_dodge::LOOKAHEAD, |s| {
                s.tuning.dodge_lookahead()
            })
    }
    /// Returns resolved rules only when they contain enabled menu controls.
    pub fn rule_config(&self) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
        self.current_rules().filter(|r| {
            r.has_simple_events()
                && r.enabled_controls & kirby_assist_core::policies::reaction_rules::Control::Menu.bit() != 0
        })
    }
    /// Selects cached rules matching the current scoped recipe revision.
    fn current_rules(&self) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
        let revision = self.scoped()?.recipe_revision;
        self.rules.get(self.kind?, revision)
    }
    /// Grab avoidance owns its follow-up toggle independently of Auto react.
    /// Only its own event recipe may punish a confirmed grab dodge.
    pub fn grab_dodge_sequence(&self) -> Option<&kirby_assist_core::sequence_config::Sequence> {
        if !self.live()?.grab_dodge {
            return None;
        }
        self.current_rules()?
            .automatic_sequence(kirby_assist_core::policies::reaction_rules::AutomaticEvent::GrabDodged)
    }
    /// All Auto react recipes share a revision cache, independent of the
    /// individual mode switches that continue to control their admission.
    /// Builds the automatic-action view over the cached resolved recipes.
    pub fn automatic_sequences(&self) -> kirby_assist_core::policies::out_of_shield::AutomaticConfig<'_> {
        let rules = self.current_rules();
        kirby_assist_core::policies::out_of_shield::AutomaticConfig {
            shield_grab: rules.and_then(|r| {
                r.automatic_sequence(kirby_assist_core::policies::reaction_rules::AutomaticEvent::ShieldGrab)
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
    pub fn automatic_rules(&self) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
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
        self.ledge_held = false;
        self.scope = false;
        if let Some(selection) = self.current_mut() {
            end_preview(selection);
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
            if selection.unified {
                selection.begin_match();
                continue;
            }
            let visible = !selection.menu_hidden;
            if visible {
                selection.reset_inputs();
                selection.show_quick();
            } else {
                selection.begin_match();
            }
        }
        self.view_revision = None;
    }
    /// Ends match scope and conditionally releases retained session data.
    pub fn end_match(&mut self) {
        self.display_battle(false);
        self.resume_saved_state = false;
        self.open_requested = false;
        self.invalidate();
        self.consumed = 0;
        if let Some(selection) = self.current_mut() {
            selection.reset_inputs();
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
        if !input.available || self.kind.is_none() {
            self.consumed = 0;
            self.builtin_consumed = 0;
            self.native_buttons = input.buttons;
            self.scope = false;
            self.ledge_held = false;
            return 0;
        }
        let kind = self.kind.unwrap();
        let Some(profile) = PROFILES.get().and_then(|profiles| profiles.profile(kind)) else {
            self.consumed = 0;
            self.builtin_consumed = 0;
            self.native_buttons = input.buttons;
            self.scope = false;
            self.ledge_held = false;
            return 0;
        };
        let Some(selection) = self.selections.get_mut(&kind) else {
            self.consumed = 0;
            self.builtin_consumed = 0;
            self.native_buttons = input.buttons;
            self.scope = false;
            self.ledge_held = false;
            return 0;
        };
        let previous_revision = selection.revision;
        selection.appearance = self.appearance;
        selection.appearance_status = self.appearance_status.clone();
        self.scope = false;
        self.consumed = route_input(
            selection,
            &profile.menu_options,
            RouteInput {
                bindings_blocked: true,
                safety_jump: false,
                buttons: input.buttons,
                physical: input.physical,
                layout: input.layout,
                training: input.training,
            },
        );
        update_appearance(selection, &mut self.appearance, &mut self.appearance_status);
        if selection.revision != previous_revision {
            self.view_revision = None;
        }
        self.builtin_consumed = selection.builtin_consumed;
        self.native_buttons = input.buttons;
        self.ledge_held = false;
        self.rules.clear();
        self.resolved = ResolvedSettings::default();
        #[cfg(not(test))]
        {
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
        let fighter_present = kind.and_then(|k| PROFILES.get()?.profile(k)).is_some();
        let kind = if fighter_present {
            kind
        } else {
            self.kind
                .or_else(|| self.selections.keys().next().copied())
                .or(Some(kirby_assist_core::fighters::fighter_kinds::KIRBY))
        };
        let profile = kind.and_then(|kind| PROFILES.get()?.profile(kind));
        let available = available && profile.is_some();
        let gameplay = gameplay && fighter_present;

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
            self.switch_fighter(kind, training);
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = self.selections.entry(kind) {
            let Some(selection) = new_selection(profile, kind, &base, grab_default, tech_default) else {
                self.scope = false;
                self.consumed = 0;
                self.builtin_consumed = 0;
                self.native_buttons = buttons;
                self.ledge_held = false;
                return false;
            };
            entry.insert(selection);
        }
        let file_list_changed = self.poll_save_result();
        self.scope = gameplay;
        let selection = self.selections.get_mut(&kind).unwrap();
        selection.appearance = self.appearance;
        selection.appearance_status = self.appearance_status.clone();
        if selection.browsing_without_fighter != !fighter_present {
            selection.browsing_without_fighter = !fighter_present;
            bump_content(selection);
        }
        selection.y_fighter_kind = kind;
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
        self.consumed = route_input(
            selection,
            options,
            RouteInput {
                bindings_blocked: bindings_blocked || !gameplay,
                safety_jump: safety_jump && gameplay,
                buttons,
                physical,
                layout,
                training,
            },
        );
        update_appearance(selection, &mut self.appearance, &mut self.appearance_status);
        #[cfg(not(test))]
        if gameplay {
            menu::publish_battle_hud(selection);
        } else {
            menu::clear_battle_hud();
        }
        self.native_buttons = selection.native_buttons(buttons);
        self.builtin_consumed = selection.builtin_consumed;
        self.rules.refresh(kind, selection, options);
        if self.open_requested {
            self.open_requested = false;
            selection.show_quick();
        }
        let auto_mash = self.auto_mash.get_or_insert(mash_default);
        if selection.toggle_mash {
            *auto_mash = !*auto_mash;
            self.view_revision = None;
        }
        let changed = selection.cancel_pending || file_list_changed;
        if !gameplay && !bindings_blocked {
            selection.preview_slot = None;
            selection.cancel_actions();
        }
        self.ledge_held = gameplay
            && (selection.preview_slot.is_some()
                || selection.ledge_held(buttons)
                || selection.autopilot_held(buttons));
        self.resolved.refresh(selection, profile, base);
        request_saves(selection, kind, options, available && training);

        #[cfg(not(test))]
        if self.view_revision != Some(selection.revision)
            && menu::publish(profile, selection, *auto_mash)
        {
            self.view_revision = Some(selection.revision);
        }
        changed
    }
    /// A different native fighter replaces every cached per-fighter view.
    /// Invalidates cross-fighter state and retains only the newly active fighter entry.
    fn switch_fighter(&mut self, kind: i32, _training: bool) {
        #[cfg(not(test))]
        menu::clear_battle_hud();
        self.invalidate();
        // Only the current fighter retains unsaved menu state between matches.
        self.selections.retain(|saved_kind, _| *saved_kind == kind);
        self.kind = Some(kind);
        self.rules.clear();
        self.resolved = ResolvedSettings::default();
        self.view_revision = None;
        if let Some(selection) = self.selections.get_mut(&kind) {
            selection.reset_inputs();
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
/// Creates a menu selection initialized from saved recipes and tuning.
fn new_selection(
    profile: &FighterProfile,
    kind: i32,
    base: &AssistSettings,
    grab_default: bool,
    tech_default: bool,
) -> Option<MenuSelection> {
    new_selection_from_library(profile, kind, base, grab_default, tech_default, super::SEQUENCES.get())
}

fn new_selection_from_library(
    profile: &FighterProfile,
    kind: i32,
    base: &AssistSettings,
    grab_default: bool,
    tech_default: bool,
    saved: Option<&std::sync::Mutex<kirby_assist_core::sequence_config::SequenceLibrary>>,
) -> Option<MenuSelection> {
    let mut s = MenuSelection::new(&profile.menu_options);
    s.unified = true;

    s.simplified_reactions = true;
    if let Some(saved) = saved {
        let library = match saved.try_lock() {
            Ok(library) => library,
            Err(std::sync::TryLockError::Poisoned(error)) => error.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        };
        let catalog = library.for_fighter(kind);
        s.load_saved_recipes(&profile.menu_options, &catalog, kind);
        s.tuning = library.tuning.get(&kind).copied().unwrap_or_default();
    } else if kirby_assist_core::fighters::auto_counter::supports(kind) {
        let slot = kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot::Y;
        s.choices[slot as usize] = profile.menu_options.list(slot).options.len()
            + kirby_assist_core::config::button_bindings::Builtin::Counter
                .visible_template_offset()
                .unwrap();
    }
    s.saved_tuning = s.tuning;
    s.tuning_values = kirby_assist_core::fighters::fighter_tuning::Tuning::values(profile.apply(*base));
    s.tuning_values[11] = if grab_default { 1.0 } else { 0.0 };
    s.grab_dodge = s.tuning.grab_dodge_default(grab_default);
    s.out_of_shield = s.tuning.oos_default();
    s.auto_reflect = s.tuning.0[kirby_assist_core::fighters::fighter_tuning::REFLECT_DEFAULT] == Some(1.);
    s.auto_counter = s.tuning.0[kirby_assist_core::fighters::fighter_tuning::COUNTER_DEFAULT] == Some(1.);
    s.auto_tech = tech_default;
    Some(s)
}

#[derive(Clone, Copy)]
struct RouteInput {
    bindings_blocked: bool,
    safety_jump: bool,
    buttons: u32,
    physical: u32,
    layout: kirby_assist_core::shared::native_input::ControlLayout,
    training: bool,
}

/// Applies menu input while respecting training-save and binding gates.
fn route_input(selection: &mut MenuSelection, options: &MenuPresets, input: RouteInput) -> u32 {
    let RouteInput {
        bindings_blocked,
        safety_jump,
        buttons,
        physical,
        layout,
        training,
    } = input;
    // Scene permission was copied before the caller acquired STATE. Do
    // not call native game functions from this locked menu adapter.
    selection.block_binding_starts(bindings_blocked);
    selection.preserve_safety_jump(safety_jump);
    selection.set_binding_input(physical, layout);
    let choices_before = (selection.choices, selection.recipe_revision);
    let consumed = if selection.waits_for_training_save(training, save::busy()) {
        selection.wait_for_save(buttons)
    } else {
        selection.input_with_editing(buttons, options, training)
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

fn update_appearance(
    selection: &mut MenuSelection,
    appearance: &mut kirby_assist_core::settings_menu::Appearance,
    status: &mut Option<String>,
) {
    *appearance = selection.appearance;
    *status = selection.appearance_status.clone();
    if let Some(message) = preferences::poll(*appearance) {
        *status = Some(message.clone());
        selection.appearance_status = Some(message);
        bump_content(selection);
    }
    if std::mem::take(&mut selection.appearance_save_requested) {
        let message = preferences::request(*appearance);
        *status = Some(message.clone());
        selection.appearance_status = Some(message);
        bump_content(selection);
    }
}

// Local editing requires a connected menu controller, not permission to inject
// gameplay inputs. Training/playback and remote-edit gates remain independent.
/// Converts pending tuning or recipe edits into explicit save-worker requests.
fn request_saves(selection: &mut MenuSelection, kind: i32, options: &MenuPresets, training: bool) {
    let tuning_save = std::mem::take(&mut selection.tuning_save_requested);
    let recipe_save = selection.save_requested || selection.delete_requested;
    if !training && (tuning_save || recipe_save) {
        selection.save_requested = false;
        selection.delete_requested = false;
        selection.default_requested = false;
        selection.save_status = Some("Saving is available only in Training Mode".into());
        bump_content(selection);
        return;
    }
    if tuning_save {
        let job = save::Job {
            kind,
            slot: PresetSlot::Neutral,
            index: 0,
            revision: selection.recipe_revision,
            choice: String::new(),
            name: None,
            delete: false,
            make_default: false,
            allow_new: false,
            sequence: kirby_assist_core::sequence_config::Sequence::default(),
            tuning: Some(selection.tuning),
        };
        selection.save_status = Some(save::request(job, training));
        bump_revision(selection);
    }
    if !(selection.save_requested || selection.delete_requested) {
        return;
    }
    if let Some(slot) = selection.row.slot() {
        let message = match recipe_job(selection, kind, slot, options) {
            Ok(job) => save::request(job, training),
            Err(message) => message.into(),
        };
        selection.save_status = Some(message);
        bump_revision(selection);
    }
    selection.save_requested = false;
    selection.delete_requested = false;
    selection.default_requested = false;
}
/// Captures the selected recipe or delete operation as an immutable save job.
fn recipe_job(
    selection: &MenuSelection,
    kind: i32,
    slot: PresetSlot,
    options: &MenuPresets,
) -> Result<save::Job, &'static str> {
    let index = selection.choices[slot as usize];
    let choice = selection
        .choice(options, slot, index)
        .ok_or("Save failed: no configured recipe")?;
    let snapshot = if selection.delete_requested {
        Some(choice.sequence)
    } else {
        selection.recipe_snapshot(options, slot, index)
    };
    let sequence =
        snapshot.ok_or("Save failed: draft exceeds the action limit; remove an action or delay")?;
    Ok(save::Job {
        kind,
        slot,
        index,
        revision: selection.recipe_revision,
        choice: choice.id.to_owned(),
        allow_new: choice.allow_new,
        name: selection
            .name_override(slot, index)
            .map(str::to_owned)
            .or_else(|| choice.sequence.mode.map(|m| m.label().to_owned()))
            .or_else(|| choice.sequence.builtin.map(|b| b.label().to_owned())),
        delete: selection.delete_requested,
        make_default: selection.default_requested,
        sequence,
        tuning: None,
    })
}

/// removed slot kept only so later rows stay aligned.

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
