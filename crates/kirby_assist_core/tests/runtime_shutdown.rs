//! Execute the production teardown and route validator with local native stubs.
//! No Switch calls, hooks, SD/network access or synthetic controller injection.
#![allow(dead_code, unexpected_cfgs)]
use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Owner};
use kirby_assist_core::assistance::survival::combat_assist::{SdiContext, SdiState};
use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
use kirby_assist_core::assistance::ledge_trap::LedgeTrap;
use kirby_assist_core::assistance::ledge_trump::LedgeTrump;
use kirby_assist_core::live_input::RawAutoControls;
use kirby_assist_core::manual_controls::{DashPivotAssist, ManualContext, ManualOverlay, TurboState};
use kirby_assist_core::runtime::session::{MatchSession, SessionTicket};
use kirby_assist_core::assistance::survival::tech_input::{TechInput, TechOutput};
use kirby_assist_core::shared::timing::AnimationClock;
use kirby_assist_core::fighters::kirby as kirby_followups;
#[path = "../../kirby_assist/src/live/state.rs"]
mod callback_state;
use std::time::{Duration, Instant};
use kirby_assist_core::runtime::session::SESSION_OBSERVATION_GAP;
use std::sync::{
    atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering},
    Mutex,
};

#[path = "../../kirby_assist/src/live/controller.rs"]
mod controller;
static MAPPING_CALLBACK: AtomicBool = AtomicBool::new(false);
static COMMAND_CALLBACK: AtomicBool = AtomicBool::new(false);
static RUNTIME_ENABLED: AtomicBool = AtomicBool::new(true);
static LOCAL_PARTICIPANT: AtomicBool = AtomicBool::new(false);
static MASTER_IN_MATCH: AtomicBool = AtomicBool::new(false);
static TRAINING_PASSTHROUGH: AtomicBool = AtomicBool::new(false);
static TRAINING_MODAL_HANDOFF: AtomicBool = AtomicBool::new(false);
static SERIAL: Mutex<()> = Mutex::new(());
static CLEANUPS: AtomicUsize = AtomicUsize::new(0);
static MENU_ENDS: AtomicUsize = AtomicUsize::new(0);
static MENU_PRESENTATIONS: AtomicUsize = AtomicUsize::new(0);
static TOAST: AtomicBool = AtomicBool::new(false);
struct Menu {
    selection_state: usize,
    ledge_held: bool,
}
impl Menu {
    fn auto_mash(&self, startup_default: bool) -> bool { startup_default }
    fn reserves_automatic_modes(&self) -> bool { false }
    fn counter_held(&self) -> bool { false }
    fn auto_spacing_held(&self) -> bool {
        self.selection_state == usize::MAX
    }
    fn grab_dodge_enabled(&self) -> bool {
        false
    }
    fn preview_slot(&self) -> Option<kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot> {
        None
    }
    fn finish_preview(&mut self) {}
    fn invalidate(&mut self) {}
    fn display_battle(&self, active: bool) {
        assert!(!active);
        MENU_PRESENTATIONS.fetch_add(1, Ordering::Relaxed);
    }
    fn end_match(&mut self) {
        MENU_ENDS.fetch_add(1, Ordering::Relaxed);
        self.display_battle(false);
        self.selection_state = 0;
    }
}
use callback_state::{MapperPublication, State};

const PUBLICATION: MapperPublication = MapperPublication { observation_sequence: 90, raw_tick: 12, object_id: 7 };
static STATE: Mutex<State> = Mutex::new(State::new());
mod attack_sources {
    pub fn clear() {
        super::CLEANUPS.fetch_add(1, super::Ordering::Relaxed);
    }
}
mod settings_menu {
    pub type SettingsMenu = super::Menu;
    pub fn clear_master_presentation() {
        super::TOAST.store(false, super::Ordering::Relaxed);
    }
    pub fn show_master_status(on: bool) {
        super::TOAST.store(on, super::Ordering::Relaxed);
    }
}
#[path = "../../kirby_assist/src/live/runtime.rs"]
mod runtime;

fn seed() -> kirby_assist_core::runtime::session::SessionTicket {
    RUNTIME_ENABLED.store(true, Ordering::Release);
    LOCAL_PARTICIPANT.store(true, Ordering::Release);
    MASTER_IN_MATCH.store(false, Ordering::Release);
    TRAINING_PASSTHROUGH.store(true, Ordering::Relaxed);
    TRAINING_MODAL_HANDOFF.store(true, Ordering::Relaxed);
    CLEANUPS.store(0, Ordering::Relaxed);
    MENU_ENDS.store(0, Ordering::Relaxed);
    let mut state = STATE.lock().unwrap();
    *state = State::new();
    state.session_route.session.update(true);
    state.session_route.observation_sequence = 90;
    state.presentation.settings_menu = Some(Menu {
        selection_state: 42,
        ledge_held: false,
    });
    state.presentation.menu_fighter_kind = Some(15);
    state.session_route.fighter_kind = Some(15);
    state.session_route.associated_object = Some(7);
    state.presentation.menu_battle_active = true;
    state.session_route.mapping_index = Some(0);
    state.session_route.human_routes[0] = Some((7, Instant::now()));
    state.survival.guard.evaluate(|_| ControllerOutput {
        requested: u32::MAX, owned: u32::MAX, ..ControllerOutput::NONE
    });
    state.session_route.observed_object = Some(7);
    state.session_route.session.ticket().unwrap()
}

fn assert_clean(old: kirby_assist_core::runtime::session::SessionTicket) {
    let mut state = STATE.lock().unwrap();
    assert!(!state.session_route.session.accepts(old));
    state.session_route.session.update(true);
    assert!(
        !state.session_route.session.accepts(old),
        "old observations cannot rejoin a fresh session"
    );
    assert!(state.session_route.observation_sequence > 90);
    assert!(state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.selection_state == 0));
    assert!(
        state.presentation.menu_fighter_kind.is_none()
            && state.session_route.fighter_kind.is_none()
    );
    assert!(state.session_route.associated_object.is_none());
    assert!(!state.presentation.menu_battle_active && state.session_route.mapping_index.is_none());
    assert_eq!(state.session_route.human_routes, [None; 8]);
    assert_eq!(state.survival.guard.output(), ControllerOutput::NONE);
    assert!(state.session_route.observed_object.is_none());
}

