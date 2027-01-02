//! Compile and exercise production snapshot evaluation without native readers.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::live_input::{LiveConfig as Config, RawAutoControls};
use kirby_assist_core::manual_controls::{
    DashPivotAssist, ManualContext, ManualOverlay, TurboState,
};
use kirby_assist_core::assistance::ledge_trap::LedgeTrap;
use kirby_assist_core::assistance::ledge_trump::LedgeTrump;
use kirby_assist_core::runtime::session::{MatchSession, SessionTicket, SESSION_OBSERVATION_GAP};
use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Owner};
use kirby_assist_core::shared::observations::gameplay::{
    ControllerOutput, GameplayContext, NativeFighterPose,
};
use kirby_assist_core::assistance::survival::combat_assist::{SdiContext, SdiState};
use kirby_assist_core::assistance::survival::tech_input::{TechInput, TechOutput};
use kirby_assist_core::shared::timing::AnimationClock;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, OnceLock,
};
use std::time::{Duration, Instant};
const CONTROLLER_SAMPLE_LIFETIME: Duration = Duration::from_millis(250);
static RUNTIME_ENABLED: AtomicBool = AtomicBool::new(true);
static MASTER_IN_MATCH: AtomicBool = AtomicBool::new(false);
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<kirby_assist_core::sequence_config::SequenceLibrary>> =
    OnceLock::new();
static STATE: Mutex<State> = Mutex::new(State::new());
fn settings_for_fighter(_: Option<i32>, base: AssistSettings) -> AssistSettings {
    base
}
macro_rules! owned_menu_tests {
    (adapter; $(#[$meta:meta])* mod save_completion_tests;) => {
        impl SettingsMenu {
            pub(crate) fn enable_replay_shield(&mut self) { self.current_mut().unwrap().auto_shield = true; }
            pub(crate) fn load_replay_bindings(&mut self, kind: i32, text: &str) {
                let catalog = kirby_assist_core::sequence_config::Catalog::parse_toml(text).unwrap();
                let options = &PROFILES.get().unwrap().profile(kind).unwrap().menu_options;
                self.current_mut().unwrap().load_saved_recipes(options, &catalog, kind);
            }
        }
    };
    ($scope:ident; $($items:item)*) => {};
}
#[path = "../../kirby_assist/src/live/settings_menu.rs"]
mod settings_menu;
#[path = "../../kirby_assist/src/live/state.rs"]
mod state;
use state::State;
use kirby_assist_core::fighters::kirby as kirby_followups;
mod damage {
    pub(crate) type GeometryCache = (
        u32,
        u64,
        Option<kirby_assist_core::assistance::survival::auto_di::BlastZone>,
    );
}
use kirby_assist_core::bridge::tech_types as tech;
#[path = "../../kirby_assist/src/live/evaluate/snapshot.rs"]
mod captured_policy;
use captured_policy::*;
use kirby_assist_core::bridge::api;
use kirby_assist_core::shared::observations::observation::SnapshotId;

const BASELINE: SnapshotId = SnapshotId { generation: 1, update: 1, local: 7 };

#[path = "../../kirby_assist/src/live/evaluate/decisions.rs"]
mod decisions;

fn snapshot(config: &Config) -> decisions::BattleSnapshot<'_> {
    let object_id = 7;
    decisions::BattleSnapshot {
        counter: None,
        provenance: decisions::SnapshotProvenance {
            id: BASELINE,
            native_tick: None,
            baseline_captured: Instant::now(), completed: Instant::now(),
            input_tick: 5, observation_sequence: 11,
        },
        config,
        object_id,
        fighter_kind: 6,
        policy: ObservationPolicySnapshot::default(),
        flags: AutomaticFlags {
            capture_link: false,
            scope: Default::default(),
            trip_kirby: false,
            trip_watch: false,
            fallback_grab_range: 10.,
        },
        own: NativeObservationBasics {
            native: NativeFighterPose {
                motion_kind: 1,
                motion_frame: 4.,
                motion_rate: 1.,
                ..Default::default()
            },
            ..Default::default()
        },
        tech_obs: TechObservation {
            clatter_remaining: 0.,
            native_guard: false,
            reaction_remaining: None,
            auto_tech_enabled: false,
            assessment: tech::TechAssessment {
                status: 0,
                situation: 0,
                contact_in: None,
                remaining_stop: 0,

            },
            clatter: false,
            tech: false,
        },
        known_statuses: [None; 16],
        grab_clock_opponent: None,
        guard_clock: None,
        facts: CapturedFacts {
            rule_observation: None,
            simple_readiness: [false; 3],
            ledge: LedgeFacts {
                observation: None,
                guard_ready: false,
                guard_threat: false,
                guard_assessment: kirby_assist_core::assistance::autopilot_guard::IncomingAssessment::Clear,
                guard_context: None,
            },
            combat: CombatFacts {
                strikes: [None; 8],
                targets: Default::default(),
                facing: 1.,
                recovery_frames: None,
                hit_now: None,
                outward: 0.,
            },
            posture: PostureFacts {
                target: Some(-1.),
                floor_safe: true,
            },
            manual_context: ManualContext {
                status: 0,
                situation: 0,
                motion: 1,
                frame: 4.,
                rate: 1.,
                stopped: false,
                facing: 1.,
            },
            combo_velocity_y: 0.,
            dodge_response_ready: false,
            spot_observation: None,
            damage: DamageFacts {
                sdi_context: SdiContext {
                    object: object_id,
                    damage_stop: false,
                    damage_percent: 25.,
                    remaining: 0,
                    input_delay: 0.,
                    outward: -1.,
                },
                di_context: None,
                geometry: None,
                safety: None,
                trajectory: None,
            },
            oos_context: None,
            spacing_observation: None,
        },
    }
}

fn ready_state() -> (State, ObservationPublication) {
    let mut state = State::new();
    let ticket = state.update_match(true).unwrap();
    state.session_route.mapping_index = Some(0);
    state.session_route.associated_object = Some(7);
    state.session_route.fighter_kind = Some(6);
    state.session_route.observation_sequence = 11;
    state.delivery.raw_tick = 5;
    state.delivery.raw_connected = true;
    state.delivery.raw_seen = Some(Instant::now());
    state.presentation.settings_menu = Some(settings_menu::SettingsMenu::default());
    (
        state,
        ObservationPublication {
            snapshot: BASELINE,
            session_ticket: ticket,
            index: 0,
            tick: 5,
        },
    )
}

#[test]
fn ledge_option_preempts_ordinary_owner_but_not_grab_receipt_or_survival() {
    use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    use kirby_assist_core::shared::observations::gameplay::Opponent;
    use kirby_assist_core::fighters::native_states::status;
    let mut config = Config::default();
    config.assist.enabled = true;
    config.assist.sequence_overrides[PresetSlot::Neutral as usize] = Some(
        Catalog::parse("[kirby.neutral.test]\nstart_delay=0\nactions=a:3").unwrap().entries()[0].sequence,
    );
    for (owner, receipt) in [(Owner::AutoReact, false), (Owner::Safety, false), (Owner::AutoReact, true),
        (Owner::Spacing, false), (Owner::Spacing, true)] {
        let (mut state, publication) = ready_state();
        if receipt {
            state.combat.grab_handoff.mapped(5, Some(owner), true, true, true);
        }
        state.combat.ledge_active = owner != Owner::Spacing;
        state.delivery.action_owner.select(true, &[Intent { owner, present: true, committed: true }]);
        let mut captured = snapshot(&config);
        captured.policy.spacing_held = owner == Owner::Spacing;
        captured.facts.ledge.observation = Some((GameplayContext {
            gameplay: true, held: true, can_act: true, can_control: true,
            facing: 1., motion_kind: 1, motion_rate: 1., ..Default::default()
        }, Some(Opponent { id: 8, status: status::CLIFF_CLIMB,
            previous_status: status::CLIFF_WAIT, ..Default::default() }), None));
        decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
        assert_eq!(state.combat.ledge.policy().is_some_and(LedgeTrap::file_timeline_active),
            owner != Owner::Safety && owner != Owner::Spacing && !receipt);
    }
}

#[test]
fn mash_hitstop_preserves_cadence_even_when_clatter_is_temporarily_unknown() {
    let mut config = Config::default();
    config.controls.auto_mash = true;
    let (mut state, mut publication) = ready_state();
    state.presentation.settings_menu = None;
    let mut captured = snapshot(&config);
    let mut sample = |state: &mut State, captured: &mut decisions::BattleSnapshot<'_>| {
        publication.tick += 1;
        publication.snapshot.update += 1;
        state.delivery.raw_tick = publication.tick;
        captured.provenance.input_tick = publication.tick;
        captured.provenance.id = publication.snapshot;
        decisions::evaluate(state, *captured, &publication, 11, Instant::now());
    };
    captured.tech_obs.clatter = true;
    captured.tech_obs.clatter_remaining = 30.;
    sample(&mut state, &mut captured);
    let first = state.delivery.policy.as_ref().unwrap().mash_stick().unwrap();
    captured.own.native.stopped = true;
    captured.tech_obs.clatter = false;
    captured.tech_obs.clatter_remaining = f32::NAN;
    sample(&mut state, &mut captured);
    assert_eq!(state.delivery.policy.as_ref().unwrap().mash_stick(), None);
    captured.own.native.stopped = false;
    captured.own.native.motion_frame += 1.;
    captured.tech_obs.clatter = true;
    captured.tech_obs.clatter_remaining = 29.;
    sample(&mut state, &mut captured);
    assert_ne!(state.delivery.policy.as_ref().unwrap().mash_stick().unwrap(), first);
    captured.tech_obs.clatter = false;
    sample(&mut state, &mut captured);
    assert_eq!(state.delivery.policy.as_ref().unwrap().mash_stick(), None);
}

fn hold_spacing(state: &mut State, config: &Config) {
    hold_spacing_with_rules(state, config, "");
}

fn hold_spacing_with_rules(state: &mut State, config: &Config, rules: &str) {
    use kirby_assist_core::shared::native_input::{MAPPER_DPAD_UP, MAPPER_L};
    PROFILES.get_or_init(FighterProfiles::default);
    let menu = state.presentation.settings_menu.as_mut().unwrap();
    menu.input(settings_menu::MenuInput {
        available: true,
        gameplay: true,
        fighter_kind: Some(6),
        layout: config.control_layout,
        base: config.assist,
        training: true,
        ..Default::default()
    });
    menu.load_replay_bindings(6, &format!("[kirby.dpad_up.spacing]\nbuiltin='l_mode_swap'\ndefault=true\n{rules}"));
    for buttons in [0, MAPPER_DPAD_UP, 0, MAPPER_L] {
        menu.input(settings_menu::MenuInput {
            available: true,
            gameplay: true,
            fighter_kind: Some(6),
            buttons,
            physical: buttons,
            layout: config.control_layout,
            base: config.assist,
            training: true,
            ..Default::default()
        });
    }
    assert!(menu.auto_spacing_held());
}

#[test]
fn spacing_observation_demand_yields_to_committed_response_then_resumes() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    let config = Config::default();
    let (mut state, _) = ready_state();
    hold_spacing(&mut state, &config);
    assert!(captured_policy::observation_needs(&state, &config).observe_spacing);
    let response = Intent::committed(Owner::AutoReact, true);
    for _ in 0..3 {
        assert_eq!(state.delivery.action_owner.select(true, &[response]), Some(Owner::AutoReact));
        assert!(!captured_policy::observation_needs(&state, &config).observe_spacing);
        assert!(state.delivery.action_owner.allows(Owner::Safety));
    }
    state.delivery.action_owner.release(Owner::AutoReact);
    assert!(captured_policy::observation_needs(&state, &config).observe_spacing);
}

#[path = "support/spacing_bodies.rs"]
mod spacing_bodies;

#[test]
fn spacing_observation_gap_preserves_delivered_attack_and_release_history() {
    use kirby_assist_core::shared::native_input::MAPPED_ATTACK;
    use kirby_assist_core::shared::observations::gameplay::Opponent;
    let config = Config::default();
    let (mut state, mut publication) = ready_state();
    hold_spacing(&mut state, &config);
    state.delivery.action_owner.observe_manual(0, [0.; 4]);
    let mut captured = snapshot(&config);
    captured.fighter_kind = kirby_assist_core::fighters::fighter_kinds::LUCINA;
    captured.policy.spacing_held = true;
    captured.policy.spacing_allowed = state.spacing_allowed();
    let spacing = captured.policy.analysis_settings.auto_spacing(captured.fighter_kind);
    let context = GameplayContext { gameplay: true, held: true, can_air_attack: true,
        can_control: true, facing: 1., situation: 2,
        air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.08, 2.),
        status: kirby_assist_core::fighters::native_states::status::FALL,
        ..Default::default() };
    let target = Opponent {
        id: 8, position: [10., 0.], vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(60.), attack_active: Some(false), ..Default::default()
    };
    let context = spacing_bodies::measured(context, target);
    captured.facts.spacing_observation = Some((spacing, context, Some(target)));
    decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
    assert!(state.combat.spacing.output().attack);
    state.combat.spacing.acknowledge(5, MAPPED_ATTACK);
    // A temporarily missing observation must clear proposals, not delivered history.
    captured.facts.spacing_observation = None;
    state.delivery.evaluated_tick = None;
    state.delivery.raw_tick = 6;
    publication.tick = 6;
    captured.provenance.input_tick = 6;
    publication.snapshot.update += 1;
    captured.provenance.id = publication.snapshot;
    decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
    assert_eq!(state.combat.spacing.output(), Default::default());
    state.survival.oos.clear_output();
    state.delivery.evaluated_tick = None;
    state.delivery.raw_tick = 7;
    publication.tick = 7;
    captured.provenance.input_tick = 7;
    publication.snapshot.update += 1;
    captured.provenance.id = publication.snapshot;
    captured.facts.spacing_observation = Some((spacing, context, Some(target)));
    decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
    assert!(!state.combat.spacing.output().attack);
    assert_eq!(state.combat.spacing.output().controller.stick, Some([0.; 2]));
}

#[test]
fn provenance_rejects_aged_future_or_mismatched_capture_before_policy_work() {
    let config = Config::default();
    for case in 0..6 {
        let (mut state, publication) = ready_state();
        let mut captured = snapshot(&config);
        match case {
            0 => captured.provenance.baseline_captured = Instant::now() - Duration::from_millis(36),
            1 => captured.provenance.completed = Instant::now() + Duration::from_secs(1),
            2 => captured.provenance.input_tick += 1,
            3 => captured.provenance.observation_sequence += 1,
            4 => captured.provenance.id.update += 1,
            _ => captured.provenance.id.generation += 1,
        }
        assert_eq!(decisions::evaluate(&mut state, captured, &publication, 11, Instant::now()),
            Some(kirby_assist_core::shared::reliability::Rejection::Stale));
        assert!(state.delivery.evaluated_tick.is_none());
        assert!(state.delivery.request_seen.is_none());
    }
}

#[test]
fn playback_keeps_priority_observations_live_without_bypassing_capture_or_hitstop() {
    use kirby_assist_core::fighters::native_states::{status, situation::GROUND};
    let config = Config::default();
    for mode in 0..3 {
        let mut step = snapshot(&config);
        let policy = &mut step.policy;
        policy.automatic_suspended = true;
        policy.rules_on = mode == 0;
        policy.grab_dodge_enabled = mode == 1;
        policy.oos_enabled = mode == 2;
        policy.automatic_limits[1] = Some((12., 8.));
        for (linked, stopped) in [(false, false), (true, false), (false, true)] {
            let own = &mut step.own;
            own.native.status = status::GUARD;
            own.native.situation = GROUND;
            own.native.stopped = stopped;
            let base = api::Baseline {
                status: own.native.status, situation: GROUND, stopped: stopped.into(),
                capture_link: linked.into(), scale: 1., kind: 6, ..Default::default()
            };
            let flags = captured_policy::derive_automatic_flags(&base, policy);
            assert_eq!(flags.scope.acquire, !linked && !stopped, "mode {mode}");
            assert!(!flags.trip_kirby);
        }
    }
}

#[test]
fn simultaneous_grab_exit_and_native_dodge_preserve_only_the_delivered_punish() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::assistance::spot_dodge::{Context, Target};
    let config = Config::default();
    for delivered in [false, true] {
        let (mut state, _) = ready_state();
        let mut step = snapshot(&config);
        step.policy.grab_dodge_enabled = true;
        step.policy.dodge_lookahead = 6.;
        let own = Context { object: 7, status: status::GUARD, situation: 0, motion: 1,
            frame: 4., rate: 0., stopped: false, can_spot_dodge: true,
            position: [0.; 2], velocity: [0.; 2] };
        let mut targets = kirby_assist_core::assistance::spot_dodge::GrabTargets::default();
        targets[0] = Some(Target { id: 2, status: status::CATCH, motion: 2,
            frame: 5., rate: 1., position: [8., 0.], velocity: [0.; 2], facing: -1.,
            forecast: kirby_assist_core::assistance::spot_dodge::GrabForecast::Contact(1.), first: 6, last: 7 });
        step.facts.spot_observation = Some((own, targets));
        decisions::sample_spot_dodge(&mut state, &step);
        let dodge = state.survival.spot_dodge.policy_mut().unwrap();
        assert_eq!(dodge.target(), Some(2));
        if delivered { dodge.mapped_dodge(1, 2); }
        step.own.native.status = status::ESCAPE;
        step.known_statuses[0] = Some((2, status::WAIT));
        step.facts.spot_observation = Some((Context {
            status: status::ESCAPE, can_spot_dodge: false, rate: 1., ..own
        }, Default::default()));
        decisions::observe_known_statuses(&mut state, &step);
        decisions::sample_spot_dodge(&mut state, &step);
        let dodge = state.survival.spot_dodge.policy().unwrap();
        assert_eq!(dodge.punish_pending(), delivered);
        assert_eq!(dodge.follow_target(), delivered.then_some(2));
    }
}

