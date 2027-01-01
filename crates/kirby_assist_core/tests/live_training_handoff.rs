//! Exercise the production Training handoff with host-only state and menu stubs.
#![allow(dead_code)]
use std::{ffi::c_void, sync::OnceLock};
use kirby_assist_core::live_input::LiveConfig as Config;
use kirby_assist_core::runtime::session::SessionTicket;
#[path = "../../kirby_assist/src/live/controller.rs"]
mod controller;
use controller::{selected_controller, trace, ControllerRestore};
static CONFIG: OnceLock<Box<Config>> = OnceLock::new();
static RUNTIME_ENABLED: AtomicBool = AtomicBool::new(true);

mod game {
    pub fn is_training_mode() -> bool { super::TRAINING_MODE.load(super::Ordering::Relaxed) }
    pub struct Sample { pub local: u32 }
    pub struct Fighter { pub id: u32, pub kind: i32 }
    impl Fighter { pub fn has_combat_state(&self) -> bool { false } }
    impl Sample {
        pub fn fighter(&self, _: u32, _: super::Instant) -> Option<Fighter> { None }
    }
    pub fn with_current<T>(_: impl FnOnce(&Sample, super::Instant) -> T) -> Option<T> {
        panic!("standalone fallback must not query combat admission")
    }
}
mod observations { pub fn battle_menu_ready_go() -> Option<bool> { Some(true) } }
mod master_switch {
    pub fn player() -> u32 { super::CONFIG.get().unwrap().player_index }
}
mod runtime {
    pub fn suspend_participation() {}
    pub fn admit_selected_route(_: i32) -> bool { false }
}
fn refresh_master_match_lock(_: Option<bool>) {}
fn live_match_ticket() -> Option<SessionTicket> { None }
static TRAINING_MODE: AtomicBool = AtomicBool::new(true);
#[path = "../../kirby_assist/src/live"]
mod live {
    use super::*;
    #[path = "mapper"]
    pub mod mapper {
        use super::*;
        pub fn startup_systems(_: &crate::Config) -> (bool, bool, bool, bool, bool) {
            (true, true, true, false, false)
        }

            pub fn local_route_current(_: &crate::State, _: i32) -> bool { false }
            pub fn track_menu_battle(_: &mut crate::State, _: i32, _: bool, _: Option<bool>) {}
        #[path = "physical_menu.rs"]
        mod physical_menu;
        use physical_menu::standalone_menu;
        pub unsafe fn standalone(wrapper: *mut crate::c_void, index: i32) -> Option<crate::ControllerRestore> {
            standalone_menu::prepare_standalone_menu(wrapper, index)
        }
    }
}
use kirby_assist_core::manual_controls::DPAD_UP;
use kirby_assist_core::shared::native_input::{ButtonTrace, ControlLayout, MAPPER_MINUS, MAPPER_PLUS, MAPPER_ZL};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Instant,
};

static TRAINING_MODAL_HANDOFF: AtomicBool = AtomicBool::new(false);
static TRAINING_PASSTHROUGH: AtomicBool = AtomicBool::new(false);
static SERIAL: Mutex<()> = Mutex::new(());

mod settings_menu {
    use super::*;

    pub fn observe_menu_controller(_: Instant) {}
    pub fn observe_scene(_: Option<bool>, _: bool) {}
    pub fn poll_maintenance() {}
    pub fn monitor_chord(buttons: u32) -> bool {
        kirby_assist_core::settings_menu::monitor_chord(buttons)
    }
    #[derive(Default)]
    pub struct MenuInput {
        pub fighter_kind: Option<i32>,
        pub buttons: u32,
    }
    impl MenuInput {
        pub fn from_controller(_: &Config, buttons: u32, _: bool) -> Self {
            Self { buttons, ..Default::default() }
        }
    }

    #[derive(Default)]
    pub struct SettingsMenu {
        pub observations: Vec<(u32, ControlLayout)>,
        pub displayed: std::cell::Cell<Option<bool>>,
        pub resumed: usize,
        pub opened: usize,
        pub consumed: u32,
        pub builtin_consumed: u32,
        pub inputs: usize,
        pub visible: bool,
    }