#[test]
fn prepared_reactions_survive_match_and_full_resets_in_place() {
    let mut state = State::new();
    state.combat.reactions.prepare();
    let engine = state.combat.reactions.policy().unwrap() as *const _;
    for ready in [true, false, false, true] {
        state.combat.reactions.evaluate(|_| ControllerOutput {
            owned: 1, ..ControllerOutput::NONE
        });
        state.update_match(ready);
        assert_eq!(state.combat.reactions.policy().unwrap() as *const _, engine);
        assert_eq!(state.combat.reactions.output(), ControllerOutput::NONE);
    }
    let mut state = State::new();
    state.combat.reactions.prepare();
    let engine = state.combat.reactions.policy().unwrap() as *const _;
    for retain in [true, false, true] {
        state.combat.reactions.evaluate(|_| ControllerOutput {
            owned: 1, ..ControllerOutput::NONE
        });
        runtime::reset_state(&mut state, retain);
        assert_eq!(state.combat.reactions.policy().unwrap() as *const _, engine);
        assert_eq!(state.combat.reactions.output(), ControllerOutput::NONE);
    }
}

#[test]
fn master_off_discards_routes_pending_inputs_tracking_and_old_observation_tickets() {
    let _guard = SERIAL.lock().unwrap();
    let old = seed();
    runtime::set_runtime_enabled(false);
    assert!(!RUNTIME_ENABLED.load(Ordering::Acquire));
    assert!(!runtime::feature_activity_allowed());
    assert!(!TOAST.load(Ordering::Relaxed));
    assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
    assert!(!TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
    assert_clean(old);
    runtime::set_runtime_enabled(true);
    assert!(RUNTIME_ENABLED.load(Ordering::Acquire));
    assert!(
        !runtime::feature_activity_allowed(),
        "ON still needs fresh local participation"
    );
    assert_eq!(MENU_ENDS.load(Ordering::Relaxed), 2);
}

#[test]
fn stale_route_retains_menu_identity_but_explicit_shutdown_clears_it() {
    let _guard = SERIAL.lock().unwrap();
    let _ = seed();
    runtime::suspend_selected_route(0);
    MENU_PRESENTATIONS.store(0, Ordering::Relaxed);
    {
        let state = STATE.lock().unwrap();
        assert!(state.presentation.menu_battle_active);
        assert_eq!(state.presentation.menu_fighter_kind, Some(15));
        assert!(state.session_route.fighter_kind.is_none());
        assert!(state.session_route.associated_object.is_none());
        assert!(state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|menu| menu.selection_state == 42));
        assert_eq!(MENU_ENDS.load(Ordering::Relaxed), 0);
    }
    runtime::set_runtime_enabled(false);
    let state = STATE.lock().unwrap();
    assert!(!state.presentation.menu_battle_active);
    assert!(state.presentation.menu_fighter_kind.is_none());
    assert!(state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.selection_state == 0));
    assert_eq!(MENU_ENDS.load(Ordering::Relaxed), 1);
    assert_eq!(MENU_PRESENTATIONS.load(Ordering::Relaxed), 1);
}

#[test]
fn lost_participation_suspends_everything_once_without_changing_the_master_preference() {
    let _guard = SERIAL.lock().unwrap();
    let old = seed();
    runtime::suspend_participation();
    assert!(RUNTIME_ENABLED.load(Ordering::Acquire));
    assert!(!runtime::feature_activity_allowed());
    assert_clean(old);
    for _ in 0..600 {
        runtime::suspend_participation();
    }
    assert_eq!(
        CLEANUPS.load(Ordering::Relaxed),
        1,
        "idle spectator polls do not repeat cleanup"
    );
    assert_eq!(MENU_ENDS.load(Ordering::Relaxed), 1);
}

#[test]
fn disconnect_and_master_off_clear_even_an_awaiting_discovery_selection() {
    let _guard = SERIAL.lock().unwrap();
    RUNTIME_ENABLED.store(true, Ordering::Release);
    LOCAL_PARTICIPANT.store(false, Ordering::Release);
    *STATE.lock().unwrap() = State::new();
    assert!(!unsafe { runtime::admit_selected_route(2) });
    assert_eq!(STATE.lock().unwrap().session_route.mapping_index, Some(2));
    // The disconnected-wrapper path calls the full suspension, not the
    // connected selected-route suspension used while waiting for callbacks.
    runtime::suspend_participation();
    assert!(STATE.lock().unwrap().session_route.mapping_index.is_none());
    assert!(!runtime::feature_activity_allowed());
    assert!(!unsafe { runtime::admit_selected_route(2) });
    runtime::set_runtime_enabled(false);
    assert!(STATE.lock().unwrap().session_route.mapping_index.is_none());
    assert!(!runtime::feature_activity_allowed());
}

#[test]
fn stale_established_route_retains_discovery_but_revokes_old_policy_and_session() {
    let _guard = SERIAL.lock().unwrap();
    let old = seed();
    STATE.lock().unwrap().session_route.human_routes[0] =
        Some((7, Instant::now() - Duration::from_secs(1)));
    assert!(!unsafe { runtime::admit_selected_route(0) });
    let state = STATE.lock().unwrap();
    assert_eq!(state.session_route.mapping_index, Some(0));
    assert!(!state.session_route.session.accepts(old));
    assert!(state.session_route.associated_object.is_none());
    assert_eq!(state.session_route.human_routes, [None; 8]);
    assert_eq!(state.survival.guard.output(), ControllerOutput::NONE);
    assert!(state.session_route.observed_object.is_none());
    assert!(state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.selection_state == 42));
    assert!(state.presentation.menu_battle_active);
    assert_eq!(state.presentation.menu_fighter_kind, Some(15));
    assert!(
        state.session_route.fighter_kind.is_none()
            && state.session_route.associated_object.is_none()
    );
    assert!(!runtime::feature_activity_allowed());
}