#[test]
fn incoming_grab_request_preempts_ordinary_work_but_respects_tech_and_retains_hitstop() {
    use kirby_assist_core::assistance::spot_dodge::{Context, Target};
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config::default();
    for blocked in 0..5 {
        let (mut state, mut publication) = ready_state();
        let mut captured = snapshot(&config);
        captured.policy.grab_dodge_enabled = true;
        captured.policy.dodge_lookahead = 6.;
        captured.tech_obs.tech = blocked == 1;
        let own = Context {
            object: 7, status: 0, situation: 0, motion: 1, frame: 4., rate: 1.,
            stopped: false, can_spot_dodge: true, position: [0.; 2], velocity: [0.; 2],
        };
        let mut targets = kirby_assist_core::assistance::spot_dodge::GrabTargets::default();
        targets[0] = Some(Target {
            id: 2, status: kirby_assist_core::fighters::native_states::CATCH,
            motion: 2, frame: 2., rate: 1., position: [10., 0.], velocity: [0.; 2],
            facing: -1., forecast: kirby_assist_core::assistance::spot_dodge::GrabForecast::Contact(1.), first: 6, last: 7,
        });
        captured.facts.spot_observation = Some((own, targets));
        if blocked == 3 {
            captured.policy.spacing_held = true;
            state.delivery.action_owner.set_l_mode_hold(Some(Owner::Spacing));
            state.delivery.action_owner.select(true, &[Intent {
                owner: Owner::Spacing, present: true, committed: true,
            }]);
        }
        if blocked == 4 {
            captured.policy.automatic_suspended = true;
            state.delivery.action_owner.select(true, &[Intent {
                owner: Owner::Ledge, present: true, committed: true,
            }]);
        }
        if blocked == 2 {
            state.delivery.action_owner.select(true, &[Intent {
                owner: Owner::OptionRead, present: true, committed: true,
            }]);
        }
        decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
        assert_eq!(state.survival.spot_dodge.output().requested, if blocked != 1 { MAPPER_ZR } else { 0 });
        if blocked == 0 {
            captured.facts.spot_observation = Some((Context { stopped: true, can_spot_dodge: false, ..own }, targets));
            state.delivery.raw_tick += 1;
            publication.tick = state.delivery.raw_tick;
            captured.provenance.input_tick = publication.tick;
            publication.snapshot.update += 1;
            captured.provenance.id = publication.snapshot;
            decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
            assert_eq!(state.survival.spot_dodge.output().requested, 0);
            assert_eq!(state.survival.spot_dodge.policy().unwrap().target(), Some(2));
        }
    }
}

#[test]
fn observation_setup_reserves_only_a_current_human_poll() {
    use kirby_assist_core::shared::reliability::Rejection;
    let (mut state, _) = ready_state();
    let setup = |state: &mut State| resolve_observation_setup(state, 0, BASELINE, 6, 0, Config::default());
    assert!(matches!(setup(&mut state), Err(Rejection::SessionChanged)));
    assert_eq!(state.session_route.observation_sequence, 11);
    state.session_route.human_routes[0] = Some((7, Instant::now()));
    let (_, publication, _, _) = setup(&mut state).unwrap();
    assert!(publication.accepts_at(&state, 12));
    assert!(!publication.accepts_at(&state, 11));
    state.delivery.evaluated_tick = Some(5);
    state.session_route.observed_object = Some(7);
    assert!(matches!(setup(&mut state), Err(Rejection::DuplicateObservation)));
    assert_eq!(state.session_route.observation_sequence, 12);
}

#[test]
fn copied_snapshot_publishes_once_and_replays_identically_in_another_state() {
    let config = Config::default();
    let snapshot = snapshot(&config);
    let (mut state, publication) = ready_state();
    decisions::evaluate(&mut state, snapshot, &publication, 11, Instant::now());
    assert_eq!(state.delivery.evaluated_tick, Some(5));
    assert_eq!(state.session_route.observed_object, Some(7));
    assert_eq!(
        state.survival.sdi_context,
        Some(snapshot.facts.damage.sdi_context)
    );
    assert_eq!(state.combat.posture_target, Some(-1.));
    assert!(state.combat.posture_floor_safe);
    assert_eq!(state.combat.manual_context.unwrap().frame, 4.);
    let seen = state.delivery.request_seen.unwrap();
    state.combat.posture_target = Some(99.);
    assert_eq!(decisions::evaluate(&mut state, snapshot, &publication, 11, Instant::now()),
        Some(kirby_assist_core::shared::reliability::Rejection::DuplicateObservation));
    assert_eq!(
        state.combat.posture_target,
        Some(99.),
        "same input tick must not advance policies twice"
    );
    assert_eq!(state.delivery.request_seen, Some(seen));
    let (mut replay, fence) = ready_state();
    decisions::evaluate(&mut replay, snapshot, &fence, 11, Instant::now());
    assert_eq!(replay.survival.sdi_context, state.survival.sdi_context);
    assert_eq!(replay.delivery.policy_tick, state.delivery.policy_tick);
    assert_eq!(replay.combat.posture_target, Some(-1.));
}

fn enable_auto_shield(state: &mut State, config: &Config) {
    use kirby_assist_core::assistance::ledge_trap::DPAD_DOWN;
    use kirby_assist_core::manual_controls::DPAD_RIGHT;
    use kirby_assist_core::shared::native_input::{MAPPER_L, MAPPER_MINUS, MAPPER_ZR};
    use kirby_assist_core::settings_menu::{MenuSelection, MenuRow};
    let menu = state.presentation.settings_menu.as_mut().unwrap();
    let mut sample = |buttons| {
        menu.input(settings_menu::MenuInput {
            available: true,
            gameplay: true,
            fighter_kind: Some(6),
            buttons,
            physical: buttons,
            layout: config.control_layout,
            base: config.assist,
            training: true,
            ..Default::default()
        });
    };
    sample(MAPPER_MINUS);
    sample(MAPPER_L);
    // L + ZR cycles pages directly. The toolbar no longer has a Pages action.
    for _ in 0..MenuSelection::page_position(2) {
        sample(MAPPER_L | MAPPER_ZR);
        sample(MAPPER_L);
    }
    for row in MenuSelection::ASSIST_ROWS {
        if row == MenuRow::AutoShield {
            sample(MAPPER_L | DPAD_RIGHT);
            break;
        }
        sample(MAPPER_L | DPAD_DOWN);
        sample(MAPPER_L);
    }
    sample(0);
    sample(MAPPER_MINUS);
    sample(0);
    assert!(menu.auto_shield_active());

}

fn guard_state(config: &Config) -> (State, ObservationPublication) {
    let (mut state, publication) = ready_state();
    PROFILES.get_or_init(FighterProfiles::default);
    state
        .presentation
        .settings_menu
        .as_mut()
        .unwrap()
        .input(settings_menu::MenuInput {
            available: true,
            gameplay: true,
            fighter_kind: Some(6),
            layout: config.control_layout,
            base: config.assist,
            ..Default::default()
        });
    enable_auto_shield(&mut state, config);
    state.combat.ledge_active = true;
    (state, publication)
}

fn shield_hit_snapshot(config: &Config) -> decisions::BattleSnapshot<'_> {
    use kirby_assist_core::fighters::native_states::{status, situation::GROUND};
    use kirby_assist_core::shared::observations::gameplay::ObservedOpponent;
    let mut step = snapshot(config);
    step.policy.oos_enabled = true;
    step.policy.self_shielded = true;
    step.own.native.status = status::GUARD_DAMAGE;
    step.tech_obs.assessment.status = status::GUARD_DAMAGE;
    step.flags.fallback_grab_range = 20.;
    // Zero remaining stun can coincide with the first observed damage frame.
    let own = GameplayContext { gameplay: true, held: true, status: status::GUARD,
        situation: GROUND, motion_kind: 1, motion_frame: 4., motion_rate: 1.,
        shield_stun_frames: Some(0), facing: 1., can_grab: true, ..Default::default() };
    let mut targets = [None; 8];
    targets[0] = Some(ObservedOpponent { id: 8, status: status::GUARD, situation: GROUND,
        motion: 2, frame: 1., rate: 1., position: [6., 0.], velocity: [0.; 2],
        air_physics: None, vulnerable_in: Some(0.), actionable_in: Some(120.) });
    step.facts.rule_observation = Some((own, targets, None));
    step.facts.oos_context = Some(kirby_assist_core::assistance::out_of_shield::Context {
        object: 7, kind: 6, status: status::GUARD, motion: 1, frame: 4., rate: 1.,
        stopped: false, grounded: true, position: [0.; 2], facing: 1., shield_ready: true,
        can_grab: true, can_jump: false, can_up_smash: false, can_up_special: false, threatened: false,
    });
    step
}

#[test]
fn held_spacing_allows_a_native_shield_cancel_on_the_first_ready_observation() {
    use kirby_assist_core::shared::native_input::MAPPER_R;
    let mut config = Config::default();
    config.assist = FighterProfiles::default().profile(6).unwrap().apply(config.assist);
    let (mut state, publication) = guard_state(&config);
    state.combat.ledge_active = false;
    hold_spacing(&mut state, &config);
    state.delivery.action_owner.set_l_mode_hold(Some(Owner::Spacing));
    let mut step = shield_hit_snapshot(&config);
    step.policy.spacing_held = true;
    step.policy.spacing_allowed = state.spacing_allowed();
    decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
    assert_ne!(state.survival.oos.output().requested & MAPPER_R, 0);
    assert_eq!(state.combat.spacing.output().controller.requested, 0);
}

#[test]
fn shield_hit_during_button_playback_does_not_start_an_unrelated_grab() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_R};
    let config = Config::default();
    let (mut state, publication) = guard_state(&config);
    state.delivery.action_owner.observe_manual(MAPPER_A, [1., 0., 0., 0.]);
    state.delivery.action_owner.select(true, &[Intent::input_sequence(Owner::Ledge, 1)]);
    let mut step = shield_hit_snapshot(&config);
    step.policy.automatic_suspended = true;
    decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
    assert_eq!(state.survival.oos.output().requested & MAPPER_R, 0);
}

#[test]
fn spacing_never_grabs_a_shield_or_repeats_an_out_of_shield_receipt() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::shared::observations::gameplay::Opponent;
    let config = Config::default();
    let (mut state, mut publication) = guard_state(&config);
    state.combat.ledge_active = false;
    hold_spacing(&mut state, &config);
    state.delivery.action_owner.observe_manual(0, [0.; 4]);
    let mut step = snapshot(&config);
    step.policy.spacing_held = true;
    step.policy.spacing_allowed = state.spacing_allowed();
    let cfg = step.policy.analysis_settings.auto_spacing(6);
    let own = GameplayContext { gameplay: true, can_grab: true, can_control: true,
        facing: 1., situation: situation::GROUND, status: status::WAIT, ..Default::default() };
    let foe = Opponent { id: 8, position: [8., 0.], status: status::GUARD,
        situation: situation::GROUND, vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(0.), attack_active: Some(false), ..Default::default() };
    step.facts.spacing_observation = Some((cfg, own, Some(foe)));
    decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
    assert_eq!(state.combat.spacing.output().controller.requested, 0);
    // A separate out-of-shield grab can still own its delivery receipt.
    for (held, pending) in [(false, false), (true, false), (true, true), (false, true)] {
        if pending && !state.combat.grab_handoff.pending() {
            state.combat.grab_handoff.mapped(publication.tick, Some(Owner::OutOfShield), true, true, true);
        }
        step.policy.spacing_held = held;
        publication.tick += 1;
        state.delivery.raw_tick = publication.tick;
        step.provenance.input_tick = publication.tick;
        publication.snapshot.update += 1;
        step.provenance.id = publication.snapshot;
        decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
        assert_eq!(state.combat.grab_handoff.pending(), pending);
        assert_eq!(state.combat.spacing.output().controller.requested, 0);
        assert_eq!(state.survival.oos.output().requested, 0);
    }
}

#[test]
fn native_interruption_releases_grab_wait_before_policy_admission() {
    use kirby_assist_core::fighters::native_states::situation;
    let config = Config::default();
    for (situation, pending) in [(situation::GROUND, true), (situation::AIR, false)] {
        let (mut state, publication) = ready_state();
        state.combat.grab_handoff.mapped(4, None, false, true, true);
        let mut step = snapshot(&config);
        step.own.native.situation = situation;
        step.facts.manual_context.situation = situation;
        decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
        assert_eq!(state.combat.grab_handoff.pending(), pending);
        assert_eq!(state.delivery.action_owner.allows(Owner::AutoReact), !pending);
    }
}

#[test]
fn pending_grab_expires_in_a_duel_with_no_target_watches() {
    use kirby_assist_core::fighters::native_states::{status, situation::GROUND};
    use kirby_assist_core::shared::observations::gameplay::{MotionTiming, Opponent};

    let config = Config::default();
    let (mut state, mut publication) = ready_state();
    state.combat.grab_handoff.mapped(4, None, false, true, true);
    let mut step = snapshot(&config);
    step.own.native.status = status::GUARD;
    step.own.native.situation = GROUND;
    step.own.native.motion_rate = 0.;
    step.tech_obs.assessment.status = status::GUARD;
    assert!(step.facts.rule_observation.is_none());

    // A watch on another player and a paused grab must both be ignored.
    for frame in 0..=74 {
        state.delivery.raw_tick = 5 + frame;
        state.delivery.raw_seen = Some(Instant::now());
        publication.tick = 5 + frame;
        publication.snapshot.update = BASELINE.update + frame as u64;
        step.provenance.input_tick = publication.tick;
        step.provenance.id = publication.snapshot;
        let opponent = Some(Opponent {
            id: 8,
            status: status::ATTACK,
            motion: Some(MotionTiming {
                kind: 2,
                frame: frame as f32,
                rate: 1.,
                remaining: None,
            }),
            ..Opponent::default()
        });
        step.facts.rule_observation = (frame < 25)
            .then_some((GameplayContext::default(), [None; 8], opponent));
        step.tech_obs.clatter = (25..50).contains(&frame);
        step.grab_clock_opponent = if frame < 25 { None } else { opponent };
        decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
        assert_eq!(state.combat.grab_handoff.pending(), frame < 74, "frame {frame}");
    }
}

#[test]
fn copied_opponent_clock_expires_guard_tail_while_own_guard_pose_is_frozen() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status::ATTACK, GUARD};
    use kirby_assist_core::assistance::autopilot_guard::GuardClock;
    let config = Config {
        ..Config::default()
    };
    let mut snapshot = snapshot(&config);
    snapshot.policy.analysis_settings.0[kirby_assist_core::config::fighter::SHIELD_HOLD] = Some(4.);
    let (mut state, mut publication) = guard_state(&config);
    snapshot.own.native.status = GUARD;
    snapshot.tech_obs.assessment.status = GUARD;
    snapshot.tech_obs.assessment.situation = GROUND;
    snapshot.facts.ledge.guard_context = Some(GameplayContext {
        status: GUARD,
        situation: GROUND,
        motion_kind: 1,
        motion_frame: 4.,
        motion_rate: 1.,
        ..Default::default()
    });
    // Switching to spacing while its optional sample is unavailable must
    // not drop the existing shared shield or start a second hold clock.
    snapshot.policy.spacing_held = true;
    snapshot.facts.ledge.guard_ready = true;
    snapshot.facts.ledge.guard_threat = true;
    snapshot.guard_clock = Some((
        8,
        GuardClock {
            status: ATTACK,
            motion: 2,
            frame: 1.,
            rate: 1.,
            stopped: false,
        },
    ));
    decisions::evaluate(&mut state, snapshot, &publication, 11, Instant::now());
    assert!(state.survival.guard.guarding());
    assert_ne!(state.survival.guard.output().requested, 0);
    snapshot.facts.ledge.guard_threat = false;
    snapshot.guard_clock.as_mut().unwrap().1.frame = 2.;
    publication.tick += 1;
    state.delivery.raw_tick = publication.tick;
    snapshot.provenance.input_tick = publication.tick;
    publication.snapshot.update += 1;
    snapshot.provenance.id = publication.snapshot;
    decisions::evaluate(&mut state, snapshot, &publication, 11, Instant::now());
    assert!(
        state.survival.guard.guarding(),
        "one copied native frame preserves the shield tail"
    );
    snapshot.guard_clock.as_mut().unwrap().1.frame = 7.;
    publication.tick += 1;
    state.delivery.raw_tick = publication.tick;
    snapshot.provenance.input_tick = publication.tick;
    publication.snapshot.update += 1;
    snapshot.provenance.id = publication.snapshot;
    decisions::evaluate(&mut state, snapshot, &publication, 11, Instant::now());
    assert!(
        !state.survival.guard.guarding(),
        "opponent progress expires the tail without own motion progress"
    );
    assert_eq!(state.survival.guard.output(), ControllerOutput::NONE);
}