    impl SettingsMenu {
        pub fn visible(&self) -> bool { self.visible }
        pub fn navigation_consumed(&self) -> u32 { self.consumed }
        pub fn assistance_off(&self) -> bool { false }
        pub fn input(&mut self, input: MenuInput) {
            self.inputs += 1;
            self.consumed = input.buttons;
        }
        pub fn input_retained_presentation(&mut self, input: MenuInput) -> u32 {
            self.input(input);
            self.consumed
        }
        pub fn observe_passthrough(&mut self, buttons: u32, layout: ControlLayout) {
            self.observations.push((buttons, layout));
        }
        pub fn display_battle(&self, active: bool) {
            self.displayed.set(Some(active));
        }
        pub fn resume_saved_state(&mut self) {
            self.resumed += 1;
        }
        pub fn request_open(&mut self) {
            self.opened += 1;
        }
    }
}

struct State {
    session_route: SessionRouteState,
    delivery: DeliveryState,
    presentation: PresentationState,
    cancellations: usize,
}
struct SessionRouteState {
    mapping_index: Option<i32>,
    fighter_kind: Option<i32>,
}
struct DeliveryState {
    raw_tick: i64,
    raw_buttons: u32,
    raw_seen: Option<Instant>,
    request_seen: Option<Instant>,
    raw_connected: bool,
}
struct PresentationState {
    settings_menu: Option<settings_menu::SettingsMenu>,
    menu_battle_active: bool,
    menu_fighter_kind: Option<i32>,
}