#[test]
fn post_map_fence_rejects_cancelled_replaced_or_newer_packets() {
    let _guard = SERIAL.lock().unwrap();
    let ticket = seed();
    let mut state = STATE.lock().unwrap();
    state.session_route.observed_object = Some(7);
    state.delivery.raw_tick = 12;
    let packet = Some(PUBLICATION);
    assert!(runtime::mapper_output_current(&state, 0, ticket, packet));
    assert!(!runtime::mapper_output_current(&state, 0, ticket, None));
    assert!(!runtime::mapper_output_current(&state, 1, ticket, packet));
    state.session_route.observation_sequence += 1;
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.session_route.observation_sequence = 90;
    state.delivery.raw_tick += 1;
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.delivery.raw_tick = 12;
    state.session_route.associated_object = Some(8);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.session_route.associated_object = Some(7);
    state.session_route.observed_object = Some(8);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.session_route.observed_object = Some(7);
    LOCAL_PARTICIPANT.store(false, Ordering::Release);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    LOCAL_PARTICIPANT.store(true, Ordering::Release);
    RUNTIME_ENABLED.store(false, Ordering::Release);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    RUNTIME_ENABLED.store(true, Ordering::Release);
    state.session_route.session.update(false);
    state.session_route.session.update(true);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
}

#[test]
fn native_route_admission_skips_busy_state_without_blocking_or_authorizing_work() {
    let _serial = SERIAL.lock().unwrap();
    let old = seed();
    let state = STATE.lock().unwrap();
    assert!(runtime::mapper_candidate(0).is_none());
    runtime::suspend_selected_route(0);
    assert!(!LOCAL_PARTICIPANT.load(Ordering::Acquire));
    drop(state);
    assert!(runtime::mapper_candidate(0).is_none());
    let state = STATE.lock().unwrap();
    assert!(!state.session_route.session.accepts(old));
    assert!(state.presentation.menu_battle_active);
    assert_eq!(state.survival.guard.output(), ControllerOutput::NONE);
}