#[test]
fn stale_capture_fences_do_not_publish_or_advance_policy_state() {
    let config = Config::default();
    let snapshot = snapshot(&config);
    for stale in 0..5 {
        let (mut state, publication) = ready_state();
        match stale {
            0 => state.delivery.raw_tick += 1,
            1 => state.session_route.observation_sequence += 1,
            2 => state.session_route.mapping_index = Some(1),
            3 => state.session_route.associated_object = Some(8),
            _ => {
                state.update_match(false);
                state.update_match(true);
            }
        }
        state.combat.posture_target = Some(99.);
        decisions::evaluate(&mut state, snapshot, &publication, 11, Instant::now());
        assert_eq!(state.combat.posture_target, Some(99.), "fence case {stale}");
        assert!(
            state.delivery.evaluated_tick.is_none(),
            "fence case {stale}"
        );
        assert!(state.delivery.animation_clock.is_none());
        assert!(state.survival.sdi_context.is_none());
        assert!(state.delivery.request_seen.is_none());
    }
}

#[test]
fn expired_or_disconnected_physical_sample_cancels_before_snapshot_sampling() {
    let config = Config::default();
    let snapshot = snapshot(&config);
    for disconnected in [false, true] {
        let (mut state, publication) = ready_state();
        if disconnected {
            state.delivery.raw_connected = false;
        } else {
            state.delivery.raw_seen =
                Some(Instant::now() - CONTROLLER_SAMPLE_LIFETIME - Duration::from_millis(1));
        }
        state.combat.posture_target = Some(99.);
        decisions::evaluate(&mut state, snapshot, &publication, 11, Instant::now());
        assert!(state.combat.posture_target.is_none());
        assert!(state.delivery.evaluated_tick.is_none());
        assert!(state.survival.sdi_context.is_none());
        assert!(state.delivery.animation_clock.is_none());
        assert!(state.delivery.request_seen.is_none());
    }
}

#[test]
fn replay_produces_the_same_guard_reports_across_duplicate_polls_and_hitstop() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status::ATTACK, GUARD};
    use kirby_assist_core::assistance::autopilot_guard::GuardClock;
    use kirby_assist_core::manual_controls::TurboOutput;
    use kirby_assist_core::shared::native_input::ButtonTrace;

    let config = Config::default();
    let origin = Instant::now();
    let mut captured = snapshot(&config);
    captured.policy.analysis_settings.0[kirby_assist_core::config::fighter::SHIELD_HOLD] = Some(4.);
    captured.own.native.status = GUARD;
    captured.tech_obs.assessment.status = GUARD;
    captured.tech_obs.assessment.situation = GROUND;
    captured.facts.ledge.guard_context = Some(GameplayContext {
        status: GUARD, situation: GROUND, motion_kind: 1, motion_frame: 4., motion_rate: 1.,
        ..Default::default()
    });
    captured.facts.ledge.guard_ready = true;
    let tape = [
        (0, 1, 1., false, true),
        (1, 1, 1., false, true), // Same snapshot and a different input poll.
        (2, 2, 1., true, false),  // Hitstop holds the opponent's clock.
        (3, 3, 7., false, false),
    ];
    let replay = || {
        let (mut state, mut publication) = guard_state(&config);
        let mut overlay = ManualOverlay::default();
        tape.map(|(ms, update, frame, stopped, threat)| {
            let now = origin + Duration::from_millis(ms);
            publication.tick = 5 + ms as i64;
            publication.snapshot.update = update;
            state.delivery.raw_tick = publication.tick;
            state.delivery.raw_seen = Some(now);
            let mut step = captured;
            step.provenance.id = publication.snapshot;
            step.provenance.input_tick = publication.tick;
            step.provenance.baseline_captured = if update == 1 { origin } else { now };
            step.provenance.completed = now;
            step.facts.ledge.guard_threat = threat;
            step.guard_clock = Some((8, GuardClock {
                status: ATTACK, motion: 2, frame, rate: 1., stopped,
            }));
            decisions::evaluate(&mut state, step, &publication, 11, now);
            let requested = if state.delivery.evaluated_tick == Some(publication.tick) {
                state.survival.guard.output()
            } else {
                ControllerOutput::NONE
            };
            overlay.apply_controls(
                ButtonTrace::default(), [0.; 2], TurboOutput { stick: requested.stick },
                0, requested.requested, requested.owned,
            ).buttons
        })
    };
    let reports = replay();
    assert_eq!(reports, replay());
    assert_ne!(reports[0].pressed, 0);
    assert_eq!(reports[1].pressed, 0);
    assert_eq!(reports[3].held, 0);
}

#[test]
fn confirmed_manual_jumps_estimate_delay_in_native_frames_only() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::shared::native_input::MAPPED_JUMP;
    let (mut state, _) = ready_state();
    let config = Config::default();
    let mut step = snapshot(&config);
    let mut poll = |state: &mut State, status, frame, jump| {
        step.facts.manual_context = ManualContext { status, frame, motion: 1, rate: 1., stopped: false,
            facing: 1., situation: situation::GROUND };
        decisions::publish_manual_context(state, &step);
        state.observe_manual_jump(jump, if jump { MAPPED_JUMP } else { 0 });
    };
    for (elapsed, expected) in [(5., 2), (6., 5), (5., 5)] {
        assert_eq!(state.delivery.delay.effective(2), expected);
        poll(&mut state, status::WAIT, 2., true);
        for _ in 0..20 { poll(&mut state, status::WAIT, 2., false); }
        poll(&mut state, status::WAIT, 2. + elapsed, false);
        if elapsed == 6. {
            state.interrupt_transition(Some(status::JUMP_SQUAT));
        }
        poll(&mut state, status::JUMP_SQUAT, 0., false);
        assert!(state.delivery.missed_at.is_none());
    }
    assert_eq!(state.delivery.delay.effective(2), 5);
    assert_eq!(state.delivery.delay.effective(8), 8);
    state.delivery.evaluated_snapshot = Some(BASELINE);
    state.delivery.request_seen = Some(Instant::now());
    state.survival.counter_press = true;
    state.miss_snapshot();
    assert!(!state.survival.counter_press && state.delivery.request_seen.is_none());
    assert_eq!(state.delivery.delay.effective(2), 5);
    state.miss_snapshot();
    assert_eq!(state.delivery.delay.effective(2), 2);
}

#[test]
fn repeated_polls_do_not_advance_motion_or_revive_an_old_capture() {
    let config = Config::default();
    let (mut state, mut publication) = ready_state();
    let mut step = snapshot(&config);
    let origin = Instant::now();
    let mut poll = |generation, update, frame, stopped| {
        publication.tick += 1;
        let now = origin + Duration::from_micros(publication.tick as u64);
        publication.snapshot.generation = generation;
        publication.snapshot.update = update;
        step.provenance.id = publication.snapshot;
        step.provenance.input_tick = publication.tick;
        step.provenance.baseline_captured = now;
        step.provenance.completed = now;
        step.own.native.motion_frame = frame;
        step.own.native.stopped = stopped;
        state.delivery.raw_tick = publication.tick;
        state.delivery.raw_seen = Some(now);
        decisions::evaluate(&mut state, step, &publication, 11, now);
        (state.delivery.evaluated_tick == Some(publication.tick), state.delivery.policy_tick)
    };
    let initial = poll(8, 1, 4., false);
    assert_eq!(initial, (true, Some(1)));
    for update in 2..=512 {
        assert_eq!(poll(8, update, 4., false), initial);
    }
    assert_eq!(poll(8, 511, 5., false), (false, Some(1)));
    assert_eq!(poll(7, 513, 5., false), (false, Some(1)));
    assert_eq!(poll(8, 513, 4., true), (true, None));
    assert_eq!(poll(8, 514, 4., false), initial);
    assert_eq!(poll(8, 515, 5., false), (true, Some(2)));
    assert_eq!(poll(9, u64::MAX, 5., false), (true, Some(2)));
    assert_eq!(poll(9, 0, 6., false), (true, Some(3)));
}

#[test]
fn guard_admission_uses_this_polls_threat_without_displacing_delivered_input() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    use kirby_assist_core::shared::native_input::MAPPER_A;
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status::WAIT};
    let config = Config::default();
    let context = GameplayContext {
        status: WAIT, situation: GROUND, motion_kind: 1, motion_rate: 1., ..Default::default()
    };
    for delivered in [false, true] {
        let (mut state, _) = guard_state(&config);
        state.combat.ledge_active = false;
        let owner = &mut state.delivery.action_owner;
        assert_eq!(owner.select(true, &[Intent::input_sequence(Owner::AutoReact, MAPPER_A)]), Some(Owner::AutoReact));
        if delivered { owner.acknowledge_action(Owner::AutoReact); }
        let mut step = snapshot(&config);
        step.policy.analysis_settings.0[kirby_assist_core::config::fighter::SHIELD_HOLD] = Some(4.);
        step.facts.ledge.guard_ready = true;
        step.facts.ledge.guard_threat = true;
        decisions::sample_defensive_guard(&mut state, &step, &context);
        assert_eq!(state.survival.guard.guarding(), !delivered);
        assert_eq!(state.delivery.action_owner.rules().guard_threat, !delivered);
        step.facts.ledge.guard_threat = false;
        decisions::sample_defensive_guard(&mut state, &step, &context);
        assert!(!state.survival.guard.guarding());
        assert!(!state.delivery.action_owner.rules().guard_threat);
    }
}

#[test]
fn replay_auto_shield_holds_through_imminent_contact() {
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    use kirby_assist_core::fighters::native_states::{situation::GROUND, GUARD};
    use kirby_assist_core::assistance::autopilot_guard::IncomingAssessment;
    let config = Config::default();
    let (mut state, publication) = guard_state(&config);
    state.combat.ledge_active = false;
    let mut step = snapshot(&config);
    step.own.native.status = GUARD;
    step.tech_obs.assessment.status = GUARD;
    step.tech_obs.assessment.situation = GROUND;
    step.facts.ledge.guard_context = Some(GameplayContext {
        status: GUARD, situation: GROUND, motion_kind: 1, motion_frame: 4., motion_rate: 1.,
        ..Default::default()
    });
    step.facts.ledge.guard_ready = true;
    step.facts.ledge.guard_threat = true;
    step.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry {
        source: Some(8), time: Some(1.), hit: true,
    };
    state.delivery.last_mapped_guard = true;
    state.survival.guard.evaluate(|_| ControllerOutput { requested: MAPPER_ZR, owned: MAPPER_ZR, ..ControllerOutput::NONE });
    decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
    assert_eq!(state.survival.guard.output().requested, MAPPER_ZR);
}

#[test]
fn fresh_polls_on_one_tick_keep_guard_but_honor_manual_shield_and_hitstop() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status::GUARD};
    use kirby_assist_core::shared::native_input::{ButtonTrace, MAPPER_ZL, MAPPER_ZR};
    let config = Config::default();
    let (mut state, mut publication) = guard_state(&config);
    let mut step = snapshot(&config);
    step.policy.analysis_settings.0[kirby_assist_core::config::fighter::SHIELD_HOLD] = Some(4.);
    step.own.native.status = GUARD;
    step.tech_obs.assessment.status = GUARD;
    step.tech_obs.assessment.situation = GROUND;
    step.facts.ledge.guard_context = Some(GameplayContext {
        status: GUARD, situation: GROUND, motion_kind: 1, motion_frame: 4., motion_rate: 0.,
        ..Default::default()
    });
    step.facts.ledge.guard_ready = true;
    let mut poll = |tick, threat, stopped, buttons| {
        let now = Instant::now();
        publication.tick += 1;
        publication.snapshot.update += 1;
        state.delivery.raw_tick = publication.tick;
        state.delivery.raw_seen = Some(now);
        state.delivery.action_owner.observe_manual(buttons, [0.; 4]);
        step.provenance.id = publication.snapshot;
        step.provenance.input_tick = publication.tick;
        step.provenance.native_tick = Some(tick);
        step.provenance.baseline_captured = now;
        step.provenance.completed = now;
        step.own.native.stopped = stopped;
        step.facts.ledge.guard_threat = threat;
        assert_eq!(decisions::evaluate(&mut state, step, &publication, 11, now), None);
        state.survival.guard.output()
    };
    assert_eq!(poll(40, true, false, 0).requested, MAPPER_ZR);
    for _ in 0..16 {
        assert_eq!(poll(40, false, false, 0).requested, MAPPER_ZR);
    }
    for tick in 41..=49 {
        for _ in 0..8 {
            assert_eq!(poll(tick, false, (42..=47).contains(&tick), 0).requested, MAPPER_ZR);
        }
    }
    assert_eq!(poll(50, false, false, 0), ControllerOutput::NONE);
    assert_eq!(poll(50, true, false, 0).requested, MAPPER_ZR);
    assert_eq!(poll(50, false, false, MAPPER_ZL), ControllerOutput::NONE);
    let mut overlay = ManualOverlay::default();
    let auto = poll(50, true, false, 0);
    let start = overlay.apply_for_owner(Some(Owner::Defense), ButtonTrace::default(), [0.; 2], 0, auto);
    assert_eq!(start.buttons.pressed, MAPPER_ZR);
    let manual = poll(50, false, false, MAPPER_ZR);
    assert_eq!(manual, ControllerOutput::NONE);
    let held = overlay.apply_for_owner(None, ButtonTrace {
        held: MAPPER_ZR, pressed: MAPPER_ZR, ..Default::default()
    }, [0.; 2], 0, manual);
    assert_eq!((held.buttons.held, held.buttons.pressed, held.buttons.released), (MAPPER_ZR, 0, 0));
}

#[test]
fn guard_clock_warmup_bounds_frozen_holds_without_counting_mapper_polls() {
    use kirby_assist_core::assistance::autopilot_guard::{GuardClock, GuardHold};
    use kirby_assist_core::fighters::native_states::status::GUARD;
    let mut hold = GuardHold::default();
    let start = Instant::now();
    let mut sample = |ms, threat, stopped| {
        hold.begin_tick(None, start + Duration::from_millis(ms), stopped);
        let pose = GuardClock { status: GUARD, motion: 1, frame: 2., rate: 0., stopped };
        hold.sample_with_progress(true, threat, pose, 4., None)
    };
    assert!(sample(0, true, false));
    for ms in 0..=16 {
        assert!(sample(ms, false, false));
    }
    for ms in [17, 34, 51, 68] {
        assert!(sample(ms, false, true));
    }
    for ms in [69, 85, 102, 119] {
        assert!(sample(ms, false, false));
    }
    assert!(!sample(136, false, false));
}

#[test]
fn frozen_guard_tail_expires_on_new_ticks_and_yields_to_physical_actions() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::assistance::autopilot_guard::GuardClock;
    use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_R, MAPPER_ZR};
    let config = Config::default();
    for (button, stick) in [(0, [0.; 4]), (MAPPER_A, [0.; 4]), (MAPPER_B, [0.; 4]),
        (MAPPER_R, [0.; 4]), (MAPPER_X, [0.; 4]), (0, [0., 0., 1., 0.]),
        (MAPPER_ZR, [1., 0., 0., 0.])] {
        let (mut state, mut publication) = guard_state(&config);
        let mut step = snapshot(&config);
        step.policy.analysis_settings.0[kirby_assist_core::config::fighter::SHIELD_HOLD] = Some(4.);
        step.own.native.status = status::GUARD;
        step.tech_obs.assessment.status = status::GUARD;
        step.tech_obs.assessment.situation = GROUND;
        step.facts.ledge.guard_context = Some(GameplayContext {
            status: status::GUARD, situation: GROUND, motion_kind: 1,
            motion_frame: 4., motion_rate: 0., ..Default::default()
        });
        step.facts.ledge.guard_ready = true;
        step.guard_clock = Some((8, GuardClock { status: status::WAIT, motion: 2,
            frame: 1., rate: 1., stopped: false }));
        for update in 0..=24 {
            step.provenance.native_tick = Some(update);
            step.facts.ledge.guard_threat = update == 0 || update == 24;
            state.delivery.action_owner.observe_manual(button, stick);
            publication.tick += 1;
            state.delivery.raw_tick = publication.tick;
            state.delivery.raw_seen = Some(Instant::now());
            step.provenance.input_tick = publication.tick;
            publication.snapshot.update += 1;
            step.provenance.id = publication.snapshot;
            for _ in 0..8 {
                decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
            }
            let manual = button != 0 || stick != [0.; 4];
            if update == 0 || update == 24 || update == 1 && !manual {
                assert_eq!(state.survival.guard.output().requested, MAPPER_ZR);
            } else if manual || update >= 20 {
                assert_eq!(state.survival.guard.output(), ControllerOutput::NONE);
            }
        }
    }
}

#[test]
fn missing_observations_release_inactive_owners() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    let config = Config::default();
    for owner in [Owner::GrabDodge, Owner::OptionRead, Owner::AutoReact, Owner::Ledge,
        Owner::Trump, Owner::Fair, Owner::Trip, Owner::Spacing] {
        let (mut state, publication) = ready_state();
        state.delivery.action_owner.select(true, &[Intent { owner, present: true, committed: true }]);
        assert_eq!(state.delivery.action_owner.current_owner(), Some(owner));
        let mut captured = snapshot(&config);
        captured.facts.ledge.observation = None;
        captured.facts.spot_observation = None;
        captured.facts.rule_observation = None;
        decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
        assert_eq!(state.delivery.action_owner.current_owner(), None, "{owner:?}");
    }
}