impl State {
    const fn new() -> Self {
        Self {
            session_route: SessionRouteState {
                mapping_index: None,
                fighter_kind: None,
            },
            delivery: DeliveryState {
                raw_tick: 0,
                raw_buttons: 0,
                raw_seen: None,
                request_seen: None,
                raw_connected: false,
            },
            presentation: PresentationState {
                settings_menu: None,
                menu_battle_active: true,
                menu_fighter_kind: Some(6),
            },
            cancellations: 0,
        }
    }
    fn publish_reader_route(&mut self, _: i32, _: SessionTicket, _: u32, _: i32, _: Instant) -> bool {
        panic!("standalone fallback must not publish a combat route")
    }
    fn cancel(&mut self) {
        self.cancellations += 1;
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());

#[path = "../../kirby_assist/src/live/training.rs"]
mod training;

fn reset() {
    CONFIG.get_or_init(|| Box::new(Config::default()));
    TRAINING_MODE.store(true, Ordering::Relaxed);
    RUNTIME_ENABLED.store(true, Ordering::Relaxed);
    TRAINING_MODAL_HANDOFF.store(false, Ordering::Relaxed);
    TRAINING_PASSTHROUGH.store(false, Ordering::Relaxed);
    *STATE.lock().unwrap() = State::new();
}

#[test]
fn visible_menu_owns_navigation_until_plus_or_a_training_handoff() {
    use kirby_assist_core::shared::native_input::*;
    let _guard = SERIAL.lock().unwrap();
    reset();
    STATE.lock().unwrap().presentation.settings_menu = Some(settings_menu::SettingsMenu {
        visible: true, ..Default::default()
    });
    for key in [MAPPER_ZL, MAPPER_ZR, kirby_assist_core::settings_menu::MENU_STICK_CLICK] {
        let held = MAPPER_L | key | MAPPER_DPAD_DOWN;
        assert!(training::menu_owns_navigation(held));
        assert!(!training::enter_passthrough(ButtonTrace { held, pressed: key, previous: held & !key,
            released: 0 }, 0, ControlLayout::Default));
        assert!(!training::menu_owns_navigation(held | MAPPER_PLUS));
        assert!(!training::menu_owns_navigation(held & !MAPPER_L));
    }
    TRAINING_MODAL_HANDOFF.store(true, Ordering::Relaxed);
    assert!(!training::menu_owns_navigation(MAPPER_L | MAPPER_ZL));
    reset();
}

#[test]
fn fallback_hands_off_first_training_shortcut_without_a_fighter_or_report_mutation() {
    use kirby_assist_core::shared::native_input::*;
    let _guard = SERIAL.lock().unwrap();
    for shortcut in [MAPPER_ZL | MAPPER_DPAD_UP, MAPPER_PLUS | MAPPER_DPAD_DOWN] {
        reset();
        let mut native = controller::Controller {
            connected: 1,
            current_buttons: shortcut | MAPPER_A | MAPPER_L,
            previous_buttons: MAPPER_A,
            just_down: shortcut | MAPPER_L,
            just_release: MAPPER_B,
            left_stick_x: 0.4,
            left_stick_y: -0.8,
            right_stick_x: -0.3,
            right_stick_y: 0.7,
            left_trigger: 0.65,
            right_trigger: 0.9,
            autorepeat: [11, 22, 33],
            ..Default::default()
        };
        let physical = unsafe { trace(&native) };
        assert!(unsafe { live::mapper::standalone(std::ptr::addr_of_mut!(native).cast(), 0) }.is_none());
        assert!(TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
        assert_eq!(unsafe { trace(&native) }, physical);
        assert_eq!([native.left_stick_x, native.left_stick_y, native.right_stick_x, native.right_stick_y], [0.4, -0.8, -0.3, 0.7]);
        assert_eq!([native.left_trigger, native.right_trigger], [0.65, 0.9]);
        assert_eq!(native.autorepeat, [11, 22, 33]);
        {
            let state = STATE.lock().unwrap();
            assert_eq!(state.cancellations, 1);
            let menu = state.presentation.settings_menu.as_ref().unwrap();
            assert_eq!(menu.inputs, 0, "first shortcut must never reach menu input");
            assert_eq!(menu.observations[0].0, physical.held);
        }
        native.current_buttons = 0;
        native.just_down = 0;
        let modal = TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed);
        if modal {
            assert!(unsafe { live::mapper::standalone(std::ptr::addr_of_mut!(native).cast(), 0) }.is_none());
            assert_eq!(STATE.lock().unwrap().presentation.settings_menu.as_ref().unwrap().inputs, 0);
            native.current_buttons = MAPPER_MINUS;
            native.just_down = MAPPER_MINUS;
        }
        let released = unsafe { trace(&native) };
        if let Some(saved) = unsafe { live::mapper::standalone(std::ptr::addr_of_mut!(native).cast(), 0) } {
            unsafe { saved.restore() };
        }
        assert_eq!(unsafe { trace(&native) }, released);
        assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
        let state = STATE.lock().unwrap();
        let menu = state.presentation.settings_menu.as_ref().unwrap();
        assert_eq!((menu.resumed, menu.opened), if modal { (0, 1) } else { (1, 0) });
        assert_eq!(menu.inputs, 1);
    }
}

#[test]
fn watching_without_a_local_battle_never_reserves_menu_buttons() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    TRAINING_MODE.store(false, Ordering::Relaxed);
    STATE.lock().unwrap().presentation.menu_battle_active = false;
    let mut pad = controller::Controller { connected: 1, ..Default::default() };
    for buttons in [0, MAPPER_MINUS, 0, MAPPER_PLUS | DPAD_UP].into_iter().cycle().take(600) {
        pad.current_buttons = buttons;
        assert!(unsafe { live::mapper::standalone(std::ptr::addr_of_mut!(pad).cast(), 0) }.is_none());
        assert_eq!(pad.current_buttons, buttons);
    }
    let state = STATE.lock().unwrap();
    let menu = state.presentation.settings_menu.as_ref().unwrap();
    assert_eq!(menu.inputs, 600);
    assert_eq!(menu.displayed.get(), Some(false));
}