#[test]
fn deferred_disconnect_wins_over_respawn_and_clears_training_handoff() {
    let _serial = SERIAL.lock().unwrap();
    let old = seed();
    let state = STATE.lock().unwrap();
    runtime::suspend_participation();
    runtime::suspend_selected_route(0);
    drop(state);
    assert!(!runtime::feature_activity_allowed());
    assert!(runtime::mapper_candidate(0).is_none());
    let state = STATE.lock().unwrap();
    assert!(!state.session_route.session.accepts(old));
    assert!(state.session_route.associated_object.is_none());
    assert!(!state.presentation.menu_battle_active);
    assert!(state.session_route.mapping_index.is_none(), "disconnect must discard mapper discovery too");
    assert!(!TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
    assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
}

#[test]
fn repeated_respawn_polls_clear_once_and_preserve_modal_training() {
    let _serial = SERIAL.lock().unwrap();
    let old = seed();
    for _ in 0..10 {
        runtime::suspend_selected_route(0);
    }
    let state = STATE.lock().unwrap();
    assert!(!state.session_route.session.accepts(old));
    assert_eq!(CLEANUPS.load(Ordering::Relaxed), 1);
    assert!(state.presentation.menu_battle_active);
    assert!(TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
    assert!(TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
}

#[test]
fn cancelled_respawn_observation_leaves_physical_input_unmodified() {
    let source = include_str!("../../kirby_assist/src/live/mapper.rs");
    let compose = source
        .split("unsafe fn compose_overlay(")
        .nth(1)
        .unwrap()
        .split("/// Freshness and scope gates")
        .next()
        .unwrap();
    let route = compose
        .find(".filter(|object| state.session_route.observed_object == Some(*object))")
        .unwrap();
    let passthrough = compose.find("return;").unwrap();
    let compact: String = compose.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(compact.contains("observation_sequence:state.session_route.observation_sequence,"));
    assert!(compact.contains("raw_tick:state.delivery.raw_tick,object_id:object,"));
    let publication = compose.find("prep.publication = Some(MapperPublication").unwrap();
    let sample = compose.find("sample_tools(").unwrap();
    let commit = compose.find("commit_overlay(").unwrap();
    assert!(route < passthrough && passthrough < publication);
    assert!(publication < sample && sample < commit);
}

#[test]
fn post_map_feedback_only_reads_game_output_and_restores_before_contention() {
    let source = include_str!("../../kirby_assist/src/live/mapper/delivery.rs");
    let finish = source.split("unsafe fn finish_mapper_overlay(").nth(1).unwrap();
    assert!(finish.contains("output: *const c_void"));
    let restore = finish.find("saved.restore();").unwrap();
    let queue = finish.find("queue_delivery(").unwrap();
    assert!(restore < queue);
    let enqueue = source.split("fn queue_delivery(").nth(1).unwrap()
        .split("pub(super) unsafe fn finish_mapper_overlay(").next().unwrap();
    let store = enqueue.find("*slot = Some(DeliveryReceipt").unwrap();
    let release = enqueue.find("drop(slot)").unwrap();
    let drain = enqueue.find("flush_delivery()").unwrap();
    assert!(store < release && release < drain);
    let flush = source.split("fn flush_delivery(").nth(1).unwrap();
    assert!(flush.find("runtime::mapper_output_current").unwrap()
        < flush.find("record_mapped_delivery(").unwrap());
    assert!(!source.contains("*mut c_void"));
    assert!(!source.contains("cast_mut("));
    assert!(source.contains("spacing.acknowledge(tick, mapped.buttons)"));
}

#[test]
fn match_lock_rejects_master_activation_without_resetting_play_or_input_state() {
    let _guard = SERIAL.lock().unwrap();
    let _ = seed();
    MASTER_IN_MATCH.store(true, Ordering::Release);
    runtime::set_runtime_enabled(true);
    assert!(runtime::feature_activity_allowed());
    assert_eq!(STATE.lock().unwrap().survival.guard.output().requested, u32::MAX);
    assert_eq!(CLEANUPS.load(Ordering::Relaxed), 0);
    MASTER_IN_MATCH.store(false, Ordering::Release);
}

#[test]
fn recovery_bindings_follow_this_status_not_last_polls_safety_packet() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    let mut state = State::new();
    state.survival.tech_output.owns_guard = true;
    state.delivery.mash_stick = Some([1., 0.]);
    assert_eq!(state.binding_gates(Some(status::WAIT)), (false, false));
    assert_eq!(state.binding_gates(Some(status::CATCH)), (true, false));
    state.delivery.action_owner.select(true, &[Intent::input_sequence(Owner::Trip, 1)]);
    assert_eq!(state.binding_gates(Some(status::WAIT)), (true, false));
    assert_eq!(state.binding_gates(Some(status::DAMAGE_FLY)), (true, true));
    assert_eq!(state.binding_gates(None), (true, false));
    assert_eq!(state.binding_gates(Some(-1)), (true, false));
}

#[test]
fn missing_report_aborts_playback_but_keeps_the_grab_fence_and_route() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    let mut state = State::new();
    let ticket = state.update_match(true).unwrap();
    let now = Instant::now();
    assert!(state.publish_reader_route(0, ticket, 7, 6, now));
    state.session_route.observed_object = Some(7);
    state.delivery.request_seen = Some(now);
    state.delivery.manual_overlay = Some(Default::default());
    state.delivery.mash_stick = Some([1., 0.]);
    state.survival.tech_output.press = true;
    let packet = ControllerOutput { requested: 1, owned: 1, ..ControllerOutput::NONE };
    state.combat.ledge.evaluate(|_| packet);
    state.combat.kirby.trip_output = packet;
    let owner = &mut state.delivery.action_owner;
    assert_eq!(owner.select(true, &[Intent::input_sequence(Owner::Trip, 1)]), Some(Owner::Trip));
    owner.acknowledge_action(Owner::Trip);
    state.combat.grab_handoff.mapped(1, Some(Owner::Trip), true, true, true);
    let before = state.session_route.observation_sequence;
    let pending = AtomicBool::new(true);
    state.interrupt_if_pending(&pending);
    let interrupted = state.session_route.observation_sequence;
    assert_ne!(interrupted, before);
    state.interrupt_if_pending(&pending);
    assert_eq!(state.session_route.observation_sequence, interrupted);
    assert!(state.session_route.session.accepts(ticket));
    assert!(state.combat.grab_handoff.pending());
    assert_eq!(state.delivery.action_owner.current_owner(), None);
    assert_eq!(state.combat.kirby.trip_output, ControllerOutput::NONE);
    assert_eq!(state.combat.ledge.output(), ControllerOutput::NONE);
    assert!(state.delivery.request_seen.is_none() && state.delivery.manual_overlay.is_none());
    assert!(state.delivery.mash_stick.is_none() && !state.survival.tech_output.press);
}

#[test]
fn route_requires_the_selected_slot_and_a_nonfuture_unexpired_sample() {
    let mut state = State::new();
    let ticket = state.update_match(true).unwrap();
    let now = Instant::now();
    assert!(state.publish_reader_route(0, ticket, 7, 6, now));
    let route = &mut state.session_route;
    route.human_routes[1] = route.human_routes[0];
    assert_eq!(route.current_human(0, now, SESSION_OBSERVATION_GAP), Some(7));
    assert_eq!(route.current_human(1, now, SESSION_OBSERVATION_GAP), None);
    assert_eq!(route.current_human(0, now + SESSION_OBSERVATION_GAP, SESSION_OBSERVATION_GAP), None);
    route.human_routes[0] = Some((7, now + Duration::from_millis(1)));
    assert_eq!(route.current_human(0, now, SESSION_OBSERVATION_GAP), None);
}

#[test]
fn grouped_callback_state_preserves_session_discovery_and_cancellation_fences() {
    const INITIAL: State = State::new();
    let mut state = INITIAL;
    state.session_route.mapping_index = Some(2);
    let ticket = state.update_match(true).unwrap();
    state.session_route.associated_object = Some(7);
    state.session_route.human_routes[2] = Some((7, Instant::now()));
    state.session_route.observation_sequence = 90;
    state.delivery.raw_tick = 12;
    state.delivery.raw_buttons = 3;
    state.delivery.manual_overlay = Some(Default::default());
    state.presentation.menu_fighter_kind = Some(15);
    state.presentation.menu_battle_active = true;
    state.survival.guard.evaluate(|_| ControllerOutput {
        requested: 1,
        owned: 1,
        ..ControllerOutput::NONE
    });
    state.cancel_non_owner(Some(Owner::Defense));
    assert_eq!(state.survival.guard.output().owned, 1);
    state.cancel();
    assert_eq!(state.survival.guard.output().owned, 0);
    assert_eq!(state.session_route.observation_sequence, 91);
    assert_eq!(state.session_route.associated_object, Some(7));
    assert!(state.session_route.session.accepts(ticket));
    assert_eq!(state.delivery.raw_tick, 12);
    assert_eq!(state.delivery.raw_buttons, 3);
    assert!(state.delivery.manual_overlay.is_none());
    assert_eq!(state.presentation.menu_fighter_kind, Some(15));
    assert!(state.presentation.menu_battle_active);
    assert!(state.update_match(false).is_none());
    assert_eq!(state.session_route.mapping_index, Some(2));
    assert_eq!(state.session_route.human_routes, [None; 8]);
    assert!(state.session_route.associated_object.is_none());
    assert!(!state.session_route.session.accepts(ticket));
}

#[test]
fn match_session_replacement_preserves_only_mapper_discovery_not_fighter_routes() {
    let source = include_str!("../../kirby_assist/src/live/state.rs");
    let update = source.split("pub(super) fn update_match(").nth(1).unwrap();
    let update = update
        .split("self.session_route.session.ticket()")
        .next()
        .unwrap();
    let copy = update
        .find("let mapping_index = self.session_route.mapping_index;")
        .unwrap();
    let reset = update.find("self.reset_reusing_reactions();").unwrap();
    let restore = update
        .find("self.session_route.mapping_index = mapping_index;")
        .unwrap();
    assert!(copy < reset && reset < restore);
    assert!(!update.contains("let human_routes"));
    assert!(!update.contains("let associated_object"));
}

#[test]
fn startup_and_reconnect_require_fresh_matching_ownership_without_allocating_a_menu() {
    let _guard = SERIAL.lock().unwrap();
    RUNTIME_ENABLED.store(true, Ordering::Release);
    *STATE.lock().unwrap() = State::new();
    assert_eq!(runtime::mapper_candidate(0), None);
    assert_eq!(STATE.lock().unwrap().session_route.mapping_index, Some(0));
    assert!(STATE.lock().unwrap().presentation.settings_menu.is_none());
    // Native callbacks establish identity; no artificial wait or second press.
    {
        let mut state = STATE.lock().unwrap();
        state.session_route.associated_object = Some(7);
        state.session_route.human_routes[0] = Some((7, Instant::now()));
    }
    assert_eq!(runtime::mapper_candidate(0), Some(7));
    assert_eq!(
        runtime::mapper_candidate(1),
        None,
        "another controller cannot reuse ownership"
    );
    {
        let mut state = STATE.lock().unwrap();
        state.session_route.associated_object = Some(8);
        state.session_route.human_routes[1] = Some((8, Instant::now() - Duration::from_secs(1)));
    }
    assert_eq!(
        runtime::mapper_candidate(1),
        None,
        "expired callbacks cannot authorize features"
    );
    RUNTIME_ENABLED.store(false, Ordering::Release);
    assert_eq!(runtime::mapper_candidate(2), None);
    assert_eq!(
        STATE.lock().unwrap().session_route.mapping_index,
        Some(1),
        "OFF never changes input ownership"
    );
}

mod game {
    include!("support/controller_route.rs");
    pub type Object = u8;
    pub fn object_pointer_aligned(object: *const Object) -> bool {
        !object.is_null() && (object as usize).is_multiple_of(std::mem::align_of::<usize>())
    }
    pub unsafe fn entry_count(_: *mut Object) -> i32 {
        unreachable!("roster enumeration is outside this test")
    }
    pub unsafe fn entry_id(_: *mut Object, _: i32) -> i32 {
        unreachable!("roster enumeration is outside this test")
    }
    pub unsafe fn fighter_kind(_: u32) -> i32 {
        unreachable!("partner enumeration is outside this test")
    }
    pub unsafe fn work_int(_: *mut Object, _: i32) -> i32 {
        unreachable!("partner enumeration is outside this test")
    }
    pub unsafe fn battle_object_id(object: *mut Object) -> u32 {
        object.add(8).cast::<u32>().read()
    }
    pub unsafe fn is_active(id: u32) -> bool {
        id == super::ACTIVE_ID.load(super::Ordering::Relaxed)
    }
    pub unsafe fn module_accessor(_: u32) -> *mut Object {
        super::ACCESSOR.load(super::Ordering::Relaxed)
    }
    pub unsafe fn fighter_entry(_: *mut Object, _: i32) -> u64 {
        super::ACCESSOR.load(super::Ordering::Relaxed) as u64
    }
    pub unsafe fn current_fighter_id(entry: *mut Object) -> u64 {
        u64::from(battle_object_id(entry))
    }
    pub unsafe fn fighter_information(_: *mut Object, entry: i32) -> *mut Object {
        fighter_entry(std::ptr::null_mut(), entry) as *mut Object
    }
    pub unsafe fn is_cpu(_: *mut Object) -> bool {
        !super::HUMAN.load(super::Ordering::Relaxed)
    }
}
static ACTIVE_ID: AtomicU32 = AtomicU32::new(7);
static ACCESSOR: AtomicPtr<u8> = AtomicPtr::new(std::ptr::null_mut());
static HUMAN: AtomicBool = AtomicBool::new(true);
unsafe fn fighter_manager_instance() -> Option<*mut game::Object> {
    Some(std::ptr::NonNull::dangling().as_ptr())
}
unsafe fn active_fighter_manager() -> Option<*mut game::Object> {
    unreachable!("roster enumeration is outside this test")
}
unsafe fn game_entry_id(id: u32) -> i32 {
    if id == 7 {
        0
    } else {
        -1
    }
}
#[path = "../../../crates/game_reader/src/game_reader/reads/roster.rs"]
mod local_fighter;
mod observations {
    pub(super) use super::local_fighter::valid_local_route;
    pub(super) unsafe fn battle_menu_ready_go() -> Option<bool> {
        Some(super::READY_GO.load(super::Ordering::Relaxed))
    }
}
static READY_GO: AtomicBool = AtomicBool::new(true);

#[test]
fn route_checks_reject_missing_inactive_recycled_cpu_and_other_controller_fighters() {
    let _guard = SERIAL.lock().unwrap();
    let mut accessor = Box::new([0usize; 16]);
    let mut control = Box::new([0usize; 36]);
    let mut first = Box::new([0usize; 12]);
    let mut second = Box::new([0usize; 2]);
    let mut input = Box::new([0usize; 2]);
    accessor[1] = 7;
    accessor[9] = control.as_mut_ptr() as usize;
    control[35] = first.as_mut_ptr() as usize;
    first[11] = second.as_mut_ptr() as usize;
    second[1] = input.as_mut_ptr() as usize;
    input[1] = 0;
    ACTIVE_ID.store(7, Ordering::Relaxed);
    HUMAN.store(true, Ordering::Relaxed);
    ACCESSOR.store(accessor.as_mut_ptr().cast(), Ordering::Relaxed);
    unsafe {
        RUNTIME_ENABLED.store(true, Ordering::Release);
        LOCAL_PARTICIPANT.store(false, Ordering::Release);
        *STATE.lock().unwrap() = State::new();
        for _ in 0..3 {
            assert!(!runtime::admit_selected_route(0));
            let state = STATE.lock().unwrap();
            assert_eq!(state.session_route.mapping_index, Some(0));
            assert!(state.session_route.associated_object.is_none());
            assert!(state.presentation.settings_menu.is_none());
            assert!(!runtime::feature_activity_allowed());
        }
        // A selected human callback can now publish its identity because the
        // passthrough mapper retained discovery, not permission to assist.
        {
            let mut state = STATE.lock().unwrap();
            assert_eq!(state.session_route.mapping_index, Some(0));
            state.session_route.session.update(true);
            state.session_route.associated_object = Some(7);
            state.session_route.human_routes[0] = Some((7, Instant::now()));
        }
        READY_GO.store(false, Ordering::Relaxed);
        assert!(
            !runtime::admit_selected_route(0),
            "a retained fighter route before GO must not authorize assistance"
        );
        assert!(!runtime::feature_activity_allowed());
        READY_GO.store(true, Ordering::Relaxed);
        {
            let mut state = STATE.lock().unwrap();
            state.session_route.associated_object = Some(7);
            state.session_route.human_routes[0] = Some((7, Instant::now()));
        }
        assert!(runtime::admit_selected_route(0));
        assert!(runtime::feature_activity_allowed());
        assert!(local_fighter::valid_local_route(7, 0));
        assert!(!local_fighter::valid_local_route(7, 1));
        assert!(!local_fighter::valid_local_route(7, -1));
        assert!(!local_fighter::valid_local_route(8, 0));
        input[1] = 3;
        assert!(!local_fighter::valid_local_route(7, 0));
        assert!(local_fighter::valid_local_route(7, 3));
        input[1] = 0;
        HUMAN.store(false, Ordering::Relaxed);
        assert!(!local_fighter::valid_local_route(7, 0));
        assert!(!runtime::admit_selected_route(0));
        {
            let state = STATE.lock().unwrap();
            assert_eq!(state.session_route.mapping_index, Some(0));
            assert!(state.session_route.associated_object.is_none());
            assert_eq!(state.session_route.human_routes, [None; 8]);
            assert!(!runtime::feature_activity_allowed());
        }
        HUMAN.store(true, Ordering::Relaxed);
        {
            let mut state = STATE.lock().unwrap();
            state.session_route.session.update(true);
            state.session_route.associated_object = Some(7);
            state.session_route.human_routes[0] = Some((7, Instant::now()));
        }
        assert!(runtime::admit_selected_route(0));
        assert!(!runtime::admit_selected_route(1));
        assert_eq!(STATE.lock().unwrap().session_route.mapping_index, Some(1));
        assert!(!runtime::feature_activity_allowed());
        accessor[1] = 8;
        assert!(!local_fighter::valid_local_route(7, 0));
        accessor[1] = 7;
        second[1] = 0;
        assert!(
            !local_fighter::valid_local_route(7, 0),
            "human metadata without a local input chain is insufficient"
        );
        ACCESSOR.store(std::ptr::null_mut(), Ordering::Relaxed);
        assert!(!local_fighter::valid_local_route(7, 0));
    }
}

#[test]
fn suspended_scripts_release_only_the_cancelled_reservation_before_resampling() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    for owner in [Owner::Trip, Owner::Fair, Owner::AutoReact,
                  Owner::GrabDodge, Owner::OutOfShield, Owner::OptionRead] {
        let mut state = State::new();
        let intent = Intent { owner, present: true, committed: true };
        assert_eq!(state.delivery.action_owner.select(true, &[intent]), Some(owner));
        state.suspend_automatic_punishes();
        let cancelled = matches!(owner, Owner::Trip | Owner::Fair);
        assert_eq!(state.delivery.action_owner.current_owner(), (!cancelled).then_some(owner));
        if cancelled {
            assert!(state.delivery.action_owner.allows(Owner::Defense));
        }
    }
}