#[test]
fn held_spacing_yields_to_confirmed_manual_jump_until_native_takeoff() {
    use kirby_assist_core::shared::native_input::{MAPPED_JUMP, MAPPED_JUMP_MINI};
    use kirby_assist_core::shared::observations::gameplay::Opponent;
    use kirby_assist_core::fighters::native_states::status;
    let config = Config::default();
    for (player, mapped, pending) in [
        (false, MAPPED_JUMP, false),
        (true, 0, false),
        (true, MAPPED_JUMP, true),
        (true, MAPPED_JUMP_MINI, true),
    ] {
        let (mut state, publication) = ready_state();
        hold_spacing(&mut state, &config);
        let mut captured = snapshot(&config);
        captured.policy.spacing_held = true;
        captured.policy.spacing_allowed = state.spacing_allowed();
        captured.facts.spacing_observation = Some((Default::default(), GameplayContext {
            gameplay: true, facing: 1., can_control: true, walk_stick: Some(0.6),
            shield_threat: true, safe_ground: [true; 2], ..Default::default()
        }, Some(Opponent { id: 8, position: [10., 0.], ..Default::default() })));
        state.combat.manual_context = Some(captured.facts.manual_context);
        state.observe_manual_jump(player, mapped);
        state.observe_manual_jump(false, 0);
        state.delivery.action_owner.observe_manual(0, [0.; 4]);
        decisions::evaluate(&mut state, captured, &publication, 11, Instant::now());
        assert_eq!(state.combat.manual_jump_fence.pending(), pending);
        assert_eq!(state.combat.spacing.output().controller.stick, (!pending).then_some([-0.6, 0.]));
        state.combat.manual_context.as_mut().unwrap().status = status::JUMP_SQUAT;
        state.observe_manual_jump(false, 0);
        assert!(!state.combat.manual_jump_fence.pending());
        captured.facts.spacing_observation.as_mut().unwrap().1.status = status::JUMP_SQUAT;
        decisions::sample_spacing(&mut state, &captured, 6);
        assert_eq!(state.combat.spacing.output(), Default::default());
    }
}

#[test]
fn ledge_trump_pauses_during_stop_but_never_resumes_after_preemption() {
    let (mut state, _) = ready_state();
    let context = GameplayContext {
        gameplay: true, can_act: true, facing: 1., motion_kind: 1, motion_rate: 1.,
        ..Default::default()
    };
    let run = state.combat.trump.sample(true, 1, true, context, Some([5., 0.]));
    assert_ne!(run.owned, 0);
    state.combat.trump.sample(true, 2, false,
        GameplayContext { stopped: true, can_act: false, ..context }, None);
    assert_eq!(state.combat.trump.output().owned, 0);
    state.cancel_non_owner(None);
    let resumed = state.combat.trump.sample(true, 3, false, context, None);
    assert_eq!(resumed.stick, run.stick);
    state.cancel_non_owner(Some(Owner::Safety));
    assert!(!state.combat.trump.active());
    assert_eq!(state.combat.trump.output().owned, 0);
}

#[path = "../../kirby_assist/src/live/controller.rs"]
mod controller;
use controller::ControllerRestore;


#[path = "."]
mod live {
    pub(crate) use super::{
        kirby_followups, tech, ControllerRestore, Owner, State, CONTROLLER_SAMPLE_LIFETIME, RUNTIME_ENABLED,
    };
// Exercise the same owner selector, manual tools and report writer as the live
// mapper. No native reads are allowed once the copied poll gate is supplied.
#[path = "."]
mod mapper_replay {
    use crate::*;
    static DELIVERY_TEST: Mutex<()> = Mutex::new(());
    use kirby_assist_core::manual_controls::TURBO_TRIGGER;
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    use kirby_assist_core::shared::native_input::*;
    use manual_tools::{DamageStickSample, ToolSamples};
    use physical_menu::OverlayFrame;
    use proposals::{Arbitration, PollGate};
    use kirby_assist_core::manual_controls::ManualFrame;
    use kirby_assist_core::shared::reliability::{ActionPhase, DecisionRecord, Rejection};
    use controller::MappedInputs;
    use std::ffi::c_void;
    use crate::state::MapperPublication;
    const PUBLICATION: MapperPublication = MapperPublication { observation_sequence: 11, raw_tick: 5, object_id: 7 };
    const REQUEST_LIFETIME: Duration = CONTROLLER_SAMPLE_LIFETIME;

    mod game {
        pub struct Sample { pub local: u32, pub changing:i8 }
        impl Sample {
            pub fn identity(&self) -> super::SnapshotId { unreachable!() }
        }
        pub fn with_current<T>(_: impl FnOnce(&Sample, ()) -> T) -> Option<T> { unreachable!() }
    }
    fn local_route_current(_: &State, _: i32) -> bool { unreachable!() }
    #[derive(Default)]
    struct MapperPreparation {
        menu_consumed: u32,
        restore: Option<ControllerRestore>,
        publication: Option<MapperPublication>,
        snapshot: Option<SnapshotId>,
        feedback: delivery::MapperDeliveryFeedback,
        decision: Option<DecisionRecord>,
    }
    // Replay assumes an enabled runtime but uses the live route and snapshot checks.
    mod runtime {
        use super::*;
        pub(super) fn mapper_feedback_allowed(_: &State, _: i32) -> bool { true }
        pub(super) fn mapper_output_current(
            state: &State, index: i32, ticket: SessionTicket, publication: Option<MapperPublication>,
        ) -> bool {
            publication.is_some_and(|published| published.is_current(state, index, ticket))
        }
    }
    #[path = "../../kirby_assist/src/live/mapper/delivery.rs"]
    mod delivery;
    mod physical_menu {
        use super::*;
        #[derive(Clone, Copy)]
        pub(super) struct OverlayFrame {
            pub controller: *mut controller::Controller,
            pub index: i32,
            pub config: &'static Config,
            pub physical: ButtonTrace,
            pub physical_stick: [f32; 2],
            pub physical_right_stick: [f32; 2],
            pub physical_triggers: [f32; 2],
        }
    }
    #[path = "../../kirby_assist/src/live/mapper/manual_tools.rs"]
    mod manual_tools;
    #[path = "../../kirby_assist/src/live/mapper/proposals.rs"]
    mod proposals;
    #[path = "../../kirby_assist/src/live/mapper/overlay.rs"]
    mod overlay;

    #[test]
    fn counter_press_uses_each_fighters_startup_and_requires_down_special_permission() {
        use kirby_assist_core::assistance::autopilot_guard::IncomingAssessment;
        let config = Config::default();
        for profile in PROFILES.get_or_init(FighterProfiles::default).all_profiles() {
            let Some(start) = profile.fighter_data().unwrap().counter_startup else { continue };
            let (mut state, _) = ready_state();
            let kind = profile.fighter_kind;
            state.session_route.fighter_kind = Some(kind);
            let menu = state.presentation.settings_menu.as_mut().unwrap();
            let input = |buttons| settings_menu::MenuInput {
                available: true, gameplay: true, fighter_kind: Some(kind), buttons, physical: buttons,
                layout: config.control_layout, base: config.assist, training: true, ..Default::default()
            };
            menu.input(input(0));
            menu.load_replay_bindings(kind, &format!("[{}.y.hold]\nbuiltin='counter_hold'\ndefault=true\n", profile.name));
            menu.input(input(0));
            menu.input(input(MAPPER_Y));
            let mut step = snapshot(&config);
            step.fighter_kind = kind;
            step.own.sequence_input_delay = 1.5;
            for (permitted, offset, expected) in [(false, 0., false), (true, -0.1, true),
                (true, 0., true), (true, 1., true), (true, 10., true), (true, 10.1, false)] {
                step.facts.ledge.guard_context = Some(GameplayContext { can_down_special: permitted, ..Default::default() });
                step.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry {
                    source: Some(0), time: Some(f32::from(start) + 1.5 + offset), hit: true,
                };
                decisions::sample_counter(&mut state, &step);
                assert_eq!(state.survival.counter_press, expected, "{} {offset}", profile.name);
            }
        }
    }

    fn counter_state(config: &Config) -> State {
        use kirby_assist_core::fighters::fighter_kinds::LUCINA;
        let (mut state, _) = ready_state();
        state.session_route.fighter_kind = Some(LUCINA);
        PROFILES.get_or_init(FighterProfiles::default);
        let input = |state: &mut State, buttons| {
            state.presentation.settings_menu.as_mut().unwrap().input(settings_menu::MenuInput {
                available: true, gameplay: true, fighter_kind: Some(LUCINA), buttons, physical: buttons,
                layout: config.control_layout, base: config.assist, training: true, ..Default::default()
            });
        };
        input(&mut state, 0);
        let menu = state.presentation.settings_menu.as_mut().unwrap();
        menu.load_replay_bindings(LUCINA, "[lucina.y.__builtin_counter_hold]\nbuiltin='counter_hold'\ndefault=true\n[lucina.dpad_up.swap]\nbuiltin='l_mode_swap'\ndefault=true\n");
        menu.enable_replay_shield();
        for buttons in [0, MAPPER_DPAD_UP, 0, MAPPER_L] { input(&mut state, buttons); }
        assert!(observation_needs(&state, config).observe_spacing);
        assert!(observation_needs(&state, config).observe_guard);
        input(&mut state, MAPPER_L | MAPPER_Y);
        state
    }

    #[test]
    fn a_missed_first_swing_does_not_hide_the_return_swing() {
        use kirby_assist_core::assistance::autopilot_guard::{
            CounterFrame, CounterMove, CounterSample, Hitbox, IncomingAssessment,
        };
        use kirby_assist_core::fighters::{fighter_kinds::{LUCINA, MARIO}, native_states::{situation::GROUND, status}};
        use kirby_assist_core::shared::observations::{projectile_geometry::BodyBounds, trajectory::Motion};
        let config = Config::default();
        let mut state = counter_state(&config);
        let key = CounterMove { source: 8, kind: MARIO, status: status::ATTACK_LW4,
            motion: kirby_assist_core::shared::timing::motion_hash("attack_lw4"), facing: 1.,
            scale: 1., situation: GROUND, defender_situation: GROUND };
        let root = Motion { position: [12., 0.], velocity: [0.; 2], air: None };
        let sample = |frame, x| {
            let hit = Hitbox { start: [x, 1., 0.], end: [x, 1., 0.], radius: 1., velocity: [0.; 2] };
            CounterFrame {
                defender: Some((Motion { position: [0.; 2], ..root },
                    BodyBounds { origin: [0.; 3], dimensions: [1., 3., 1.] })),
                attacks: vec![CounterSample { key, body: None, rate: 1., frame, root, depth: 0., hits: vec![(hit, true)] }],
            }
        };
        // Chart frames 5–6 hit in front, 14 hits behind. Only the latter reaches us.
        let mut step = snapshot(&config);
        step.fighter_kind = LUCINA;
        step.own.sequence_input_delay = 2.;
        step.facts.ledge.guard_context = Some(GameplayContext { can_down_special: true, ..Default::default() });
        let first = sample(4., 22.);
        step.counter = Some(&first);
        step.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry {
            source: Some(8), time: None, hit: false,
        };
        decisions::sample_counter(&mut state, &step);
        assert!(!state.survival.counter_press);
        state.survival.counter_history.observe(&sample(13., 0.), true);
        for frame in [4., 5.] {
            let swing = sample(frame, 22.);
            let mut replay = step;
            replay.counter = Some(&swing);
            decisions::sample_counter(&mut state, &replay);
            assert!(state.survival.counter_press, "native frame {frame}");
            assert_eq!(state.survival.counter_source, Some(8));
        }
        step.facts.ledge.guard_assessment = IncomingAssessment::Unavailable;
        decisions::sample_counter(&mut state, &step);
        assert!(!state.survival.counter_press);
    }

    #[test]
    fn held_counter_reacts_to_first_seen_closing_jab_but_waits_through_hitstop() {
        use kirby_assist_core::fighters::fighter_kinds::LUCINA;
        let config = Config::default();
        let mut state = counter_state(&config);
        let mut step = snapshot(&config);
        step.fighter_kind = LUCINA;
        step.facts.ledge.guard_context = Some(GameplayContext { can_down_special: true, ..Default::default() });
        let observation = crate::jab_startup();
        step.counter = Some(&observation);
        for stopped in [true, false] {
            step.own.native.stopped = stopped;
            decisions::sample_counter(&mut state, &step);
            assert_eq!(state.survival.counter_press, !stopped);
        }
        assert_eq!(state.survival.counter_source, Some(3));
    }

    #[test]
    fn held_counter_retries_an_unaccepted_press_only_after_native_progress() {
        use kirby_assist_core::fighters::{fighter_kinds::LUCINA, native_states::status};
        use kirby_assist_core::assistance::autopilot_guard::IncomingAssessment;
        let config = Config::default();
        let mut state = counter_state(&config);
        let mut step = snapshot(&config);
        step.fighter_kind = LUCINA;
        step.own.sequence_input_delay = 2.;
        step.own.native.status = status::WAIT;
        step.facts.ledge.guard_context = Some(GameplayContext { can_down_special: true, ..Default::default() });
        step.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry {
            source: Some(0x10000001), time: Some(12.), hit: true,
        };
        decisions::sample_counter(&mut state, &step);
        assert!(state.survival.counter_press, "first credible contact, before the old nine-frame gate");
        state.survival.counter_delivered = true;
        let mut frozen = step;
        frozen.own.native.stopped = true;
        frozen.facts.ledge.guard_assessment = IncomingAssessment::Clear;
        decisions::sample_counter(&mut state, &frozen);
        assert!(!state.survival.counter_press);
        assert!(state.survival.counter_delivered, "a frozen scan cannot rearm Down+B");
        for elapsed in [0., 0., 1., 2.] {
            step.own.native.motion_frame = 4. + elapsed;
            decisions::sample_counter(&mut state, &step);
            assert!(state.survival.counter_delivered);
        }
        step.own.native.motion_frame = 7.;
        decisions::sample_counter(&mut state, &step);
        assert!(state.survival.counter_press && !state.survival.counter_delivered);
        state.survival.counter_delivered = true;
        step.own.native.motion_frame = 12.;
        decisions::sample_counter(&mut state, &step);
        assert!(state.survival.counter_delivered, "no endless Down+B loop");
        step.own.native.status = status::SPECIAL_LW;
        decisions::sample_counter(&mut state, &step);
        assert!(!state.survival.counter_press);
    }

    #[test]
    fn counter_rearms_when_the_same_opponent_restarts_or_changes_attacks() {
        use kirby_assist_core::fighters::fighter_kinds::LUCINA;
        use kirby_assist_core::assistance::autopilot_guard::IncomingAssessment;
        let config = Config::default();
        let mut state = counter_state(&config);
        let mut step = snapshot(&config);
        step.fighter_kind = LUCINA;
        step.facts.ledge.guard_context = Some(GameplayContext { can_down_special: true, ..Default::default() });
        step.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry {
            source: Some(3), time: Some(0.), hit: true,
        };
        for (motion, frame, delivered) in [(10, 5., false), (10, 5., true), (10, 6., true),
            (10, 2., false), (11, 3., false), (11, 4., true)] {
            let mut observation = crate::swing_sample(frame, 1., true);
            observation.attacks[0].key.motion = motion;
            let mut current = step;
            current.counter = Some(&observation);
            decisions::sample_counter(&mut state, &current);
            assert!(state.survival.counter_press);
            assert_eq!(state.survival.counter_delivered, delivered);
            state.survival.counter_delivered = true;
        }
    }