#[test]
fn retained_battle_menu_never_consumes_a_spectators_inputs() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    TRAINING_MODE.store(false, Ordering::Relaxed);
    let mut pad = controller::Controller { connected: 1, left_trigger: 0.75, ..Default::default() };
    for buttons in [MAPPER_MINUS, MAPPER_ZL | DPAD_UP, 0] {
        pad.previous_buttons = pad.current_buttons;
        pad.current_buttons = buttons;
        pad.just_down = buttons & !pad.previous_buttons;
        pad.just_release = pad.previous_buttons & !buttons;
        let before = unsafe { trace(&pad) };
        assert!(unsafe { live::mapper::standalone(std::ptr::addr_of_mut!(pad).cast(), 0) }.is_none());
        assert_eq!(unsafe { trace(&pad) }, before);
        assert_eq!(pad.left_trigger, 0.75);
    }
    let state = STATE.lock().unwrap();
    let menu = state.presentation.settings_menu.as_ref().unwrap();
    assert_eq!(menu.inputs, 3);
    assert_eq!(menu.displayed.get(), Some(true));
}

#[test]
fn fallback_outside_training_does_not_treat_save_load_as_a_handoff() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    TRAINING_MODE.store(false, Ordering::Relaxed);
    let mut native = controller::Controller {
        connected: 1,
        current_buttons: MAPPER_ZL | DPAD_UP,
        just_down: MAPPER_ZL | DPAD_UP,
        ..Default::default()
    };
    let physical = unsafe { trace(&native) };
    if let Some(saved) = unsafe { live::mapper::standalone(std::ptr::addr_of_mut!(native).cast(), 0) } {
        unsafe { saved.restore() };
    }
    assert_eq!(unsafe { trace(&native) }, physical);
    assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
    assert!(!TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
    let state = STATE.lock().unwrap();
    assert_eq!(state.cancellations, 0);
    let menu = state.presentation.settings_menu.as_ref().unwrap();
    assert_eq!(menu.inputs, 1);
    assert!(menu.observations.is_empty());
}

#[test]
fn fallback_rejects_other_or_disconnected_pads_without_clearing_training_handoff() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    TRAINING_PASSTHROUGH.store(true, Ordering::Relaxed);
    let mut native = controller::Controller {
        current_buttons: MAPPER_PLUS,
        just_down: MAPPER_PLUS,
        ..Default::default()
    };
    for (npad, connected, index) in [(0, 0, 0), (1, 1, 1), (0, 1, -1)] {
        native.npad = npad;
        native.connected = connected;
        assert!(unsafe { live::mapper::standalone(std::ptr::addr_of_mut!(native).cast(), index) }.is_none());
        assert!(TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
        assert!(STATE.lock().unwrap().presentation.settings_menu.is_none());
    }
}

#[test]
fn contended_handoff_defers_cancellation_and_resume_without_waiting() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    let state = STATE.lock().unwrap();
    let held = MAPPER_ZL | DPAD_UP;
    assert!(training::enter_passthrough(
        ButtonTrace { held, pressed: held, ..Default::default() },
        2,
        ControlLayout::Default,
    ));
    training::finish_passthrough(true);
    assert!(TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
    assert_eq!(state.cancellations, 0);
    drop(state);
    training::finish_passthrough(true);
    assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
    let state = STATE.lock().unwrap();
    assert_eq!(state.cancellations, 1);
    assert_eq!(state.presentation.settings_menu.as_ref().unwrap().resumed, 1);
}

#[test]
fn ordinary_inputs_do_not_start_or_mutate_a_handoff() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    assert!(!training::enter_passthrough(
        ButtonTrace::default(),
        2,
        ControlLayout::Default
    ));
    let state = STATE.lock().unwrap();
    assert!(state.presentation.settings_menu.is_none());
    assert_eq!(state.cancellations, 0);
    assert_eq!(state.delivery.raw_tick, 0);
    assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
}