#[test]
fn held_spacing_and_safety_cannot_interrupt_an_active_reaction() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    let mut state = State::new();
    state.presentation.settings_menu = Some(Menu { selection_state: usize::MAX, ledge_held: false });
    let roll = Intent { owner: Owner::AutoReact, present: true, committed: true };
    let spacing = Intent { owner: Owner::Spacing, present: true, committed: false };
    let safety = Intent { owner: Owner::Safety, present: true, committed: false };
    assert_eq!(state.delivery.action_owner.select(true, &[roll]), Some(Owner::AutoReact));
    state.delivery.action_owner.acknowledge_action(Owner::AutoReact);
    state.combat.reactions.evaluate(|_| ControllerOutput { requested: 1, owned: 1, ..ControllerOutput::NONE });
    assert_eq!(state.delivery.action_owner.set_l_mode_hold(Some(Owner::Spacing)), None);
    state.suspend_automatic_punishes();
    let winner = state.delivery.action_owner.select(true, &[roll, spacing]);
    assert_eq!(winner, Some(Owner::AutoReact));
    state.cancel_non_owner(winner);
    assert_eq!(state.combat.reactions.output().owned, 1);
    let winner = state.delivery.action_owner.select(true, &[roll, spacing, safety]);
    assert_eq!(winner, Some(Owner::AutoReact));
    let winner = state.delivery.action_owner.select(true, &[spacing, safety]);
    assert_eq!(winner, Some(Owner::Safety));
    state.cancel_non_owner(winner);
    assert_eq!(state.combat.reactions.output().owned, 0);
}