    #[test]
    fn held_counter_suspends_spacing_and_shield_and_learns_matching_contact() {
        use kirby_assist_core::fighters::fighter_kinds::LUCINA;
        use kirby_assist_core::assistance::autopilot_guard::IncomingAssessment;
        let config = Config::default();
        let mut state = counter_state(&config);
        let needs = observation_needs(&state, &config);
        assert!(needs.learn_counter && needs.observe_counter && !needs.observe_spacing && !needs.observe_guard);
        let menu = state.presentation.settings_menu.as_ref().unwrap();
        assert_ne!(menu.consumed & MAPPER_Y, 0);
        let mut step = snapshot(&config);
        step.fighter_kind = LUCINA;
        step.own.sequence_input_delay = 2.;
        step.facts.ledge.guard_context = Some(GameplayContext { can_down_special: true, ..Default::default() });
        for (id, time, expected) in [(8, -0.1, false), (8, 0., true), (8, 7., true), (0x10000001, 8., true), (0x40000002, 8., true),
            (0x20000002, 8., false), (7, 8., false), (0, 8., true),
            (0, 9., true), (0, 18., true), (0, 18.01, false), (0, f32::NAN, false)] {
            step.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry { source:Some(id), time:Some(time), hit:true };
            decisions::sample_counter(&mut state, &step);
            assert_eq!(state.survival.counter_press, expected);
        }
        use kirby_assist_core::assistance::autopilot_guard::{CounterFrame, CounterMove, CounterSample, Hitbox};
        use kirby_assist_core::shared::observations::{trajectory::Motion, projectile_geometry::BodyBounds};
        use kirby_assist_core::fighters::{fighter_kinds::GANONDORF, native_states::{situation::GROUND, status}};
        let root = Motion { position: [20., 0.], velocity: [-1., 0.], air: None };
        let key = CounterMove { source: 8, kind: GANONDORF, status: status::ATTACK_LW3,
            motion: kirby_assist_core::shared::timing::motion_hash("attack_lw3"), facing: -1., scale: 1.,
            situation: GROUND, defender_situation: GROUND };
        let body = BodyBounds { origin: [0.; 3], dimensions: [1., 3., 1.] };
        let frame = |key, frame, depth, hits| CounterFrame {
            defender: Some((Motion { position: [0.; 2], velocity: [0.; 2], air: None }, body)),
            attacks: vec![CounterSample { key, body: None, rate: 1., frame, root, depth, hits }],
        };
        step.facts.ledge.guard_assessment = IncomingAssessment::Clear;
        let check = |state: &mut State, observation: &CounterFrame, expected| {
            let mut current = step;
            current.counter = Some(observation);
            decisions::sample_counter(state, &current);
            assert_eq!(state.survival.counter_press, expected);
        };
        check(&mut state, &frame(key, 2., 0., vec![]), false);
        let hit = Hitbox { start: [8., 1., 0.], end: [8., 1., 0.], radius: 1., velocity: [0.; 2] };
        check(&mut state, &frame(key, 9., 0., vec![]), false);
        check(&mut state, &frame(key, 10., 0., vec![(hit, true)]), false);
        check(&mut state, &frame(CounterMove { source: 9, ..key }, 2., 0., vec![]), false);
        check(&mut state, &frame(CounterMove { facing: 1., ..key }, 2., 0., vec![]), false);
        check(&mut state, &frame(key, 2., 10., vec![]), false);
        check(&mut state, &frame(key, 3., 0., vec![]), true);
        for evidence in [IncomingAssessment::Unavailable,
            IncomingAssessment::ObservedGeometry { source: Some(8), time: None, hit: false }] {
            let observation = frame(key, 2., 0., vec![]);
            let mut invalid = step;
            invalid.counter = Some(&observation);
            invalid.facts.ledge.guard_assessment = evidence;
            decisions::sample_counter(&mut state, &invalid);
            assert!(!state.survival.counter_press);
        }
        check(&mut state, &frame(key, 2., 0., vec![]), true);
        for (source, time, expected) in [(9, 10., true), (9, 5., true), (8, 19., false)] {
            let observation = frame(key, 2., 0., vec![]);
            let mut concurrent = step;
            concurrent.counter = Some(&observation);
            concurrent.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry {
                source: Some(source), time: Some(time), hit: true,
            };
            decisions::sample_counter(&mut state, &concurrent);
            assert_eq!(state.survival.counter_press, expected);
        }
        check(&mut state, &frame(key, 2., 0., vec![]), true);
        let gate = PollGate {
            policy_buttons: state.presentation.settings_menu.as_ref().unwrap().gameplay_buttons()
                | MAPPER_A | MAPPER_X | MAPPER_ZR | MAPPER_RIGHT_STICK_DOWN,
            fresh: true, manual_scope: true, native_grab: false, mash_stick: None,
        };
        let tools = ToolSamples { turbo_stick: None, pivot_stick: None, manual_context: Some(step.facts.manual_context),
            posture: Default::default(), damage: DamageStickSample { di_stick: None, sdi_stick: None, damage_stick: None } };
        let selected = proposals::arbitrate_owner(&mut state, &gate, &tools);
        assert_eq!(selected.winner, Some(Owner::Counter));
        assert!(fully_owned(selected.selected.owned) && selected.neutralize_right_stick);
        assert_eq!(selected.target, Some(8));
        state.survival.counter_delivered = true;
        for (id, expected) in [(8, None), (9, Some(Owner::Counter))] {
            step.facts.ledge.guard_assessment = IncomingAssessment::ObservedGeometry {
                source: Some(id), time: Some(8.), hit: true,
            };
            decisions::sample_counter(&mut state, &step);
            let next = proposals::arbitrate_owner(&mut state, &gate, &tools);
            assert_eq!(next.winner, expected);
            assert_eq!(next.target, expected.map(|_| id));
        }
        assert_eq!(selected.selected.requested, MAPPER_B);
        assert_eq!(selected.selected.stick, Some([0., -1.]));
        state.presentation.settings_menu.as_mut().unwrap().input(settings_menu::MenuInput {
            available: true, gameplay: true, fighter_kind: Some(LUCINA), buttons: MAPPER_L, physical: MAPPER_L,
            layout: config.control_layout, base: config.assist, training: true, ..Default::default()
        });
        decisions::sample_counter(&mut state, &step);
        let needs = observation_needs(&state, &config);
        assert!(!state.survival.counter_press && !needs.observe_counter && needs.learn_counter);
        assert!(needs.observe_spacing && needs.observe_guard);
    }

