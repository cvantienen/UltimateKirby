//! Execute the production teardown and route validator with local native stubs.
//! No Switch calls, hooks, SD/network access or synthetic controller injection.
#![allow(dead_code, unexpected_cfgs)]
use kirby_assist_core::session::{MatchSession, SessionTicket};
use std::time::{Duration, Instant};
const SESSION_OBSERVATION_GAP: Duration = Duration::from_millis(250);
use std::sync::{
    atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering},
    Mutex,
};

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
static DIAGNOSTIC_RESETS: AtomicUsize = AtomicUsize::new(0);
static DIAGNOSTIC_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAN_ACTIVE: AtomicBool = AtomicBool::new(false);
static TELEMETRY_ACTIVE: AtomicBool = AtomicBool::new(false);
static LOG_MESSAGES: Mutex<Vec<String>> = Mutex::new(Vec::new());
struct Menu {
    selection_state: usize,
}
impl Menu {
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
struct State {
    session: MatchSession,
    observation_sequence: u64,
    settings_menu: Option<Menu>,
    menu_fighter_kind: Option<i32>,
    fighter_kind: Option<i32>,
    associated_object: Option<u32>,
    observed_object: Option<u32>,
    raw_tick: i64,
    menu_battle_active: bool,
    mapping_index: Option<i32>,
    human_routes: [Option<(u32, Instant)>; 8],
    requested: u32,
    owned: u32,
    pending_track: Option<u32>,
}
impl State {
    fn clear_diagnostics(&mut self) {
        DIAGNOSTIC_RESETS.fetch_add(1, Ordering::Relaxed);
    }
    fn cancel(&mut self) {
        self.requested = 0;
        self.owned = 0;
        self.pending_track = None;
    }
    const fn new() -> Self {
        Self {
            session: MatchSession::new(),
            observation_sequence: 0,
            settings_menu: None,
            menu_fighter_kind: None,
            fighter_kind: None,
            associated_object: None,
            observed_object: None,
            raw_tick: 0,
            menu_battle_active: false,
            mapping_index: None,
            human_routes: [None; 8],
            requested: 0,
            owned: 0,
            pending_track: None,
        }
    }
}
static STATE: Mutex<State> = Mutex::new(State::new());
mod attack_sources {
    pub fn clear() {
        super::CLEANUPS.fetch_add(1, super::Ordering::Relaxed);
    }
}
mod settings_menu {
    pub fn clear_runtime_ui() {
        super::TOAST.store(false, super::Ordering::Release);
    }
    pub fn show_master_status(on: bool) {
        super::TOAST.store(on, super::Ordering::Relaxed);
    }
}
mod performance {
    pub fn set_enabled(_: bool) {}
    pub fn clear() {}
}
mod calibration {
    pub fn clear() {}
}
mod logging {
    pub fn set_runtime_active(active: bool) {
        if !active { super::DIAGNOSTIC_ACTIVE.store(false, super::Ordering::Release); }
    }
    pub fn session() -> u64 {
        u64::from(super::DIAGNOSTIC_ACTIVE.load(super::Ordering::Acquire))
    }
    pub fn write_for_session(session: u64, message: &str) {
        if session != 0 && session == self::session() {
            super::LOG_MESSAGES.lock().unwrap().push(message.into());
        }
    }
    pub fn clear_snapshot() {}
    pub fn observe(training: bool) {
        super::DIAGNOSTIC_ACTIVE.store(training, super::Ordering::Release);
    }
}
mod diagnostics {
    pub mod continuous {
        pub fn set_runtime_active(active: bool) {
            if !active {
                super::lan::revoke();
                super::telemetry::revoke();
            }
        }
    }
    pub mod lan {
        pub fn revoke() {
            crate::LAN_ACTIVE.store(false, crate::Ordering::Release);
        }
    }
    pub mod telemetry {
        pub fn revoke() {
            crate::TELEMETRY_ACTIVE.store(false, crate::Ordering::Release);
        }
    }
}
#[path = "../../../src/live/runtime.rs"]
mod runtime;

#[test]
fn training_tools_clear_before_collection_and_revoke_even_when_state_is_busy() {
    let _serial = SERIAL.lock().unwrap();
    RUNTIME_ENABLED.store(true, Ordering::Release);
    runtime::observe_training_tools(false);
    DIAGNOSTIC_RESETS.store(0, Ordering::Relaxed);
    let state = STATE.lock().unwrap();
    runtime::observe_training_tools(true);
    assert!(!DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
    assert_eq!(DIAGNOSTIC_RESETS.load(Ordering::Relaxed), 0);
    drop(state);
    runtime::observe_training_tools(true);
    assert!(DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
    assert_eq!(DIAGNOSTIC_RESETS.load(Ordering::Relaxed), 1);
    runtime::observe_training_tools(true);
    assert_eq!(DIAGNOSTIC_RESETS.load(Ordering::Relaxed), 1);

    LAN_ACTIVE.store(true, Ordering::Release);
    TELEMETRY_ACTIVE.store(true, Ordering::Release);
    let state = STATE.lock().unwrap();
    runtime::observe_training_tools(false);
    assert!(!DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
    assert!(!LAN_ACTIVE.load(Ordering::Acquire));
    assert!(!TELEMETRY_ACTIVE.load(Ordering::Acquire));
    drop(state);
    runtime::observe_training_tools(false);
    assert_eq!(DIAGNOSTIC_RESETS.load(Ordering::Relaxed), 2);
    runtime::observe_training_tools(true);
    assert_eq!(DIAGNOSTIC_RESETS.load(Ordering::Relaxed), 3);
    assert!(!LAN_ACTIVE.load(Ordering::Acquire));
    assert!(!TELEMETRY_ACTIVE.load(Ordering::Acquire));
    runtime::observe_training_tools(false);
}

fn seed() -> kirby_assist_core::session::SessionTicket {
    RUNTIME_ENABLED.store(true, Ordering::Release);
    LOCAL_PARTICIPANT.store(true, Ordering::Release);
    MASTER_IN_MATCH.store(false, Ordering::Release);
    TRAINING_PASSTHROUGH.store(true, Ordering::Relaxed);
    TRAINING_MODAL_HANDOFF.store(true, Ordering::Relaxed);
    CLEANUPS.store(0, Ordering::Relaxed);
    MENU_ENDS.store(0, Ordering::Relaxed);
    let mut state = STATE.lock().unwrap();
    *state = State::new();
    state.session.update(true);
    state.observation_sequence = 90;
    state.settings_menu = Some(Menu {
        selection_state: 42,
    });
    state.menu_fighter_kind = Some(15);
    state.fighter_kind = Some(15);
    state.associated_object = Some(7);
    state.menu_battle_active = true;
    state.mapping_index = Some(0);
    state.human_routes[0] = Some((7, Instant::now()));
    state.requested = u32::MAX;
    state.owned = u32::MAX;
    state.pending_track = Some(7);
    state.session.ticket().unwrap()
}

fn assert_clean(old: kirby_assist_core::session::SessionTicket) {
    let mut state = STATE.lock().unwrap();
    assert!(!state.session.accepts(old));
    state.session.update(true);
    assert!(
        !state.session.accepts(old),
        "old observations cannot rejoin a fresh session"
    );
    assert!(state.observation_sequence > 90);
    assert!(state
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.selection_state == 0));
    assert!(state.menu_fighter_kind.is_none() && state.fighter_kind.is_none());
    assert!(state.associated_object.is_none());
    assert!(!state.menu_battle_active && state.mapping_index.is_none());
    assert_eq!(state.human_routes, [None; 8]);
    assert_eq!((state.requested, state.owned), (0, 0));
    assert!(state.pending_track.is_none());
}

#[test]
fn lifecycle_logs_record_transitions_without_repeating_idle_polls() {
    let _guard = SERIAL.lock().unwrap();
    seed();
    DIAGNOSTIC_ACTIVE.store(true, Ordering::Release);
    LOG_MESSAGES.lock().unwrap().clear();
    runtime::suspend_participation();
    for _ in 0..600 {
        runtime::suspend_participation();
    }
    runtime::set_runtime_enabled(false);
    runtime::set_runtime_enabled(false);
    runtime::set_runtime_enabled(true);
    assert_eq!(
        *LOG_MESSAGES.lock().unwrap(),
        [
            "runtime participation suspended: pending assistance revoked",
        ]
    );
    DIAGNOSTIC_ACTIVE.store(false, Ordering::Release);
    LOG_MESSAGES.lock().unwrap().clear();
    runtime::set_runtime_enabled(false);
    assert!(LOG_MESSAGES.lock().unwrap().is_empty());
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
    assert_eq!(MENU_ENDS.load(Ordering::Relaxed), 1);
}

#[test]
fn stale_route_retains_menu_identity_but_explicit_shutdown_clears_it() {
    let _guard = SERIAL.lock().unwrap();
    let _ = seed();
    runtime::suspend_selected_route(0);
    MENU_PRESENTATIONS.store(0, Ordering::Relaxed);
    {
        let state = STATE.lock().unwrap();
        assert!(state.menu_battle_active);
        assert_eq!(state.menu_fighter_kind, Some(15));
        assert!(state.fighter_kind.is_none());
        assert!(state.associated_object.is_none());
        assert!(state
            .settings_menu
            .as_ref()
            .is_some_and(|menu| menu.selection_state == 42));
        assert_eq!(MENU_ENDS.load(Ordering::Relaxed), 0);
    }
    runtime::set_runtime_enabled(false);
    let state = STATE.lock().unwrap();
    assert!(!state.menu_battle_active);
    assert!(state.menu_fighter_kind.is_none());
    assert!(state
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
    assert_eq!(STATE.lock().unwrap().mapping_index, Some(2));
    // The disconnected-wrapper path calls the full suspension, not the
    // connected selected-route suspension used while waiting for callbacks.
    runtime::suspend_participation();
    assert!(STATE.lock().unwrap().mapping_index.is_none());
    assert!(!runtime::feature_activity_allowed());
    assert!(!unsafe { runtime::admit_selected_route(2) });
    runtime::set_runtime_enabled(false);
    assert!(STATE.lock().unwrap().mapping_index.is_none());
    assert!(!runtime::feature_activity_allowed());
}

#[test]
fn stale_established_route_retains_discovery_but_revokes_old_policy_and_session() {
    let _guard = SERIAL.lock().unwrap();
    let old = seed();
    STATE.lock().unwrap().human_routes[0] = Some((7, Instant::now() - Duration::from_secs(1)));
    assert!(!unsafe { runtime::admit_selected_route(0) });
    let state = STATE.lock().unwrap();
    assert_eq!(state.mapping_index, Some(0));
    assert!(!state.session.accepts(old));
    assert!(state.associated_object.is_none());
    assert_eq!(state.human_routes, [None; 8]);
    assert_eq!((state.requested, state.owned), (0, 0));
    assert!(state.pending_track.is_none());
    assert!(state
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.selection_state == 42));
    assert!(state.menu_battle_active);
    assert_eq!(state.menu_fighter_kind, Some(15));
    assert!(state.fighter_kind.is_none() && state.associated_object.is_none());
    assert!(!runtime::feature_activity_allowed());
}

#[test]
fn post_map_fence_rejects_cancelled_replaced_or_newer_packets() {
    let _guard = SERIAL.lock().unwrap();
    let ticket = seed();
    let mut state = STATE.lock().unwrap();
    state.observed_object = Some(7);
    state.raw_tick = 12;
    let packet = Some((90, 12, 7));
    assert!(runtime::mapper_output_current(&state, 0, ticket, packet));
    assert!(!runtime::mapper_output_current(&state, 0, ticket, None));
    assert!(!runtime::mapper_output_current(&state, 1, ticket, packet));
    state.observation_sequence += 1;
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.observation_sequence = 90;
    state.raw_tick += 1;
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.raw_tick = 12;
    state.associated_object = Some(8);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.associated_object = Some(7);
    state.observed_object = Some(8);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    state.observed_object = Some(7);
    LOCAL_PARTICIPANT.store(false, Ordering::Release);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    LOCAL_PARTICIPANT.store(true, Ordering::Release);
    RUNTIME_ENABLED.store(false, Ordering::Release);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
    RUNTIME_ENABLED.store(true, Ordering::Release);
    state.session.update(false);
    state.session.update(true);
    assert!(!runtime::mapper_output_current(&state, 0, ticket, packet));
}

#[test]
fn cancelled_respawn_observation_leaves_physical_input_unmodified() {
    let source = include_str!("../../../src/live/mapper.rs");
    let compose = source
        .split("unsafe fn compose_overlay(")
        .nth(1)
        .unwrap()
        .split("/// Freshness and scope gates")
        .next()
        .unwrap();
    let route = compose
        .find(".filter(|object| state.observed_object == Some(*object))")
        .unwrap();
    let passthrough = compose.find("return;").unwrap();
    let publication = compose
        .find("prep.publication = Some((state.observation_sequence, state.raw_tick, object));")
        .unwrap();
    let sample = compose.find("sample_tools(").unwrap();
    let commit = compose.find("commit_overlay(").unwrap();
    assert!(route < passthrough && passthrough < publication);
    assert!(publication < sample && sample < commit);
}

#[test]
fn post_map_wiring_checks_before_mutations_and_restores_rejected_packets() {
    let source = include_str!("../../../src/live/mapper.rs");
    let finish = source
        .split("pub(super) unsafe fn finish_mapper_overlay(")
        .nth(1)
        .unwrap();
    let fence = finish.find("runtime::mapper_output_current").unwrap();
    let rejection = finish.find("if !current {").unwrap();
    let restore = finish[rejection..].find("saved.restore();").unwrap() + rejection;
    let exit = finish[rejection..].find("return;").unwrap() + rejection;
    let apply = finish
        .find("apply_mapper_output_adjustments(output")
        .unwrap();
    let taunts = finish.find("suppress_reserved_taunts").unwrap();
    let unlock = finish.find("drop(state_guard);").unwrap();
    assert!(fence < rejection && rejection < restore && restore < exit && exit < apply);
    assert!(apply < unlock && taunts < unlock);
    assert!(finish[unlock..].contains("saved.restore();"));
    let delivery = source
        .split("unsafe fn record_mapped_delivery(")
        .nth(1)
        .unwrap();
    let delivery = delivery.split("///").next().unwrap();
    let recheck = delivery.find("runtime::mapper_output_current").unwrap();
    assert!(delivery.find("STATE.lock()").unwrap() < recheck);
    assert!(recheck < delivery.find("spacing.mapped(tick)").unwrap());
    assert!(delivery.contains("publication: Option<(u64, i64, u32)>"));
    assert!(finish.contains("            publication,\n            feedback,"));
}

#[test]
fn master_off_hooks_pass_through_before_menu_and_telemetry_work() {
    let source = include_str!("../../../src/live.rs");
    let mapper = source.split("unsafe fn map_controls(").nth(1).unwrap();
    let off = mapper.find("if !RUNTIME_ENABLED.load(Ordering::Acquire) {").unwrap();
    let scene = mapper.find("observe_training_tools(game::is_training_mode());").unwrap();
    assert!(off < scene);
    let passthrough = &mapper[off..scene];
    assert!(passthrough.contains("original!()(mappings, index, output, wrapper, arg);"));
    assert!(passthrough.contains("return;"));
    assert!(!passthrough.contains("prepare_standalone_menu"));
    assert!(!passthrough.contains("publish_telemetry_input"));
    let observer = source.split("unsafe fn observe_commands(").nth(1).unwrap();
    assert!(observer.find("!RUNTIME_ENABLED.load(Ordering::Acquire)").unwrap()
        < observer.find("continuous::start_after_validated_callback").unwrap());
    let menu = include_str!("../../../src/live/settings_menu/menu.rs");
    let draw = menu.split("unsafe extern \"C\" fn draw()").nth(1).unwrap();
    assert!(draw.find("if !super::super::RUNTIME_ENABLED.load(Ordering::Acquire) { return; }").unwrap()
        < draw.find("let local_fighter_present").unwrap());
    let poll = menu.split("unsafe fn poll_scene_menu()").nth(1).unwrap();
    assert!(poll.find("RUNTIME_ENABLED.load").unwrap() < poll.find("selected_hid_buttons()").unwrap());
}

#[test]
fn match_lock_allows_immediate_off_but_rejects_on_until_match_ends() {
    let _guard = SERIAL.lock().unwrap();
    let old = seed();
    DIAGNOSTIC_ACTIVE.store(true, Ordering::Release);
    LAN_ACTIVE.store(true, Ordering::Release);
    TELEMETRY_ACTIVE.store(true, Ordering::Release);
    MASTER_IN_MATCH.store(true, Ordering::Release);
    runtime::set_runtime_enabled(false);
    assert!(!runtime::feature_activity_allowed());
    assert!(!DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
    assert!(!LAN_ACTIVE.load(Ordering::Acquire));
    assert!(!TELEMETRY_ACTIVE.load(Ordering::Acquire));
    assert_clean(old);
    runtime::observe_training_tools(true);
    assert!(!DIAGNOSTIC_ACTIVE.load(Ordering::Acquire));
    runtime::set_runtime_enabled(true);
    assert!(!RUNTIME_ENABLED.load(Ordering::Acquire));
    MASTER_IN_MATCH.store(false, Ordering::Release);
    runtime::set_runtime_enabled(true);
    assert!(RUNTIME_ENABLED.load(Ordering::Acquire));
}

#[test]
fn match_session_replacement_preserves_only_mapper_discovery_not_fighter_routes() {
    let source = include_str!("../../../src/live/state.rs");
    let update = source.split("pub(super) fn update_match(").nth(1).unwrap();
    let update = update.split("self.session.ticket()").next().unwrap();
    let copy = update
        .find("let mapping_index = self.mapping_index;")
        .unwrap();
    let reset = update.find("*self = Self::new();").unwrap();
    let restore = update.find("self.mapping_index = mapping_index;").unwrap();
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
    assert_eq!(STATE.lock().unwrap().mapping_index, Some(0));
    assert!(STATE.lock().unwrap().settings_menu.is_none());
    // Native callbacks establish identity; no artificial wait or second press.
    {
        let mut state = STATE.lock().unwrap();
        state.associated_object = Some(7);
        state.human_routes[0] = Some((7, Instant::now()));
    }
    assert_eq!(runtime::mapper_candidate(0), Some(7));
    assert_eq!(
        runtime::mapper_candidate(1),
        None,
        "another controller cannot reuse ownership"
    );
    {
        let mut state = STATE.lock().unwrap();
        state.associated_object = Some(8);
        state.human_routes[1] = Some((8, Instant::now() - Duration::from_secs(1)));
    }
    assert_eq!(
        runtime::mapper_candidate(1),
        None,
        "expired callbacks cannot authorize features"
    );
    RUNTIME_ENABLED.store(false, Ordering::Release);
    assert_eq!(runtime::mapper_candidate(2), None);
    assert_eq!(
        STATE.lock().unwrap().mapping_index,
        Some(1),
        "OFF never changes input ownership"
    );
}

mod game {
    pub type Object = u8;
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
#[path = "../../../src/live/fighter_roster.rs"]
mod local_fighter;
mod observations {
    pub(super) use super::local_fighter::valid_local_route;
}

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
            assert_eq!(state.mapping_index, Some(0));
            assert!(state.associated_object.is_none());
            assert!(state.settings_menu.is_none());
            assert!(!runtime::feature_activity_allowed());
        }
        // A selected human callback can now publish its identity because the
        // passthrough mapper retained discovery, not permission to assist.
        {
            let mut state = STATE.lock().unwrap();
            assert_eq!(state.mapping_index, Some(0));
            state.session.update(true);
            state.associated_object = Some(7);
            state.human_routes[0] = Some((7, Instant::now()));
        }
        assert!(runtime::admit_selected_route(0));
        assert!(runtime::feature_activity_allowed());
        assert!(local_fighter::valid_local_route(7, 0));
        assert!(!local_fighter::valid_local_route(7, 1));
        assert!(!local_fighter::valid_local_route(7, -1));
        assert!(!local_fighter::valid_local_route(8, 0));
        HUMAN.store(false, Ordering::Relaxed);
        assert!(!local_fighter::valid_local_route(7, 0));
        assert!(!runtime::admit_selected_route(0));
        {
            let state = STATE.lock().unwrap();
            assert_eq!(state.mapping_index, Some(0));
            assert!(state.associated_object.is_none());
            assert_eq!(state.human_routes, [None; 8]);
            assert!(!runtime::feature_activity_allowed());
        }
        HUMAN.store(true, Ordering::Relaxed);
        {
            let mut state = STATE.lock().unwrap();
            state.session.update(true);
            state.associated_object = Some(7);
            state.human_routes[0] = Some((7, Instant::now()));
        }
        assert!(runtime::admit_selected_route(0));
        assert!(!runtime::admit_selected_route(1));
        assert_eq!(STATE.lock().unwrap().mapping_index, Some(1));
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