#[test]
fn rejected_sequence_discards_playback_without_resetting_session() {
    let mut state = State::new();
    let ticket = state.update_match(true).unwrap();
    state.combat.ledge.preview(kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot::Neutral);
    assert!(state.combat.ledge.policy().is_some());
    state.combat.ledge.evaluate(|_| ControllerOutput { requested: 1, owned: 1, ..ControllerOutput::NONE });
    state.cancel_rejected_sequence(Owner::Ledge);
    assert!(state.combat.ledge.policy().is_none());
    assert_eq!(state.combat.ledge.output().owned, 0);
    assert!(state.session_route.session.accepts(ticket));
}

#[test]
fn fresh_reader_route_rejoins_after_expired_death_session_and_rejects_old_tickets() {
    let mut state = State::new();
    state.session_route.mapping_index = Some(0);
    let old = state.update_match(true).unwrap();
    assert!(state.publish_reader_route(0, old, 7, 6, Instant::now()));
    state.update_match(false);
    let respawn = state.update_match(true).unwrap();
    assert!(state.session_route.associated_object.is_none());
    assert!(!state.publish_reader_route(0, old, 7, 6, Instant::now()));
    assert!(state.publish_reader_route(0, respawn, 8, 15, Instant::now()));
    assert_eq!(state.session_route.associated_object, Some(8));
    assert_eq!(state.session_route.human_routes[0].unwrap().0, 8);
    assert_eq!(state.presentation.menu_fighter_kind, Some(15));
    assert_eq!(state.session_route.fighter_kind, Some(15));
    assert!(!state.publish_reader_route(0, respawn, 8, -1, Instant::now()));
    assert_eq!(state.presentation.menu_fighter_kind, Some(15));
    assert!(state.session_route.session.accepts(respawn));

    let source = include_str!("../../kirby_assist/src/live/mapper.rs");
    assert!(source.find("let session_ticket = live_match_ticket()?").unwrap()
        < source.find("state.publish_reader_route(").unwrap());
    assert!(source.find("state.publish_reader_route(").unwrap()
        < source.find("runtime::admit_selected_route(index)").unwrap());
}