    #[test]
    fn reaction_original_receipts_and_rollback_survive_a_busy_state_and_new_snapshot() {
        let _serial = DELIVERY_TEST.lock().unwrap();
        use kirby_assist_core::assistance::reaction_rules::{Candidate, Resolved};
        use kirby_assist_core::sequence_config::Catalog;
        use kirby_assist_core::shared::observations::gameplay::ObservedOpponent;
        let sequence = Catalog::parse("[mario.auto_react.rule]\nstart_delay=0\nreaction=auto_roll:20:12\nactions=jab:4\n")
            .unwrap().entries()[0].sequence;
        let mut rules = Resolved::default();
        use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
        rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence }).unwrap();
        let context = GameplayContext { gameplay: true, can_act: true, held: true,
            status: kirby_assist_core::fighters::native_states::status::WAIT,
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            motion_kind: 1, motion_frame: 0., motion_rate: 1., facing: 1.,
            safe_ground: [true; 2], ..Default::default() };
        let target = ObservedOpponent { id: 8,
            status: kirby_assist_core::fighters::native_states::ESCAPE_F,
            motion: 2, frame: 0., rate: 1., position: [5., 0.],
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            velocity: [0.; 2], air_physics: None,
            vulnerable_in: Some(0.), actionable_in: Some(60.) };
        let targets = [Some(target), None, None, None, None, None, None, None];
        let settings = kirby_assist_core::config::settings::AssistSettings {
            fighter_kind: 0, ..Default::default() };
        for (rollback, delivered, invalid) in [
            (false, true, 0), (false, false, 0), (true, false, 0),
            (false, false, 1), (false, false, 2),
        ] {
            drop(delivery::flush_delivery().unwrap());
            let (mut state, publication) = ready_state();
            state.session_route.observed_object = Some(7);
            state.delivery.evaluated_snapshot = Some(BASELINE);
            state.combat.reactions.evaluate(|engine| {
                kirby_assist_core::assistance::reaction_rules::sample_optional_simple(
                    engine, true, Some(&rules), settings, context, targets, None, [true; 3])
            });
            let physical = MAPPER_X | MAPPER_B | MAPPER_ZR | MAPPER_RIGHT_STICK_DOWN;
            state.delivery.action_owner.set_l_mode_hold(Some(Owner::Spacing));
            state.delivery.action_owner.observe_manual(physical, [1., 0., 0., -1.]);
            let gate = PollGate { policy_buttons: physical, fresh: true, manual_scope: true,
                native_grab: false, mash_stick: None };
            let samples = manual_tools::ToolSamples { turbo_stick: None, pivot_stick: None,
                manual_context: None, posture: Default::default(),
                damage: manual_tools::DamageStickSample { di_stick: None, sdi_stick: None,
                    damage_stick: None } };
            let arbitration = proposals::arbitrate_owner(&mut state, &gate, &samples);
            assert_eq!(arbitration.winner, Some(Owner::AutoReact));
            assert_eq!(arbitration.target, Some(8));
            assert_eq!(arbitration.selected.requested, MAPPER_A);
            assert!(arbitration.neutralize_right_stick);
            let mut pad = controller::Controller::default();
            let saved = ControllerRestore { controller: &mut pad, physical: Default::default(),
                stick: [0.; 2], right_stick: [0.; 2], triggers: [0.; 2] };
            let mut prep = MapperPreparation { restore: Some(saved),
                publication: Some(PUBLICATION), snapshot: Some(BASELINE), ..Default::default() };
            let manual = kirby_assist_core::manual_controls::ManualOverlay::default().apply_for_owner(
                arbitration.winner, ButtonTrace { held: physical, ..Default::default() },
                [1., 0.], 0, arbitration.selected);
            assert_eq!(manual.buttons.held, MAPPER_A);
            assert_eq!(manual.stick, [0.; 2]);
            let modified = delivery::plan_delivery_feedback(&mut state, &arbitration,
                &samples, &manual, &mut prep);
            unsafe { assert!(prep.restore.as_ref().unwrap().apply(
                modified, manual.stick, [0.; 2], manual.owned_buttons)); }
            *STATE.lock().unwrap() = state;
            let slot = delivery::flush_delivery().unwrap();
            let mut locked = STATE.lock().unwrap();
            locked.combat.reactions.suspend();
            locked.session_route.observation_sequence += 1;
            locked.delivery.evaluated_snapshot = None;
            if rollback {
                unsafe { prep.restore.take().unwrap().restore(); }
                delivery::abandon_mapper_overlay(0, publication.session_ticket, &prep, slot);
            } else {
                let mapped = MappedInputs { buttons: if delivered { MAPPED_ATTACK } else { 0 },
                    left_x: 0, left_y: 0, right_x: 0, right_y: 0 };
                let output = match invalid {
                    1 => std::ptr::null(),
                    2 => unsafe { (&mapped as *const MappedInputs).cast::<u8>().add(1).cast() },
                    _ => (&mapped as *const MappedInputs).cast(),
                };
                unsafe { delivery::finish_mapper_overlay(output,
                    0, publication.session_ticket, prep, slot); }
            }
            assert_eq!(pad.current_buttons, 0);
            let engine = locked.combat.reactions.policy_mut().unwrap();
            assert_eq!(engine.sample_simple_ready(true, &rules, settings,
                GameplayContext { motion_frame: 1., ..context }, targets, None, [true; 3]).owned, 0);
            drop(locked);
            drop(delivery::flush_delivery().unwrap());
            let mut locked = STATE.lock().unwrap();
            assert_eq!(locked.delivery.last_mapped_stick, None);
            let output = locked.combat.reactions.policy_mut().unwrap().sample_simple_ready(
                true, &rules, settings, GameplayContext { motion_frame: 2., ..context },
                targets, None, [true; 3]);
            assert_eq!(output.requested & MAPPER_A != 0, !delivered && invalid == 0,
                "rollback {rollback}, delivered {delivered}, invalid {invalid}");
            if invalid != 0 {
                assert!(locked.combat.reactions.policy_mut().unwrap().prepare_delivery(6).is_none());
            }
        }
    }

    #[test]
    fn post_map_restores_invalid_outputs_and_defers_a_read_only_copy() {
        let _serial = DELIVERY_TEST.lock().unwrap();
        let mut pad = controller::Controller::default();
        let physical = ButtonTrace { held: MAPPER_A, previous: MAPPER_X,
            pressed: MAPPER_A, released: MAPPER_X };
        let restore = |controller| ControllerRestore { controller, physical,
            stick: [0.25, -0.5], right_stick: [-0.25, 0.75], triggers: [0.2, 0.8] };
        let (mut state, publication) = ready_state();
        state.session_route.observed_object = Some(7);
        state.delivery.evaluated_snapshot = Some(BASELINE);
        *STATE.lock().unwrap() = state;
        let mut mapped = MappedInputs { buttons: MAPPED_GUARD, left_x: 32, left_y: -64,
            right_x: 0, right_y: 0 };
        for kind in 0..3 {
            let invalid = kind != 2;
            let saved = restore(&mut pad);
            unsafe { assert!(saved.apply(ButtonTrace { held: MAPPER_B, ..Default::default() },
                [1., 0.], [0.; 2], MAPPER_B)); }
            let prep = MapperPreparation { restore: Some(saved),
                publication: Some(PUBLICATION), snapshot: Some(BASELINE), ..Default::default() };
            let slot = delivery::flush_delivery().unwrap();
            // Busy policy state must retain the copied receipt until the next callback.
            let state = STATE.lock().unwrap();
            let output = match kind {
                0 => std::ptr::null(),
                1 => unsafe { (&mapped as *const MappedInputs).cast::<u8>().add(1).cast() },
                _ => (&mapped as *const MappedInputs).cast(),
            };
            unsafe { delivery::finish_mapper_overlay(output, 0, publication.session_ticket, prep, slot); }
            assert_eq!(pad.current_buttons, physical.held);
            assert_eq!(pad.previous_buttons, physical.previous);
            assert_eq!((pad.just_down, pad.just_release), (physical.pressed, physical.released));
            assert_eq!([pad.left_stick_x, pad.left_stick_y], [0.25, -0.5]);
            assert_eq!([pad.right_stick_x, pad.right_stick_y], [-0.25, 0.75]);
            assert_eq!([pad.left_trigger, pad.right_trigger], [0.2, 0.8]);
            assert_eq!(mapped.buttons, MAPPED_GUARD);
            assert_eq!(state.delivery.last_mapped_stick, None);
            drop(state);
            if !invalid {
                mapped.buttons = 0;
                mapped.left_x = 0;
            }
            drop(delivery::flush_delivery().unwrap());
            let mut state = STATE.lock().unwrap();
            assert_eq!(state.delivery.last_mapped_stick,
                (!invalid).then_some([32. / 127., -64. / 127.]));
            assert_eq!(state.delivery.last_mapped_guard, !invalid);
            state.delivery.last_mapped_stick = None;
        }
        // A missed sample must preserve the mapped guard edge through interruption.
        let slot = delivery::flush_delivery().unwrap();
        let mut state = STATE.lock().unwrap();
        state.delivery.last_mapped_guard = false;
        let mut tech = TechInput::default();
        tech.sample(true, true, 28, kirby_assist_core::assistance::survival::tech_input::TechContext {
            object: 7, status: kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
            motion: 1, frame: 0., rate: 1., stopped: false, remaining_stop: 0,
            contact_in: None, input_delay: 0., previous_guard: false, prepare_guard: false,
        });
        state.survival.tech_input = Some(tech);
        mapped.buttons = MAPPED_GUARD;
        let prep = MapperPreparation { restore: Some(restore(&mut pad)),
            publication: Some(PUBLICATION), snapshot: Some(BASELINE), ..Default::default() };
        unsafe { delivery::finish_mapper_overlay(std::ptr::addr_of!(mapped).cast(), 0,
            publication.session_ticket, prep, slot); }
        assert!(!state.delivery.last_mapped_guard);
        delivery::settle_before_miss(&mut state);
        state.miss_snapshot();
        assert!(state.delivery.last_mapped_guard);
        assert!(state.survival.tech_input.as_ref().unwrap().cooldown_remaining() > 0.);
        state.delivery.last_mapped_guard = false;
        delivery::settle_before_miss(&mut state);
        assert!(!state.delivery.last_mapped_guard);
        drop(state);

        // Each freshness fence rejects pending reports before policy acknowledgements.
        let (mut state, publication) = ready_state();
        state.session_route.observed_object = Some(7);
        state.delivery.evaluated_snapshot = Some(BASELINE);
        *STATE.lock().unwrap() = state;
        for fence in [0, 1, 3, 2] {
            let slot = delivery::flush_delivery().unwrap();
            let mut state = STATE.lock().unwrap();
            let prep = MapperPreparation {
                restore: Some(restore(&mut pad)),
                publication: Some(if fence == 0 {
                    MapperPublication { observation_sequence: 10, ..PUBLICATION }
                } else {
                    PUBLICATION
                }),
                snapshot: if fence == 1 { None } else { Some(BASELINE) },
                ..Default::default()
            };
            if fence == 2 { state.update_match(false); }
            unsafe { delivery::finish_mapper_overlay((&mapped as *const MappedInputs).cast(),
                if fence == 3 { 1 } else { 0 }, publication.session_ticket, prep, slot); }
            delivery::settle_before_miss(&mut state);
            assert_eq!(state.delivery.last_mapped_stick, None);
            assert!(!state.delivery.last_mapped_guard);
        }
    }

    #[test]
    fn spacing_shield_and_react_share_a_prediction_and_release_before_changing_attacks() {
        use kirby_assist_core::fighters::native_states::{status, situation::GROUND};
        use kirby_assist_core::shared::observations::gameplay::{Opponent, ObservedOpponent};
        let config = Config::default();
        let observed = jab_startup();
        for (incoming, guard_ready) in [(true, true), (true, false), (false, true)] {
            let (mut state, mut publication) = guard_state(&config);
            state.combat.ledge_active = false;
            hold_spacing_with_rules(&mut state, &config,
                "[kirby.auto_react.roll]\nreaction='auto_roll:20:12'\nstart_delay=0\nactions='jab:1'\n");
            let menu = state.presentation.settings_menu.as_ref().unwrap();
            assert!(menu.auto_shield_active() && menu.rule_config().is_some());
            state.delivery.action_owner.set_l_mode_hold(Some(Owner::Spacing));
            let gate = PollGate { policy_buttons: MAPPER_L, fresh: true, manual_scope: true,
                native_grab: false, mash_stick: None };
            let mut step = snapshot(&config);
            step.policy.rules_on = true;
            step.policy.spacing_held = true;
            step.facts.ledge.guard_ready = guard_ready;
            step.facts.simple_readiness = [true; 3];
            let tools = ToolSamples { turbo_stick: None, pivot_stick: None,
                manual_context: Some(step.facts.manual_context), posture: Default::default(),
                damage: DamageStickSample { di_stick: None, sdi_stick: None, damage_stick: None } };
            let target = Opponent { id: 8, status: status::WAIT, situation: GROUND, position: [-8., 0.],
                vulnerable: true, attack_active: Some(false), actionable_in: Some(0.), ..Default::default() };
            for frame in 0..3 {
                let now = Instant::now();
                state.delivery.raw_seen = Some(now);
                state.delivery.raw_tick = 5 + frame;
                publication.tick = state.delivery.raw_tick;
                publication.snapshot.update = 1 + frame as u64;
                step.provenance.input_tick = publication.tick;
                step.provenance.id = publication.snapshot;
                step.provenance.completed = now;
                step.provenance.baseline_captured = now;
                step.policy.spacing_allowed = state.spacing_allowed();
                let own = GameplayContext { gameplay: true, held: true, status: status::WAIT,
                    situation: GROUND, facing: 1., motion_kind: 1, motion_frame: frame as f32, motion_rate: 1.,
                    can_act: true, can_control: true, can_forward_tilt: true, walk_stick: Some(0.6),
                    safe_ground: [true; 2], ..Default::default() };
                step.facts.ledge.guard_context = Some(own);
                step.facts.spacing_observation = Some((step.policy.analysis_settings.auto_spacing(6),
                    spacing_bodies::measured(own, target), Some(target)));
                step.counter = (frame == 1 && incoming).then_some(&observed);
                let mut targets = [None; 8];
                if frame > 0 {
                    targets[0] = Some(ObservedOpponent { id: 9, status: status::ESCAPE_F, situation: GROUND,
                        motion: 2, frame: frame as f32, rate: 1., position: [7., 0.], velocity: [0.; 2],
                        air_physics: None, vulnerable_in: Some(0.), actionable_in: Some(12.) });
                }
                step.facts.rule_observation = Some((own, targets, None));
                assert_eq!(decisions::evaluate(&mut state, step, &publication, 11, now), None);
                let pick = proposals::arbitrate_owner(&mut state, &gate, &tools);
                state.cancel_non_owner(pick.winner);
                let report = state.delivery.manual_overlay.get_or_insert_with(Default::default)
                    .apply_for_owner(pick.winner, ButtonTrace::default(), [0.; 2], 0, pick.selected);
                match frame {
                    0 => {
                        assert_eq!(pick.winner, Some(Owner::Spacing));
                        assert_eq!(report.buttons.pressed & MAPPER_A, MAPPER_A);
                        state.combat.spacing.acknowledge(publication.tick, MAPPED_ATTACK);
                    }
                    1 if incoming && guard_ready => {
                        assert_eq!(pick.winner, Some(Owner::Defense));
                        assert_eq!(pick.selected.requested, MAPPER_ZR);
                        assert_eq!(report.stick, [0.; 2]);
                    }
                    1 if incoming => {
                        assert_eq!(pick.winner, Some(Owner::Spacing));
                        assert_eq!(pick.selected.requested, 0);
                        assert_eq!(report.stick, [-0.6, 0.], "retreat from jab on the right");
                    }
                    1 => {
                        assert_eq!(pick.winner, Some(Owner::AutoReact));
                        assert_eq!(report.buttons.released & MAPPER_A, MAPPER_A);
                        assert_eq!(pick.selected.requested, 0);
                    }
                    _ => {
                        assert_eq!(pick.winner, Some(Owner::AutoReact));
                        assert_eq!(pick.target, Some(9));
                        assert_eq!(report.buttons.pressed & MAPPER_A, MAPPER_A);
                        assert_eq!(report.buttons.held & MAPPER_ZR, 0);
                    }
                }
            }
        }
    }

    #[test]
    fn held_spacing_pauses_walking_but_delivers_ready_pokes_over_manual_actions() {
        use kirby_assist_core::fighters::{fighter_kinds, native_states::{status, situation}};
        use kirby_assist_core::shared::observations::gameplay::Opponent;
        static CONFIG: OnceLock<Config> = OnceLock::new();
        let config = CONFIG.get_or_init(Config::default);
        let context = GameplayContext {
            gameplay: true, status: status::WAIT, situation: situation::GROUND,
            facing: 1., can_control: true, can_forward_tilt: true, can_up_tilt: true, can_down_tilt: true,
            walk_stick: Some(0.3), safe_ground: [true; 2], motion_kind: 1,
            motion_frame: 1., motion_rate: 1., ..Default::default()
        };
        let foe = Opponent {
            id: 8, status: status::WAIT, situation: situation::GROUND,
            position: [18., 0.], velocity: [0.; 2], vulnerable: true,
            vulnerable_in: Some(0.), actionable_in: Some(0.), attack_active: Some(false),
            ..Default::default()
        };
        for (target, expected_stick, attack, busy, safety) in [
            (None, [0.3, 0.], false, false, false),
            (Some(foe), [0.; 2], true, false, false),
            (Some(Opponent { position: [-30., 0.], ..foe }), [0.; 2], false, false, false),
            (Some(Opponent { status: status::ATTACK_S3, actionable_in: None, ..foe }), [-0.3, 0.], false, false, false),
            (Some(Opponent { status: status::ATTACK_S3, actionable_in: Some(18.), ..foe }), [0.; 2], true, false, false),
            (Some(Opponent { position: [8., 0.], ..foe }), [0.; 2], true, false, false),
            (Some(Opponent { position: [8., 0.], attack_active: Some(true), ..foe }), [-0.3, 0.], false, false, false),
            (None, [0.; 2], false, true, false),
            (None, [0.8, 0.], false, false, true),
        ] {
            for manual in [false, true] {
                let (mut state, _) = ready_state();
                hold_spacing(&mut state, config);
                let mut captured = snapshot(config);
                captured.policy.spacing_held = true;
                captured.policy.spacing_allowed = state.spacing_allowed();
                let own = if busy {
                    GameplayContext { status: status::ATTACK, can_control: false, ..context }
                } else {
                    GameplayContext { shield_threat: target.is_some_and(|e| e.attack_active == Some(true)), ..context }
                };
                captured.facts.spacing_observation = Some((
                    kirby_assist_core::assistance::auto_spacing::Config {
                        fighter_kind: fighter_kinds::LUCINA, ..Default::default()
                    }, target.map_or(own, |e| spacing_bodies::measured(own, e)), target,
                ));
                let hands_off = target.is_some_and(|e| e.position[0] < 0.);
                let axis = if hands_off { 0. } else { 1. };
                let physical = MAPPER_L
                    | if hands_off { 0 } else { MAPPER_LEFT_STICK_RIGHT | MAPPER_LEFT_STICK_UP }
                    | if manual { MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_ZR | MAPPER_RIGHT_STICK_DOWN } else { 0 };
                state.delivery.action_owner.observe_manual(physical, [axis, axis, 0., if manual { -1. } else { 0. }]);
                decisions::sample_spacing(&mut state, &captured, 5);
                let mut pad = controller::Controller {
                    current_buttons: physical,
                    left_stick_x: axis,
                    left_stick_y: axis,
                    right_stick_y: if manual { -1. } else { 0. },
                    right_trigger: 1.,
                    ..Default::default()
                };
                let frame = OverlayFrame {
                    controller: &mut pad, index: 0, config,
                    physical: ButtonTrace { held: physical, pressed: physical, ..Default::default() },
                    physical_stick: [axis, axis], physical_right_stick: [0., pad.right_stick_y],
                    physical_triggers: [0., 1.],
                };
                let gate = PollGate {
                    fresh: true, manual_scope: true, policy_buttons: physical,
                    native_grab: false, mash_stick: None,
                };
                let mut samples = manual_tools::sample_tools(&mut state, &frame, &gate);
                if safety {
                    samples.damage.di_stick = Some([0.8, 0.]);
                    samples.damage.damage_stick = samples.damage.di_stick;
                }
                let arbitration = proposals::arbitrate_owner(&mut state, &gate, &samples);
                assert_eq!(arbitration.winner, if safety { Some(Owner::Safety) }
                    else if busy || manual && !attack { None } else { Some(Owner::Spacing) });
                let menu = state.presentation.settings_menu.as_ref().unwrap();
                let mut prep = MapperPreparation {
                    menu_consumed: menu_button_reservation(true, menu.consumed, menu.builtin_consumed),
                    ..Default::default()
                };
                let request = overlay::compose_native_request(&gate, &samples, &arbitration, &prep);
                let report = overlay::apply_manual_overlay(&mut state, &frame, &request);
                unsafe {
                    overlay::commit_overlay(&frame, &request, &report, report.buttons, &mut prep);
                }
                if !busy && !safety && (!manual || attack) {
                    assert!(fully_owned(arbitration.selected.owned));
                    assert_eq!([pad.left_stick_x, pad.left_stick_y], expected_stick);
                    assert_eq!([pad.right_stick_x, pad.right_stick_y],
                        if !attack { [0.; 2] }
                        else if target.unwrap().position[0] == 8. { [0., 1.] }
                        else { [0., -1.] });
                    assert_eq!(pad.current_buttons & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_ZR
                        | MAPPER_LEFT_STICK_RIGHT | MAPPER_LEFT_STICK_UP | MAPPER_RIGHT_STICK_DOWN),
                        if attack { MAPPER_A } else { 0 });
                    assert_eq!(pad.right_trigger, 0.);
                } else if !safety {
                    assert_eq!([pad.left_stick_x, pad.left_stick_y], frame.physical_stick);
                    assert_eq!([pad.right_stick_x, pad.right_stick_y], frame.physical_right_stick);
                    assert_eq!(pad.current_buttons & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_ZR),
                        physical & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_ZR));
                    assert_eq!(pad.right_trigger, 1.);
                } else {
                    assert_eq!([pad.left_stick_x, pad.left_stick_y], expected_stick);
                    assert_eq!([pad.right_stick_x, pad.right_stick_y], [0.; 2]);
                    assert_eq!(pad.current_buttons & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_ZR), 0);
                    assert_eq!(pad.right_trigger, 0.);
                    assert!(fully_owned(arbitration.selected.owned));
                }
                unsafe { prep.restore.unwrap().restore(); }
                assert_eq!(pad.current_buttons, physical);
            }
        }
    }

    #[test]
    fn damage_jump_binding_delivers_one_pulse_and_preserves_di() {
        static CONFIG: OnceLock<Config> = OnceLock::new();
        let config = CONFIG.get_or_init(Config::default);
        let (mut state, _) = guard_state(config);
        state.combat.ledge_active = false;
        state.presentation.settings_menu.as_mut().unwrap().load_replay_bindings(
            6, "[kirby.dpad_up.jump]\nstart_delay=0\nactions='facing_input:x:0:0:1'\ndefault=true\n\
                [kirby.x.jump]\nstart_delay=0\nactions='facing_input:x:0:0:1'\ndefault=true\n",
        );
        let mut pad = controller::Controller::default();
        let mut previous = 0;
        for source in [MAPPER_DPAD_UP, MAPPER_X] {
            for (held, press, release) in [
                (0, false, false), (source, true, false), (source, false, true),
                (source, false, false), (0, false, false),
            ] {
                let menu = state.presentation.settings_menu.as_mut().unwrap();
                menu.input(settings_menu::MenuInput {
                    available: true,
                    gameplay: true,
                    bindings_blocked: true,
                    safety_jump: true,
                    fighter_kind: Some(6),
                    buttons: held,
                    physical: held,
                    layout: config.control_layout,
                    base: config.assist,
                    training: true,
                    ..Default::default()
                });
                let mut prep = MapperPreparation {
                    menu_consumed: menu_button_reservation(true, menu.consumed, menu.builtin_consumed),
                    ..Default::default()
                };
                let gate = PollGate { fresh: true, manual_scope: true, policy_buttons: menu.gameplay_buttons(),
                    native_grab: false, mash_stick: None };
                if press {
                    assert_ne!(gate.policy_buttons & MAPPER_X, 0);
                    assert_ne!(prep.menu_consumed & source, 0);
                }
                pad.current_buttons = held;
                let frame = OverlayFrame {
                    controller: &mut pad, index: 0, config,
                    physical: ButtonTrace { held, previous, pressed: held & !previous, released: previous & !held },
                    physical_stick: [0.; 2], physical_right_stick: [0.; 2], physical_triggers: [0.; 2],
                };
                previous = held;
                let mut samples = manual_tools::sample_tools(&mut state, &frame, &gate);
                let di = [0.8, 0.];
                samples.damage.di_stick = Some(di);
                samples.damage.damage_stick = Some(di);
                let winner = proposals::arbitrate_owner(&mut state, &gate, &samples);
                assert_eq!(winner.winner, Some(Owner::Safety));
                let request = overlay::compose_native_request(&gate, &samples, &winner, &prep);
                let manual = overlay::apply_manual_overlay(&mut state, &frame, &request);
                assert_eq!(manual.stick, di);
                assert_eq!(manual.buttons.pressed & MAPPER_X != 0, press);
                assert_eq!(manual.buttons.released & MAPPER_X != 0, release);
                assert_eq!(manual.manual_jump(), press);
                unsafe {
                    overlay::commit_overlay(&frame, &request, &manual, manual.buttons, &mut prep);
                    assert_eq!(pad.current_buttons & (MAPPER_X | MAPPER_DPAD_UP), if press { MAPPER_X } else { 0 });
                    prep.restore.unwrap().restore();
                }
                assert_eq!(pad.current_buttons, held);
            }
        }
    }

    #[test]
    fn tech_release_does_not_repress_a_held_shield_or_swallow_a_new_jump() {
        static CONFIG: OnceLock<Config> = OnceLock::new();
        let (mut state, _) = ready_state();
        let mut pad = controller::Controller::default();
        for (held, release, expected) in [
            (MAPPER_ZR, false, MAPPER_ZR),
            (MAPPER_ZR, true, 0),
            (MAPPER_ZR | MAPPER_X, false, MAPPER_X),
            (0, false, 0),
            (MAPPER_ZR, false, MAPPER_ZR),
        ] {
            pad.current_buttons = held;
            let frame = OverlayFrame {
                controller: &mut pad, index: 0, config: CONFIG.get_or_init(Config::default),
                physical: ButtonTrace { held, ..Default::default() },
                physical_stick: [0.; 2], physical_right_stick: [0.; 2], physical_triggers: [0.; 2],
            };
            let gate = PollGate { fresh: true, manual_scope: true, policy_buttons: held,
                native_grab: false, mash_stick: None };
            state.survival.tech_output = TechOutput { press: false, owns_guard: release };
            let samples = manual_tools::sample_tools(&mut state, &frame, &gate);
            let winner = proposals::arbitrate_owner(&mut state, &gate, &samples);
            assert_eq!(winner.winner, release.then_some(Owner::Safety));
            state.cancel_non_owner(winner.winner);
            let mut prep = MapperPreparation::default();
            let request = overlay::compose_native_request(&gate, &samples, &winner, &prep);
            let manual = overlay::apply_manual_overlay(&mut state, &frame, &request);
            assert_eq!(manual.manual_jump(), held & MAPPER_X != 0);
            unsafe {
                overlay::commit_overlay(&frame, &request, &manual, manual.buttons, &mut prep);
                assert_eq!(pad.current_buttons, expected);
                prep.restore.unwrap().restore();
            }
            assert_eq!(pad.current_buttons, held);
        }
    }
}

}

#[test]
fn shield_diagnostics_distinguish_recovery_competing_ownership_and_grab_wait() {
    use kirby_assist_core::assistance::controller::action_owner::Intent;
    let config = Config::default();
    let (mut state, _) = guard_state(&config);
    state.combat.ledge_active = false;
    state.delivery.trace.set_enabled(true);
    let mut step = shield_hit_snapshot(&config);
    step.facts.oos_context.as_mut().unwrap().shield_ready = false;
    decisions::sample_grab(&mut state, &step);
    assert_eq!(state.delivery.trace.training.waits[0], Some((Owner::OutOfShield, "shield recovery")));
    state.survival.oos.reset();
    let input = &mut state.delivery.action_owner;
    input.select(true, &[Intent::committed(Owner::AutoReact, true)]);
    input.acknowledge_action(Owner::AutoReact);
    decisions::sample_grab(&mut state, &step);
    assert_eq!(state.delivery.trace.training.waits[0], Some((Owner::OutOfShield, Owner::AutoReact.label())));
    state.delivery.action_owner.set_grab_wait(true);
    decisions::sample_grab(&mut state, &step);
    assert_eq!(state.delivery.trace.training.waits[0], Some((Owner::OutOfShield, "waiting for Catch")));
    assert_eq!(state.delivery.trace.records().count(), 0);
}