#[test]
fn momentary_handoff_cancels_once_refreshes_route_and_resumes_saved_menu() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    let held = MAPPER_ZL | DPAD_UP;
    let physical = ButtonTrace {
        held,
        pressed: held,
        ..Default::default()
    };
    for _ in 0..2 {
        assert!(training::enter_passthrough(
            physical,
            2,
            ControlLayout::Default
        ));
    }
    {
        let state = STATE.lock().unwrap();
        let menu = state.presentation.settings_menu.as_ref().unwrap();
        assert_eq!(state.cancellations, 1);
        assert_eq!(state.delivery.raw_tick, 2);
        assert_eq!(state.session_route.mapping_index, Some(2));
        assert_eq!(state.delivery.raw_buttons, held);
        assert!(state.delivery.raw_connected);
        assert!(state.delivery.raw_seen.is_some());
        assert_eq!(state.delivery.request_seen, state.delivery.raw_seen);
        assert_eq!(menu.observations.len(), 2);
        assert_eq!(menu.observations[0].0, held);
        assert_eq!(menu.displayed.get(), Some(true));
    }
    assert!(!TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
    training::finish_passthrough(true);
    training::finish_passthrough(true);
    let state = STATE.lock().unwrap();
    let menu = state.presentation.settings_menu.as_ref().unwrap();
    assert_eq!((menu.resumed, menu.opened), (1, 0));
    assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
}

#[test]
fn modal_handoff_hides_menu_until_minus_then_reopens_it() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    let plus = ButtonTrace {
        held: MAPPER_PLUS,
        pressed: MAPPER_PLUS,
        ..Default::default()
    };
    assert!(training::enter_passthrough(plus, 0, ControlLayout::Default));
    assert!(TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
    assert!(training::enter_passthrough(
        ButtonTrace::default(),
        0,
        ControlLayout::Default
    ));
    let minus = ButtonTrace {
        held: MAPPER_MINUS,
        pressed: MAPPER_MINUS,
        ..Default::default()
    };
    assert!(!training::enter_passthrough(
        minus,
        0,
        ControlLayout::Default
    ));
    assert_eq!(
        STATE
            .lock()
            .unwrap()
            .presentation.settings_menu
            .as_ref()
            .unwrap()
            .displayed
            .get(),
        Some(false)
    );
    training::finish_passthrough(true);
    let state = STATE.lock().unwrap();
    let menu = state.presentation.settings_menu.as_ref().unwrap();
    assert_eq!((menu.resumed, menu.opened), (0, 1));
    assert!(!TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
}

#[test]
fn leaving_training_clears_handoff_without_resuming_or_opening_menu() {
    let _guard = SERIAL.lock().unwrap();
    reset();
    assert!(training::enter_passthrough(
        ButtonTrace {
            held: MAPPER_PLUS,
            ..Default::default()
        },
        0,
        ControlLayout::Default
    ));
    training::finish_passthrough(false);
    let state = STATE.lock().unwrap();
    let menu = state.presentation.settings_menu.as_ref().unwrap();
    assert_eq!((menu.resumed, menu.opened), (0, 0));
    assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
    assert!(!TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed));
}

#[test]
fn training_plus_closes_on_second_press_and_resumes_without_minus_or_reset() {
    use kirby_assist_core::shared::native_input::*;
    let _guard = SERIAL.lock().unwrap();
    reset();
    let poll = |held, pressed| training::enter_passthrough(
        ButtonTrace { held, pressed, ..Default::default() }, 0, ControlLayout::Default,
    );
    for _ in 0..2 {
        assert!(poll(MAPPER_PLUS, MAPPER_PLUS));
        assert!(poll(MAPPER_PLUS, MAPPER_PLUS)); // duplicate mapper callback
        assert!(poll(0, 0));
        assert!(poll(MAPPER_DPAD_DOWN, MAPPER_DPAD_DOWN));
        assert!(poll(0, 0));
        assert!(poll(MAPPER_PLUS, MAPPER_PLUS));
        assert!(poll(MAPPER_PLUS, 0));
        assert!(!poll(0, 0));
        training::finish_passthrough(true);
        assert!(!TRAINING_PASSTHROUGH.load(Ordering::Relaxed));
    }
    let state = STATE.lock().unwrap();
    let menu = state.presentation.settings_menu.as_ref().unwrap();
    assert_eq!((menu.resumed, menu.opened), (2, 0));
    drop(state);
    let recording = MAPPER_ZR | MAPPER_DPAD_UP;
    assert!(poll(recording, recording));
    assert!(poll(0, 0));
    assert!(poll(MAPPER_PLUS, MAPPER_PLUS));
    assert!(poll(0, 0));
    assert!(!poll(MAPPER_MINUS, MAPPER_MINUS));
    training::finish_passthrough(true);
}