#[test]
fn rejected_followup_clears_only_its_output_and_keeps_session() {
    let mut state = State::new();
    let ticket = state.update_match(true).unwrap();
    state.combat.kirby.trip_output = ControllerOutput { requested: 1, owned: 1, ..ControllerOutput::NONE };
    state.combat.kirby.fair_output = ControllerOutput { requested: 2, owned: 2, ..ControllerOutput::NONE };
    state.cancel_rejected_sequence(Owner::Trip);
    assert_eq!(state.combat.kirby.trip_output, ControllerOutput::NONE);
    assert_eq!(state.combat.kirby.fair_output.owned, 2);
    state.cancel_rejected_sequence(Owner::Fair);
    assert_eq!(state.combat.kirby.fair_output, ControllerOutput::NONE);
    assert!(state.session_route.session.accepts(ticket));
}

#[test]
fn guard_clear_preserves_other_survival_state() {
    let mut state = State::new();
    state.survival.guard.evaluate(|_| ControllerOutput { requested: 1, owned: 1, ..ControllerOutput::NONE });
    state.survival.tech_input = Some(TechInput::default());
    state.survival.guard.reset();
    assert!(!state.survival.guard.guarding());
    assert_eq!(state.survival.guard.output(), ControllerOutput::NONE);
    assert!(state.survival.guard.policy().is_none());
    assert!(state.survival.tech_input.is_some());
}

#[test]
fn contended_delivery_is_applied_once_after_the_lock_is_released() {
    let _guard = SERIAL.lock().unwrap();
    let ticket = seed();
    let pending = Mutex::new(Some(PUBLICATION));
    let mut guard = STATE.lock().unwrap();
    guard.session_route.observed_object = Some(7);
    guard.delivery.raw_tick = 12;
    for _ in 0..4096 {
        assert!(State::drain_delivery(&pending, &STATE, |_, _| panic!("busy")).is_none());
    }
    assert_eq!(*pending.lock().unwrap(), Some(PUBLICATION));
    drop(guard);
    let mut applied = 0;
    let mut slot = State::drain_delivery(&pending, &STATE, |state, packet| {
        assert!(runtime::mapper_output_current(state, 0, ticket, Some(packet)));
        applied += 1;
    }).unwrap();
    assert!(slot.is_none());
    assert!(State::drain_delivery(&pending, &STATE, |_, _| panic!("busy slot")).is_none());
    *slot = Some(PUBLICATION);
    drop(slot);
    STATE.lock().unwrap().delivery.raw_tick += 1;
    for _ in 0..4096 {
        let slot = State::drain_delivery(&pending, &STATE, |state, packet| {
            if runtime::mapper_output_current(state, 0, ticket, Some(packet)) {
                applied += 1;
            }
        }).unwrap();
        assert!(slot.is_none());
    }
    assert_eq!(applied, 1);
}

#[test]
fn compatible_watches_cannot_replay_losing_packets_on_a_duplicate_poll() {
    let mut state = State::new();
    state.presentation.settings_menu = Some(Menu { selection_state: usize::MAX, ledge_held: false });
    let packet = ControllerOutput { owned: 1, requested: 1, stick: Some([1., 0.]), ..ControllerOutput::NONE };
    for winner in [Owner::Spacing, Owner::Defense, Owner::GrabDodge, Owner::Safety] {
        state.survival.guard.evaluate(|_| packet);
        state.survival.oos.evaluate(|_| packet);
        state.survival.spot_dodge.evaluate(|_| packet);
        state.combat.ledge.evaluate(|_| packet);
        for _ in 0..2 {
            state.cancel_non_owner(Some(winner));
            assert_eq!(state.survival.guard.guarding(), winner == Owner::Defense);
            assert_eq!(state.survival.guard.output().owned != 0, winner == Owner::Defense);
            assert_eq!(state.survival.spot_dodge.output().owned != 0, winner == Owner::GrabDodge);
            assert_eq!(state.survival.oos.output().owned, 0);
            assert_eq!(state.combat.ledge.output().owned, 0);
        }
    }
}