#[test]
fn idle_mapper_preserves_a_measured_threat_until_guard_becomes_ready() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config::default();
    let (mut state, _) = guard_state(&config);
    state.delivery.trace.set_enabled(true);
    let mut step = snapshot(&config);
    step.policy.analysis_settings.0[kirby_assist_core::config::fighter::SHIELD_HOLD] = Some(4.);
    for (frame, ready) in [(1., false), (2., false), (3., true)] {
        let own = GameplayContext {
            status: if ready { status::WAIT } else { status::LANDING },
            situation: GROUND, motion_kind: 1, motion_frame: frame, motion_rate: 1.,
            ..Default::default()
        };
        step.facts.ledge.guard_ready = ready;
        step.facts.ledge.guard_threat = frame == 1.;
        decisions::sample_defensive_guard(&mut state, &step, &own);
        assert_eq!(state.survival.guard.output().requested == MAPPER_ZR, ready);
        assert_eq!(state.delivery.trace.training.waits[0], Some((Owner::Defense, "shield not ready")));
        if !ready {
            state.cancel_non_owner(None);
        }
    }
}

#[test]
fn ledge_block_keeps_its_own_followup_through_passive_shieldstun() {
    ledge_block_case(-1.14, 0., true);
    // Mario at the first actionable Guard poll in Switch2 matches 10 and 11.
    ledge_block_case(1.54, -0.529, true);
    ledge_block_case(2.01, -0.529, true);
    ledge_block_case(5., -0.1, false);
}

fn ledge_block_case(offset: f32, velocity: f32, rear: bool) {
    use kirby_assist_core::fighters::{fighter_profiles::presets::PresetSlot, native_states::status};
    use kirby_assist_core::shared::{native_input::*, observations::gameplay::Opponent};
    use kirby_assist_core::sequence_config::Catalog;
    let mut config = Config::default();
    config.assist.enabled = true;
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.all_profiles().next().unwrap();
    config.assist = profile.apply(config.assist);
    let catalog = Catalog::parse_fighter_toml(&format!(
        "[{}.attack.response]\nstart_delay=0\nactions='shield_until_block:30,if_facing_opponent,grab,else_facing,opponent_input:a+x:0:0:1,end_facing'\n",
        profile.name
    ), profile.name).unwrap();
    config.assist.sequence_overrides[PresetSlot::Attack as usize] =
        Some(catalog.find(profile.fighter_kind, PresetSlot::Attack, "response").unwrap());
    let (mut state, _) = ready_state();
    state.session_route.fighter_kind = Some(profile.fighter_kind);
    state.combat.ledge_active = true;
    let mut step = snapshot(&config);
    step.fighter_kind = profile.fighter_kind;
    step.policy.oos_enabled = true;
    let mut enemy = Opponent { id: 8, status: status::CLIFF_ATTACK,
        previous_status: status::CLIFF_WAIT, position: [4., 0.], ..Default::default() };
    for (tick, status) in [status::WAIT, status::GUARD_ON, status::GUARD_DAMAGE,
        status::GUARD_DAMAGE, status::GUARD].into_iter().enumerate()
    {
        let stopped = tick == 2;
        step.policy.self_shielded = tick > 0;
        step.own.native.status = status;
        step.own.native.stopped = stopped;
        step.tech_obs.assessment.status = status;
        let mut ctx = GameplayContext {
            gameplay: true, status, facing: 1., stopped, motion_kind: 1, motion_rate: 1.,
            motion_frame: tick as f32, can_grab: tick == 4 && !rear, ..Default::default()
        };
        if tick == 4 {
            enemy.position[0] = offset;
            enemy.velocity[0] = velocity;
        }
        step.facts.oos_context = Some(kirby_assist_core::assistance::out_of_shield::Context {
            object: 7, kind: profile.fighter_kind, status, motion: 1, frame: tick as f32, rate: 1.,
            grounded: true, stopped, position: [0.; 2], facing: 1., shield_ready: tick == 4,
            can_grab: tick == 4, can_jump: tick == 4, can_up_smash: false, can_up_special: false, threatened: false,
        });
        decisions::sample_ledge_response(&mut state, &step, &mut ctx, Some(enemy), false, tick as i64);
        decisions::admit_automatic(&mut state, &step);
        decisions::sample_grab(&mut state, &step);
        let ledge = state.combat.ledge.output();
        assert_ne!(ledge.requested & MAPPER_ZR, 0, "{tick}");
        assert_eq!(state.survival.oos.output().owned, 0, "{tick}");
        if tick == 4 && rear {
            assert_ne!(ledge.requested & MAPPER_A, 0);
            assert_ne!(ledge.requested & SEQUENCE_JUMP_BUTTONS, 0);
        } else if tick == 4 {
            assert_ne!(ledge.requested & SEQUENCE_GRAB_BUTTONS, 0);
        }
    }
}

#[test]
fn shieldstun_without_a_target_scan_releases_on_first_safe_guard_update() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config::default();
    let (mut state, _) = guard_state(&config);
    let mut step = snapshot(&config);
    step.policy.oos_enabled = true;
    step.policy.self_shielded = true;
    step.own.native.status = status::GUARD_DAMAGE;
    step.own.native.situation = GROUND;
    step.own.native.shield_stun_frames = Some(2);
    step.facts.rule_observation = None;
    step.facts.oos_context = Some(kirby_assist_core::assistance::out_of_shield::Context {
        object: 7, kind: 6, status: status::GUARD_DAMAGE, motion: 1, frame: 4., rate: 1.,
        grounded: true, stopped: false, position: [0.; 2], facing: 1., shield_ready: false,
        can_grab: false, can_jump: false, can_up_smash: false, can_up_special: false, threatened: false,
    });
    decisions::sample_grab(&mut state, &step);
    assert_eq!(state.survival.oos.output().requested, MAPPER_ZR);
    assert!(state.survival.oos.passive_guard());

    // Kirby vs Link, updates 2003–2005. The first actionable GUARD
    // must relinquish the button for GUARD_OFF on the next update.
    step.own.native.status = status::GUARD;
    step.own.native.shield_stun_frames = Some(0);
    let shield = step.facts.oos_context.as_mut().unwrap();
    shield.status = status::GUARD;
    shield.shield_ready = true;
    decisions::sample_grab(&mut state, &step);
    assert_eq!(state.survival.oos.output().requested, 0);
    assert!(!state.survival.oos.passive_guard());
}

#[test]
fn down_tilt_tap_survives_only_a_verified_ground_turn_transition() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::shared::native_input::MAPPER_A;
    for profile in FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
        for facing in [-1., 1.] {
            for next in [Some(status::TURN), Some(status::DAMAGE), None] {
                let (mut state, _) = ready_state();
                state.session_route.fighter_kind = Some(kind);
                let settings = kirby_assist_core::assistance::posture::TiltSettings { down: true, ..Default::default() };
                let pose = ManualContext { status: status::WAIT, situation: situation::GROUND,
                    motion: 1, frame: 2., rate: 1., stopped: false, facing: -facing };
                let turn = state.combat.tilt_turn.sample(5, settings, true, Default::default(),
                    [0.; 2], [0., -1.], Some(facing), pose).unwrap();
                assert_eq!(turn.requested, 0);
                state.interrupt_transition(next);
                assert!(state.delivery.request_seen.is_none());
                let turned = ManualContext { status: status::TURN, facing, ..pose };
                let attack = state.combat.tilt_turn.sample(7, settings, true, Default::default(),
                    [0.; 2], [0.; 2], Some(facing), turned);
                if next == Some(status::TURN) {
                    let attack = attack.unwrap();
                    assert_eq!(attack.requested, MAPPER_A);
                    assert_eq!(attack.stick, Some([0., -0.6]));
                } else {
                    assert!(attack.is_none());
                }
            }
        }
    }
}

#[test]
fn changing_idle_preserves_only_the_measured_action_until_confirmed_startup() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::shared::native_input::{MAPPED_GUARD, MAPPED_GUARD_HOLD, MAPPED_CATCH};
    let config = Config::default();
    for (buttons, expected) in [(MAPPED_GUARD, status::GUARD_ON),
        (MAPPED_GUARD_HOLD, status::GUARD_ON), (MAPPED_CATCH, status::CATCH)] {
        for (next, startup, measured) in [(expected, expected, 6), (status::DAMAGE, expected, 0),
            (expected, status::DAMAGE, 0)] {
            let (mut state, _) = ready_state();
            let mut step = snapshot(&config);
            let pose = ManualContext { situation: GROUND, status: status::WAIT, motion: 1,
                frame: 1., rate: 1., stopped: false, facing: 1. };
            for (frame, mapped) in [(1., buttons), (1., 0), (7., 0)] {
                step.facts.manual_context = ManualContext { frame, ..pose };
                decisions::publish_manual_context(&mut state, &step);
                state.observe_manual_jump(false, mapped);
            }
            state.delivery.evaluated_snapshot = Some(BASELINE);
            let changing = api::Baseline {
                generation: BASELINE.generation, update: BASELINE.update + 1, local: BASELINE.local,
                kind: 6, situation: GROUND, status: status::WAIT, changing: 1, has_next: 1,
                next_status: next, ..Default::default()
            };
            for invalid in [
                api::Baseline { has_next: 0, ..changing },
                api::Baseline { stopped: 1, ..changing },
                api::Baseline { captured: 1, ..changing },
                api::Baseline { update: 4, ..changing },
                api::Baseline { generation: 2, ..changing },
                api::Baseline { local: 8, ..changing },
            ] {
                assert_eq!(state.verified_transition(&invalid, 7, false), None);
            }
            let transition = state.verified_transition(&changing, 7, false);
            assert_eq!(transition, (next == expected).then_some(next));
            state.interrupt_transition(transition);
            assert_eq!(state.delivery.delay.effective(0), 0);
            assert!(state.combat.manual_context.is_none());
            step.facts.manual_context = ManualContext { status: startup, frame: 0., ..pose };
            decisions::publish_manual_context(&mut state, &step);
            assert_eq!(state.delivery.delay.effective(0), measured);
            state.session_route.human_routes[0] = Some((7, Instant::now()));
            let next_id = SnapshotId { update: changing.update + 2, ..BASELINE };
            let (resolved, ..) = resolve_observation_setup(&mut state, 0, next_id, 6, status::WAIT,
                Config { sequence_input_delay_frames: 2, ..config }).unwrap();
            assert_eq!(resolved.sequence_input_delay_frames, measured.max(2));
        }
    }
}

#[test]
fn first_idle_guard_or_catch_calibrates_only_on_matching_startup() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::shared::native_input::{MAPPED_GUARD, MAPPED_CATCH};
    for (button, next, expected) in [(MAPPED_GUARD, status::GUARD_ON, 6),
        (MAPPED_CATCH, status::CATCH, 6), (MAPPED_GUARD, status::CATCH, 0),
        (MAPPED_GUARD | MAPPED_CATCH, status::GUARD_ON, 0)] {
        let (mut state, _) = ready_state();
        let config = Config::default();
        let mut step = snapshot(&config);
        for frame in 0..=7 {
            step.facts.manual_context = ManualContext { situation: situation::GROUND, motion: 1,
                status: if frame == 7 { next } else { status::WAIT },
                frame: (frame % 7) as f32, rate: 1., stopped: false, facing: 1. };
            decisions::publish_manual_context(&mut state, &step);
            for _ in 0..3 { state.observe_manual_jump(false, if frame == 0 { button } else { 0 }); }
        }
        assert_eq!(state.delivery.delay.effective(0), expected);
    }
}

#[test]
fn immediate_threat_takes_priority_while_jump_is_still_grounded_and_guard_is_legal() {
    use kirby_assist_core::shared::native_input::MAPPED_JUMP;
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    let config = Config::default();
    let (mut state, _) = guard_state(&config);
    let mut step = snapshot(&config);
    step.facts.ledge.guard_threat = true;
    step.facts.ledge.guard_ready = true;
    for frame in 0..7 {
        let context = GameplayContext { gameplay: true, situation: GROUND, status: status::WAIT,
            motion_kind: 1, motion_frame: frame as f32, motion_rate: 1., ..Default::default() };
        step.facts.manual_context = ManualContext { situation: GROUND, status: status::WAIT,
            motion: 1, frame: frame as f32, rate: 1., stopped: false, facing: 1. };
        decisions::publish_manual_context(&mut state, &step);
        state.observe_manual_jump(frame < 2, if frame < 2 { MAPPED_JUMP } else { 0 });
        decisions::sample_defensive_guard(&mut state, &step, &context);
        assert!(state.combat.manual_jump_fence.pending());
        assert!(state.survival.guard.guarding());
    }
}

fn swing_sample(frame: f32, rate: f32, active: bool) -> kirby_assist_core::assistance::autopilot_guard::CounterFrame {
    use kirby_assist_core::assistance::autopilot_guard::{
        CounterFrame, CounterMove, CounterSample, Hitbox,
    };
    use kirby_assist_core::shared::observations::{trajectory::Motion, projectile_geometry::BodyBounds};
    use kirby_assist_core::fighters::native_states::situation::GROUND;
    let root = Motion { position: [10., 0.], velocity: [0.; 2], air: None };
    let key = CounterMove { source: 3, kind: 2, status: 400, motion: 1234, facing: -1.,
        scale: 1., situation: GROUND, defender_situation: GROUND };
    CounterFrame {
        defender: Some((Motion { position: [0.; 2], ..root },
            BodyBounds { origin: [0.; 3], dimensions: [1., 3., 1.] })),
        attacks: vec![CounterSample { key, body: None, rate, frame, root, depth: 0.,
            hits: if active { vec![(Hitbox { start: [0., 1., 0.], end: [0., 1., 0.],
                radius: 1., velocity: [0.; 2] }, false)] } else { vec![] } }],
    }
}

#[test]
fn confirmed_inactivity_retires_only_the_disproved_swing() {
    use kirby_assist_core::assistance::autopilot_guard::{CounterFrame, CounterHistory};
    let mut history = CounterHistory::new();
    for start in [18., 32.] {
        history.observe(&swing_sample(start - 1., 1., false), true);
        history.observe(&swing_sample(start, 1., true), true);
    }
    let approach = swing_sample(10., 1., false);
    // A dropped sample or a different playback rate supplies no contrary evidence.
    history.observe(&CounterFrame::default(), true);
    history.observe(&swing_sample(18., 1.5, false), true);
    assert_eq!(history.observe(&approach, true), Some((3, 8.)));
    let mut inactive = swing_sample(18., 1., false);
    inactive.defender = None;
    history.observe(&inactive, false);
    assert_eq!(history.observe(&approach, true), Some((3, 22.)));
    history.observe(&swing_sample(32., 1., false), true);
    assert_eq!(history.observe(&approach, true), None);
    history.observe(&swing_sample(17., 1., false), true);
    history.observe(&swing_sample(18., 1., true), true);
    assert_eq!(history.observe(&approach, true), Some((3, 8.)));
}

#[test]
fn uncatalogued_swing_requires_an_observed_start_and_matching_playback() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    let sample = swing_sample;
    let mut history = CounterHistory::new();
    history.observe(&sample(2., 1.5, false), true);
    history.observe(&sample(15., 1.5, true), true);
    assert_eq!(history.observe(&sample(3., 1.5, false), true), None);
    for start in [15., 33.] {
        history.observe(&sample(start - 1.5, 1.5, false), true);
        history.observe(&sample(start, 1.5, true), true);
        assert_eq!(history.observe(&sample(start - 12., 1., false), true), None);
        assert_eq!(history.observe(&sample(start - 12., 1.5, false), true), Some((3, 8.)));
    }
    assert_eq!(history.observe(&sample(3., 1.5, false), true), Some((3, 8.)));
    // A learned unblockable capsule must never request shield.
    assert_eq!(history.observe(&sample(3., 1.5, false), false), None);
}

#[test]
fn learned_startup_can_guard_without_a_counter_binding_and_defers_a_shield_grab() {
    use kirby_assist_core::assistance::autopilot_guard::{
        CounterFrame, CounterMove, CounterSample, Hitbox, IncomingAssessment,
    };
    use kirby_assist_core::shared::observations::{trajectory::Motion, projectile_geometry::BodyBounds};
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config::default();
    let (mut state, publication) = guard_state(&config);
    state.combat.ledge_active = false;
    let mut step = snapshot(&config);
    let attack = |frame, hits| {
        let key = CounterMove { source: 8, kind: 2, status: status::ATTACK_LW3,
            motion: 4, facing: -1., scale: 1., situation: GROUND, defender_situation: GROUND };
        let root = Motion { position: [8., 0.], velocity: [0.; 2], air: None };
        CounterFrame { defender: Some((Motion { position: [0.; 2], ..root },
            BodyBounds { origin: [0.; 3], dimensions: [1., 3., 1.] })),
            attacks: vec![CounterSample { key, body: None, rate: 1., frame, root, depth: 0., hits }] }
    };
    let hit = Hitbox { start: [0., 1., 0.], end: [0., 1., 0.], radius: 1., velocity: [0.; 2] };
    state.survival.counter_history.observe(&attack(6., vec![]), false);
    state.survival.counter_history.observe(&attack(7., vec![(hit, true)]), false);
    let upcoming = attack(2., vec![]);
    step.counter = Some(&upcoming);
    step.policy.oos_enabled = true;
    step.policy.self_shielded = true;
    step.own.native.status = status::GUARD_DAMAGE;
    step.own.native.shield_stun_frames = Some(0);
    step.facts.ledge.guard_assessment = IncomingAssessment::Clear;
    step.facts.ledge.guard_ready = true;
    step.facts.ledge.guard_context = Some(GameplayContext { status: status::GUARD, situation: GROUND,
        motion_kind: 1, motion_rate: 1., motion_frame: 2., ..Default::default() });
    step.facts.oos_context = Some(kirby_assist_core::assistance::out_of_shield::Context {
        object: 7, kind: 6, status: status::GUARD, motion: 1, frame: 2., rate: 1.,
        grounded: true, stopped: false, position: [0.; 2], facing: 1., shield_ready: true,
        can_grab: true, can_jump: false, can_up_smash: false, can_up_special: false, threatened: false,
    });
    assert_eq!(decisions::evaluate(&mut state, step, &publication, 11, Instant::now()), None);
    assert_eq!(state.survival.guard.output().requested, MAPPER_ZR);
    assert!(!state.survival.counter_press);
    assert!(state.survival.oos.passive_guard());
}