#[test]
fn busy_missed_sample_revokes_input_but_keeps_one_current_receipt_until_cleanup() {
    let _serial = SERIAL.lock().unwrap();
    READY_GO.store(true, Ordering::Relaxed);
    for disconnect in [false, true] {
        let ticket = seed();
        let mut pad = controller::Controller { npad: 0, connected: 1, ..Default::default() };
        let mut state = STATE.lock().unwrap();
        state.delivery.raw_tick = PUBLICATION.raw_tick;
        state.delivery.evaluated_snapshot = Some(kirby_assist_core::bridge::api::SnapshotId {
            local: 7, generation: 1, update: 9,
        });
        let missed = unsafe {
            runtime::suspend_unsampled_controller(std::ptr::addr_of_mut!(pad).cast(), 0, 0,
                |_| panic!("state already locked"))
        };
        assert!(missed && !runtime::feature_activity_allowed());
        if disconnect {
            pad.connected = 0;
            unsafe {
                runtime::suspend_unsampled_controller(std::ptr::addr_of_mut!(pad).cast(), 0, 0,
                    |_| panic!("disconnected"))
            };
        }
        drop(state);
        let pending = Mutex::new(Some(PUBLICATION));
        drop(State::drain_delivery(&pending, &STATE, |state, packet| {
            assert_eq!(runtime::mapper_feedback_allowed(state, 0), !disconnect);
            assert!(!runtime::mapper_output_current(state, 1, ticket, Some(packet)));
            let stale = MapperPublication { raw_tick: 11, ..packet };
            assert!(!runtime::mapper_output_current(state, 0, ticket, Some(stale)));
            if runtime::mapper_output_current(state, 0, ticket, Some(packet)) {
                state.combat.grab_handoff.mapped(12, Some(Owner::AutoReact), true, true, true);
            }
        }).unwrap());
        let mut state = STATE.lock().unwrap();
        runtime::finish_deferred_miss(&mut state, 0);
        assert_eq!(state.delivery.missed_at.is_some(), !disconnect);
        assert_eq!(state.combat.grab_handoff.pending(), !disconnect);
        assert!(!runtime::mapper_output_current(&state, 0, ticket, Some(PUBLICATION)));
        assert!(!runtime::feature_activity_allowed());
        drop(state);
        if disconnect {
            assert_eq!(runtime::mapper_candidate(0), None);
            assert_clean(ticket);
        }
    }
}

#[test]
fn missing_sample_revokes_only_the_configured_controller() {
    let _serial = SERIAL.lock().unwrap();
    let ticket = seed();
    READY_GO.store(true, Ordering::Relaxed);
    let poll = |index, npad, connected, expected| {
        let mut pad = controller::Controller { npad, connected, ..Default::default() };
        let mut settled = false;
        let missed = unsafe {
            runtime::suspend_unsampled_controller(std::ptr::addr_of_mut!(pad).cast(), index, 0, |state| {
                assert!(runtime::feature_activity_allowed());
                assert!(state.delivery.missed_at.is_none());
                assert!(state.session_route.session.accepts(ticket));
                settled = true;
            })
        };
        assert_eq!((settled, missed), (expected, expected));
    };
    poll(1, 1, 0, false);
    assert!(runtime::feature_activity_allowed());
    assert!(STATE.lock().unwrap().session_route.session.accepts(ticket));
    {
        let mut state = STATE.lock().unwrap();
        assert!(state.publish_reader_route(0, ticket, 7, 15, Instant::now()));
        state.delivery.evaluated_snapshot = Some(kirby_assist_core::shared::observations::observation::SnapshotId {
            local: 7, generation: 1, update: 9,
        });
    }
    poll(1, 1, 1, false);
    poll(0, 0, 1, true);
    assert!(!runtime::feature_activity_allowed());
    {
        let state = STATE.lock().unwrap();
        assert!(state.session_route.session.accepts(ticket));
        assert!(state.session_route.current_human(0, Instant::now(), SESSION_OBSERVATION_GAP).is_none());
        assert!(state.delivery.request_seen.is_none());
    }
    poll(0, 0, 1, false);
    assert!(!STATE.lock().unwrap().session_route.session.accepts(ticket));
    assert!(STATE.lock().unwrap().presentation.menu_battle_active);
    poll(0, 0, 0, false);
    assert_clean(ticket);
}

#[test]
fn same_object_fighter_kind_change_clears_kirby_state_and_proposals() {
    use kirby_assist_core::fighters::fighter_kinds::{KIRBY, YOSHI};
    let mut state = State::new();
    let ticket = state.update_match(true).unwrap();
    assert!(state.publish_reader_route(0, ticket, 7, KIRBY, Instant::now()));
    state.combat.kirby.fair_followup = Some(Default::default());
    state.combat.kirby.trip_followup = Some(Default::default());
    state.combat.kirby.fair_output = ControllerOutput { requested: 1, owned: 1, ..ControllerOutput::NONE };
    state.combat.kirby.trip_output = state.combat.kirby.fair_output;
    assert!(state.publish_reader_route(0, ticket, 7, YOSHI, Instant::now()));
    assert!(state.combat.kirby.fair_followup.is_none());
    assert!(state.combat.kirby.trip_followup.is_none());
    assert_eq!(state.combat.kirby.fair_output, ControllerOutput::NONE);
    assert_eq!(state.combat.kirby.trip_output, ControllerOutput::NONE);
    assert_eq!(state.session_route.fighter_kind, Some(YOSHI));
    assert!(state.session_route.session.accepts(ticket));
}