#[test]
fn first_seen_guard_and_counter_use_native_startup_and_projected_measured_bodies() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    use kirby_assist_core::fighters::{fighter_data, native_states::status};
    use kirby_assist_core::shared::observations::projectile_geometry::BodyBounds;
    let mut checked = 0;
    for fighter in fighter_data::all() {
        let Some(tilt) = fighter_data::named_move(fighter.kind, "Forward Tilt") else { continue };
        let Some(&motion) = tilt.motions.first() else { continue };
        if fighter.move_for_motion(motion).is_none() || !tilt.has_damage_data() { continue; }
        let Some(first) = tilt.active.iter().map(|s| s.native_frames().start).min_by(f32::total_cmp) else { continue };
        if first < 2. { continue; }
        let mut sample = swing_sample(first - 2., 1., false);
        let a = &mut sample.attacks[0];
        a.key.kind = fighter.kind;
        a.key.motion = motion;
        a.key.status = status::ATTACK_S3;
        a.root.velocity = [-1., 0.];
        a.body = Some(BodyBounds { origin: [10., 0., 0.], dimensions: [4., 6., 1.] });
        let mut h = CounterHistory::new();
        assert_eq!(h.observe(&sample, false), Some((3, 2.)), "shield {}", fighter.name);
        assert_eq!(h.observe(&sample, true), Some((3, 2.)), "{}", fighter.name);
        sample.attacks[0].key.facing = 1.;
        // Stay behind the opponent throughout even long active windows.
        sample.attacks[0].root.velocity = [0.; 2];
        sample.attacks[0].body.as_mut().unwrap().origin[0] = 8.;
        assert_eq!(h.observe(&sample, true), None);
        sample.attacks[0].key.facing = -1.;
        sample.attacks[0].root.velocity = [1., 0.];
        assert_eq!(h.observe(&sample, true), None);
        sample.attacks[0].root.velocity = [-1., 0.];
        sample.attacks[0].depth = 20.;
        assert_eq!(h.observe(&sample, true), None);
        checked += 1;
    }
    assert!(checked > 20);
}

fn jab_startup() -> kirby_assist_core::assistance::autopilot_guard::CounterFrame {
    use kirby_assist_core::fighters::{fighter_kinds::MARIO, native_states::status};
    use kirby_assist_core::shared::observations::projectile_geometry::BodyBounds;
    let mut frame = swing_sample(0., 1., false);
    let attack = &mut frame.attacks[0];
    attack.key.kind = MARIO;
    attack.key.status = status::ATTACK;
    attack.key.motion = kirby_assist_core::shared::timing::motion_hash("attack_11");
    attack.body = Some(BodyBounds { origin: [10., 0., 0.], dimensions: [3., 5., 1.] });
    attack.root.velocity[0] = -1.;
    frame.defender.as_mut().unwrap().0.velocity[0] = 1.;
    frame
}

#[test]
fn first_seen_jab_enters_reach_between_frames_and_guard_sends_zr() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config::default();
    let (mut state, publication) = guard_state(&config);
    state.combat.ledge_active = false;
    let observed = jab_startup();
    for counter in [false, true] {
        assert_eq!(CounterHistory::new().observe(&observed, counter), Some((3, 1.5)));
    }
    let mut step = snapshot(&config);
    step.counter = Some(&observed);
    step.facts.ledge.guard_ready = true;
    step.facts.ledge.guard_context = Some(GameplayContext { status: status::WAIT, situation: GROUND,
        motion_kind: 1, motion_rate: 1., motion_frame: 2., ..Default::default() });
    decisions::evaluate(&mut state, step, &publication, 11, Instant::now());
    assert_eq!(state.survival.guard.output().requested, MAPPER_ZR);
    let mut miss = jab_startup();
    miss.defender.as_mut().unwrap().0.velocity[0] = 0.;
    // Now the fighters reach the boundary exactly as the jab expires.
    let mut history = CounterHistory::new();
    assert_eq!(history.observe(&miss, false), None);
    miss.attacks[0].rate = 0.5;
    assert_eq!(history.observe(&miss, false), Some((3, 3.)));
    miss.attacks[0].key.status = status::SPECIAL_N;
    assert_eq!(history.observe(&miss, true), None);
}

#[test]
fn predicted_air_spacing_pressure_respects_the_short_air_lead() {
    use kirby_assist_core::fighters::native_states::situation::AIR;
    use kirby_assist_core::shared::observations::gameplay::AirPhysics;
    let config = Config::default();
    let (mut state, _) = guard_state(&config);
    let mut step = snapshot(&config);
    step.own.native.situation = AIR;
    let mut frame = jab_startup();
    frame.defender.as_mut().unwrap().0.air = AirPhysics::new(0.08, 2.);
    frame.attacks[0].key.defender_situation = AIR;
    step.counter = Some(&frame);
    step.own.sequence_input_delay = 0.;
    assert_eq!(decisions::sample_counter(&mut state, &step), None);
    step.own.sequence_input_delay = 1.;
    assert_eq!(decisions::sample_counter(&mut state, &step), Some(3));
}

#[test]
fn learned_capsule_tracks_both_speeds_only_within_the_sampled_frame() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    let mut history = CounterHistory::new();
    history.observe(&swing_sample(4., 1., false), false);
    let mut active = swing_sample(5., 1., true);
    let (hit, shieldable) = &mut active.attacks[0].hits[0];
    *shieldable = true;
    hit.start[0] = 7.;
    hit.end = hit.start;
    history.observe(&active, false);
    let mut startup = swing_sample(3., 1., false);
    startup.attacks[0].root.velocity[0] = -1.;
    startup.defender.as_mut().unwrap().0.velocity[0] = 1.;
    for counter in [true, false] {
        assert_eq!(history.observe(&startup, counter), Some((3, 2.5)));
    }
    startup.defender.as_mut().unwrap().0.velocity[0] = 0.;
    assert_eq!(history.observe(&startup, true), None);
}

#[test]
fn a_different_playback_rate_does_not_veto_a_fresh_jab_estimate() {
    use kirby_assist_core::assistance::autopilot_guard::{CounterHistory, Hitbox};
    let mut history = CounterHistory::new();
    let mut active = jab_startup();
    active.attacks[0].frame = 1.;
    active.attacks[0].hits.push((Hitbox { start: [50., 1., 0.], end: [50., 1., 0.],
        radius: 1., velocity: [0.; 2] }, true));
    history.observe(&active, false);
    let mut startup = jab_startup();
    for counter in [false, true] {
        startup.attacks[0].rate = 1.;
        assert_eq!(history.observe(&startup, counter), None);
        startup.attacks[0].rate = 0.5;
        assert_eq!(history.observe(&startup, counter), Some((3, 2.)));
    }
}

#[test]
fn slow_learned_swing_covers_the_rest_of_its_animation_frame_only() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    let mut history = CounterHistory::new();
    history.observe(&swing_sample(4.5, 0.5, false), false);
    let mut active = swing_sample(5., 0.5, true);
    let (hit, shieldable) = &mut active.attacks[0].hits[0];
    *shieldable = true;
    hit.start[0] = 9.;
    hit.end = hit.start;
    history.observe(&active, false);
    let mut startup = swing_sample(4., 0.5, false);
    startup.attacks[0].root.velocity[0] = -2.;
    for counter in [false, true] {
        assert_eq!(history.observe(&startup, counter), Some((3, 3.5)));
        startup.attacks[0].root.position[0] += 1.;
        assert_eq!(history.observe(&startup, counter), None);
        startup.attacks[0].root.position[0] -= 1.;
    }
}

#[test]
fn learned_unblockable_and_measured_miss_override_first_seen_estimate() {
    use kirby_assist_core::assistance::autopilot_guard::{CounterHistory, Hitbox};
    for (x, counter) in [(0., Some((3, 1.))), (50., None)] {
        let mut history = CounterHistory::new();
        let mut startup = jab_startup();
        startup.attacks[0].root.velocity = [0.; 2];
        startup.defender.as_mut().unwrap().0.velocity = [0.; 2];
        startup.attacks[0].body.as_mut().unwrap().dimensions[0] = 5.;
        assert_eq!(history.observe(&startup, false), Some((3, 1.)));
        let mut active = jab_startup();
        active.attacks[0].frame = 1.;
        active.attacks[0].hits.push((Hitbox { start: [x, 1., 0.], end: [x, 1., 0.],
            radius: 1., velocity: [0.; 2] }, false));
        history.observe(&active, false);
        assert_eq!(history.observe(&startup, false), None);
        assert_eq!(history.observe(&startup, true), counter);
    }
}

#[test]
fn an_existing_shield_respects_the_learned_return_swing() {
    use kirby_assist_core::assistance::autopilot_guard::{CounterHistory, IncomingAssessment};
    use kirby_assist_core::fighters::{fighter_kinds::MARIO, native_states::status};
    let swing = |frame, active| {
        let mut sample = swing_sample(frame, 1., active);
        let key = &mut sample.attacks[0].key;
        key.kind = MARIO;
        key.status = status::ATTACK_LW4;
        key.motion = kirby_assist_core::shared::timing::motion_hash("attack_lw4");
        sample
    };
    let incoming = IncomingAssessment::ObservedGeometry { source: Some(3), time: Some(0.), hit: true };
    for (x, shieldable, expected) in [(0., true, Some(3)), (50., true, None), (0., false, None)] {
        let mut history = CounterHistory::new();
        let mut second = swing(13., true);
        let (hit, blockable) = &mut second.attacks[0].hits[0];
        hit.start[0] = x;
        hit.end = hit.start;
        *blockable = shieldable;
        history.observe(&second, false);
        history.guard_followup(Some(&swing(4., true)), incoming, true, false, 5.);
        let gap = swing(10., false);
        let predicted = history.observe(&gap, false).map(|(source, _)| source);
        let bridge = history.guard_followup(Some(&gap), IncomingAssessment::Clear, true, false, 5.);
        assert_eq!(predicted.or(bridge), expected, "x={x}, shieldable={shieldable}");
    }
}

#[test]
fn shield_bridges_only_the_same_measured_multi_hit_and_releases_after_the_last_swing() {
    use kirby_assist_core::assistance::autopilot_guard::{CounterHistory, IncomingAssessment};
    use kirby_assist_core::fighters::fighter_data;
    let mut checked = 0;
    for fighter in fighter_data::all() {
        for data in &fighter.moves {
            let Some(&motion) = data.motions.first() else { continue };
            if !data.has_damage_data() || fighter.move_for_motion(motion).is_none() { continue; }
            let Some(pair) = data.active.windows(2).find(|p| p[1].first > p[0].last + 1) else { continue };
            let mut sample = swing_sample(pair[0].native_frames().start, 1., false);
            sample.attacks[0].key.kind = fighter.kind;
            sample.attacks[0].key.motion = motion;
            let mut h = CounterHistory::new();
            let clear = IncomingAssessment::Clear;
            let hit = IncomingAssessment::ObservedGeometry { source: Some(3), time: Some(0.), hit: true };
            assert_eq!(h.guard_followup(Some(&sample), clear, true, false, 10.), None);
            h.guard_followup(Some(&sample), hit, true, false, 10.);
            h.guard_followup(None, clear, true, true, 10.);
            sample.attacks[0].frame = pair[1].native_frames().start - 1.;
            assert_eq!(h.guard_followup(Some(&sample), clear, true, false, 10.), Some(3));
            sample.attacks[0].frame = f32::from(data.last_active().unwrap());
            assert_eq!(h.guard_followup(Some(&sample), clear, true, false, 10.), None);
            sample.attacks[0].frame = pair[0].native_frames().start;
            h.guard_followup(Some(&sample), hit, true, false, 10.);
            sample.attacks[0].key.source = 4;
            assert_eq!(h.guard_followup(Some(&sample), clear, true, false, 10.), None);
            checked += 1;
        }
    }
    assert!(checked > 0);
}

#[test]
fn counter_anticipates_angled_attacks_specials_and_gaps_before_learning() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    use kirby_assist_core::fighters::{fighter_kinds::MARIO, native_states::status};
    use kirby_assist_core::shared::{timing::motion_hash, observations::projectile_geometry::BodyBounds};
    for (status, motion, frame, eta) in [
        (status::ATTACK_S3, "attack_s3_hi", 0., Some(4.)),
        (status::ATTACK_S4_START, "attack_s4_lw", 0., Some(14.)),
        (status::ATTACK_S4_HOLD, "attack_s4_s", 0., None),
        (status::ATTACK_LW4, "attack_lw4", 7., Some(6.)),
        (status::ATTACK_LW4, "attack_lw4", 14., None),
        (status::SPECIAL_S, "special_s", 0., Some(11.)),
        (status::SPECIAL_HI, "special_hi", 0., Some(2.)),
        (status::SPECIAL_LW, "special_lw", 0., None),
        (status::WAIT, "special_s", 0., None),
        (status::SPECIAL_S, "special_s_end", 0., None),
    ] {
        let mut sample = swing_sample(frame, 1., false);
        let a = &mut sample.attacks[0];
        a.key.kind = MARIO;
        a.key.status = status;
        a.key.motion = motion_hash(motion);
        a.body = Some(BodyBounds { origin: [10., 0., 0.], dimensions: [5., 5., 1.] });
        let mut history = CounterHistory::new();
        assert_eq!(history.observe(&sample, true), eta.map(|t| (3, t)), "{motion} {frame}");
        sample.attacks[0].body.as_mut().unwrap().origin[0] = 40.;
        assert_eq!(history.observe(&sample, true), None, "out of range {motion}");
    }
}

#[test]
fn shield_predicts_angled_strikes_and_a_later_swing_after_a_miss() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    use kirby_assist_core::fighters::{fighter_kinds::MARIO, native_states::status};
    use kirby_assist_core::shared::{timing::motion_hash, observations::projectile_geometry::BodyBounds};
    for (status, motion, frame, eta) in [
        (status::ATTACK_S3, "attack_s3_hi", 0., Some((3, 4.))),
        (status::ATTACK_S4, "attack_s4_lw", 11., Some((3, 3.))),
        (status::ATTACK_S4_HOLD, "attack_s4_s", 0., None),
        (status::ATTACK_LW4, "attack_lw4", 2., None),
        (status::ATTACK_LW4, "attack_lw4", 10., Some((3, 3.))),
        (status::ATTACK_LW4, "attack_lw4", 14., None),
    ] {
        let mut sample = swing_sample(frame, 1., false);
        let attack = &mut sample.attacks[0];
        attack.key.kind = MARIO;
        attack.key.status = status;
        attack.key.motion = motion_hash(motion);
        attack.body = Some(BodyBounds { origin: [10., 0., 0.], dimensions: [5., 5., 1.] });
        let mut history = CounterHistory::new();
        if status == status::ATTACK_LW4 {
            // The first swing was sampled between chart frames and missed.
            let mut first = swing_sample(3.5, 1., false);
            first.attacks[0].key = attack.key;
            history.observe(&first, false);
            first.attacks[0].frame = 4.5;
            let hit = kirby_assist_core::assistance::autopilot_guard::Hitbox {
                start: [40., 1., 0.], end: [40., 1., 0.], radius: 1., velocity: [0.; 2],
            };
            first.attacks[0].hits.push((hit, true));
            history.observe(&first, false);
        }
        assert_eq!(history.observe(&sample, false), eta, "{motion} {frame}");
        sample.attacks[0].body.as_mut().unwrap().origin[0] = 40.;
        assert_eq!(history.observe(&sample, false), None);
    }
}

#[test]
fn shield_and_counter_use_measured_disjoint_reach_without_treating_the_root_as_a_hitbox() {
    use kirby_assist_core::assistance::autopilot_guard::CounterHistory;
    use kirby_assist_core::fighters::{fighter_kinds::KIRBY, native_states::status};
    use kirby_assist_core::shared::{timing::motion_hash, observations::projectile_geometry::BodyBounds};
    let mut sample = swing_sample(0., 1., false);
    let attack = &mut sample.attacks[0];
    attack.key.kind = KIRBY;
    attack.key.status = status::ATTACK_LW3;
    attack.key.motion = motion_hash("attack_lw3");
    attack.root.position[0] = 18.;
    attack.body = Some(BodyBounds { origin: [18., 0., 0.], dimensions: [3., 6., 1.] });
    let mut history = CounterHistory::new();
    assert_eq!(history.observe(&sample, false), Some((3, 3.)));
    assert_eq!(history.observe(&sample, true), Some((3, 3.)));
    sample.attacks[0].key.facing = 1.;
    assert_eq!(history.observe(&sample, false), None);
    assert_eq!(history.observe(&sample, true), None);
    sample.attacks[0].key.facing = -1.;
    sample.attacks[0].depth = 20.;
    assert_eq!(history.observe(&sample, true), None);
}
