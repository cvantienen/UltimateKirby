//! Compile and exercise production snapshot evaluation without native readers.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::live_input::{LiveConfig as Config, RawAutoControls};
use kirby_assist_core::manual_controls::{
    DashPivotAssist, ManualContext, ManualOverlay, TurboState,
};
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::policies::ledge_trump::LedgeTrump;
use kirby_assist_core::runtime::session::{MatchSession, SessionTicket};
use kirby_assist_core::shared::controller::action_owner::{ActionOwnership, Owner};
use kirby_assist_core::shared::observations::gameplay::{
    ControllerOutput, GameplayContext, NativeFighterPose,
};
use kirby_assist_core::shared::survival::combat_assist::{SdiContext, SdiState};
use kirby_assist_core::shared::survival::tech_input::{TechInput, TechOutput};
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
            pub(crate) fn load_replay_bindings(&mut self, kind: i32, text: &str) {
                let catalog = kirby_assist_core::sequence_config::Catalog::parse_toml(text).unwrap();
                let options = &PROFILES.get().unwrap().profile(kind).unwrap().menu_options;
                self.current_mut().unwrap().load_saved_recipes(options, &catalog, kind);
            }
        }
    };
    ($scope:ident; $($items:item)*) => {};
}
#[path = "../../../src/live/settings_menu.rs"]
mod settings_menu;
#[path = "../../../src/live/session/state.rs"]
mod state;
use state::State;
#[path = "../../../src/live/kirby_followups.rs"]
mod kirby_followups;
mod damage {
    pub(crate) type GeometryCache = (
        u32,
        u64,
        Option<kirby_assist_core::shared::survival::auto_di::BlastZone>,
    );
}
mod tech {
    pub(crate) const TECH_INPUT_DELAY_FRAMES: f32 = 1.;
    #[derive(Clone, Copy)]
    pub(crate) struct TechAssessment {
        pub(crate) status: i32,
        pub(crate) situation: i32,
        pub(crate) contact_in: Option<f32>,
        pub(crate) remaining_stop: u64,
        pub(crate) reason: &'static str,
    }
}
#[path = "../../../src/game_reader/acquisition/snapshot.rs"]
mod captured_policy;
use captured_policy::{
    AutoGrabLimits, AutomaticFlags, ObservationNeeds, ObservationPolicySnapshot,
};
mod game {
    pub(crate) struct Object;
}
mod frame {
    pub(crate) struct FrameReads { pub linked: bool }
    impl FrameReads {
        pub(crate) fn capture_link(&self, _: *mut super::game::Object) -> bool {
            self.linked
        }
        pub(crate) fn scale(&self, _: *mut super::game::Object) -> f32 {
            panic!("native scale reads are forbidden during evaluation")
        }
    }
}
// Remaining carriers belong to native collection modules, not evaluation.
#[derive(Clone, Copy)]
pub(crate) struct NativeTechFacts {
    pub(crate) clatter_remaining: f32,
    pub(crate) native_guard: bool,
    pub(crate) reaction_remaining: Option<f32>,
}
#[derive(Clone, Copy)]
pub(crate) struct TechConfig {
    pub(crate) auto_tech_enabled: bool,
}
#[derive(Clone, Copy)]
pub(crate) struct DerivedTechFacts {
    pub(crate) assessment: tech::TechAssessment,
    pub(crate) clatter: bool,
    pub(crate) tech: bool,
}
#[derive(Clone, Copy)]
pub(crate) struct TechObservation {
    pub(crate) native: NativeTechFacts,
    pub(crate) configured: TechConfig,
    pub(crate) derived: DerivedTechFacts,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct ObservationConfig {
    pub(crate) sequence_input_delay: f32,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct DerivedFighterState {
    pub(crate) damage_stop: bool,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct NativeObservationBasics {
    pub(crate) native: NativeFighterPose,
    pub(crate) configured: ObservationConfig,
    pub(crate) derived: DerivedFighterState,
}
impl NativeObservationBasics {
    pub(crate) fn gameplay_context(&self) -> GameplayContext {
        self.native
            .gameplay_context(self.configured.sequence_input_delay)
    }
}
#[derive(Clone, Copy)]
pub(crate) struct CombatFacts {
    pub(crate) trip_context: kirby_assist_core::fighters::kirby::TripContext,
    pub(crate) fair_context: kirby_assist_core::fighters::kirby::FairContext,
    pub(crate) fair_pending: bool,
    pub(crate) fair_hit_window: bool,
    pub(crate) outward: f32,
}
#[derive(Clone, Copy)]
pub(crate) struct PostureFacts {
    pub(crate) target: Option<f32>,
    pub(crate) floor_safe: bool,
}
#[derive(Clone, Copy)]
pub(crate) struct LedgeFacts {
    pub(crate) observation: Option<LedgeObservation>,
    pub(crate) guard_ready: bool,
    pub(crate) guard_threat: bool,
    pub(crate) guard_assessment: kirby_assist_core::policies::autopilot_guard::IncomingAssessment,
    pub(crate) guard_context: Option<GameplayContext>,
}
type LedgeObservation = (
    GameplayContext,
    Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    Option<[f32; 2]>,
);
#[derive(Clone, Copy)]
pub(crate) struct DamageFacts {
    pub(crate) sdi_context: SdiContext,
    pub(crate) di_context: Option<kirby_assist_core::shared::survival::auto_di::Context>,
    pub(crate) geometry: Option<damage::GeometryCache>,
    pub(crate) safety: Option<([f32; 2], kirby_assist_core::shared::survival::auto_di::BlastZone)>,
    pub(crate) trajectory: Option<kirby_assist_core::shared::survival::auto_di::Trajectory>,
}
#[derive(Clone, Copy)]
pub(crate) struct CapturedFacts {
    pub(crate) rule_observation: Option<RuleObservation>,
    pub(crate) simple_readiness: [bool; 3],
    pub(crate) ledge: LedgeFacts,
    pub(crate) combat: CombatFacts,
    pub(crate) posture: PostureFacts,
    pub(crate) manual_context: ManualContext,
    pub(crate) combo_velocity_y: f32,
    pub(crate) dodge_response_ready: bool,
    pub(crate) spot_observation: Option<(
        [f32; 2],
        kirby_assist_core::policies::spot_dodge::Context,
        [Option<kirby_assist_core::policies::spot_dodge::Target>; 8],
    )>,
    pub(crate) damage: DamageFacts,
    pub(crate) oos_context: Option<kirby_assist_core::policies::out_of_shield::Context>,
    pub(crate) reflect_observation: Option<ReflectObservation>,
    pub(crate) counter_observation: Option<CounterObservation>,
    pub(crate) counter_attacker_poses: [Option<(u32, i32, u64, f32)>; 16],
    pub(crate) spacing_observation: Option<(
        kirby_assist_core::policies::auto_spacing::Config,
        GameplayContext,
        Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    )>,
    pub(crate) counter_aim_direction: Option<f32>,
}
pub(crate) type RuleObservation = (
    GameplayContext,
    [Option<kirby_assist_core::shared::observations::gameplay::ObservedOpponent>; 8],
    Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
);
pub(crate) type ReflectObservation = (
    kirby_assist_core::fighters::game_and_watch::Config,
    kirby_assist_core::fighters::game_and_watch::Context,
    Option<kirby_assist_core::fighters::game_and_watch::Threat>,
);
pub(crate) type CounterObservation = (
    kirby_assist_core::policies::counter::Config,
    kirby_assist_core::policies::counter::Context,
    Option<kirby_assist_core::policies::counter::Threat>,
);

use kirby_assist_core::shared::observations::observation::SnapshotId;

const BASELINE: SnapshotId = SnapshotId { generation: 1, update: 1, local: 7 };

pub(crate) struct ObservationPublication {
    pub(crate) snapshot: SnapshotId,
    pub(crate) session_ticket: SessionTicket,
    pub(crate) index: i32,
    pub(crate) tick: i64,
    pub(crate) setup_sequence: u64,
}
impl ObservationPublication {
    pub(crate) fn is_current(&self, state: &State) -> bool {
        self.accepts_at(state, self.setup_sequence)
    }
    pub(crate) fn accepts_at(&self, state: &State, sequence: u64) -> bool {
        state.session_route.session.accepts(self.session_ticket)
            && state.session_route.mapping_index == Some(self.index)
            && kirby_assist_core::shared::observations::observation::observation_inputs_current(
                sequence,
                state.session_route.observation_sequence,
                self.tick,
                state.delivery.raw_tick,
            )
            && RUNTIME_ENABLED.load(Ordering::Acquire)
    }
}
#[path = "../../../src/game_reader/acquisition/decisions.rs"]
mod decisions;

fn snapshot(config: &Config) -> decisions::BattleSnapshot<'_> {
    let object_id = 7;
    let observation = kirby_followups::Observation {
        object: object_id,
        kind: 6,
        status: 0,
        situation: 0,
        motion: 1,
        frame: 4.,
        rate: 1.,
        stopped: false,
        facing: 1.,
    };
    decisions::BattleSnapshot {
        provenance: decisions::SnapshotProvenance {
            id: BASELINE,
            baseline_captured: Instant::now(), completed: Instant::now(),
            input_tick: 5, observation_sequence: 11,
        },
        context: decisions::EvaluationContext {
            config,
            object_id,
            fighter_kind: 6,
            policy: ObservationPolicySnapshot::default(),
            flags: AutomaticFlags {
                capture_link: false,
                scope: Default::default(),
                trip_kirby: false,
                trip_watch: false,
                limits: AutoGrabLimits {
                    fallback_grab_range: 10.,
                },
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
                native: NativeTechFacts {
                    clatter_remaining: 0.,
                    native_guard: false,
                    reaction_remaining: None,
                },
                configured: TechConfig {
                    auto_tech_enabled: false,
                },
                derived: DerivedTechFacts {
                    assessment: tech::TechAssessment {
                        status: 0,
                        situation: 0,
                        contact_in: None,
                        remaining_stop: 0,
                        reason: "host",
                    },
                    clatter: false,
                    tech: false,
                },
            },
            known_statuses: [None; 16],
            grab_clock_opponent: None,
            guard_clock: None,
        },
        facts: CapturedFacts {
            rule_observation: None,
            simple_readiness: [false; 3],
            ledge: LedgeFacts {
                observation: None,
                guard_ready: false,
                guard_threat: false,
                guard_assessment: kirby_assist_core::policies::autopilot_guard::IncomingAssessment::Clear,
                guard_context: None,
            },
            combat: CombatFacts {
                trip_context: kirby_followups::trip_context(&observation, false, Default::default()),
                fair_context: kirby_followups::fair_context(&observation, false, || {
                    panic!("no native hit read")
                }),
                fair_pending: false,
                fair_hit_window: false,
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
            reflect_observation: None,
            counter_observation: None,
            counter_attacker_poses: [None; 16],
            spacing_observation: None,
            counter_aim_direction: None,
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
            setup_sequence: 11,
        },
    )
}

#[test]
fn ledge_option_preempts_ordinary_owner_but_not_grab_receipt_or_survival() {
    use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::shared::controller::action_owner::Intent;
    use kirby_assist_core::shared::observations::gameplay::Opponent;
    use kirby_assist_core::fighters::native_states::status;
    let mut config = Config::default();
    config.assist.enabled = true;
    config.assist.sequence_overrides[PresetSlot::Neutral as usize] = Some(
        Catalog::parse("[kirby.neutral.test]\nstart_delay=0\nactions=a:3").unwrap().entries()[0].sequence,
    );
    for (owner, receipt) in [(Owner::RollRead, false), (Owner::Safety, false), (Owner::RollRead, true),
        (Owner::Spacing, false), (Owner::Spacing, true)] {
        let (mut state, publication) = ready_state();
        if receipt {
            state.combat.grab_handoff.mapped(5, Some(owner), true, true, true);
        }
        state.combat.ledge_active = owner != Owner::Spacing;
        state.delivery.action_owner.select(true, &[Intent { owner, present: true, committed: true }]);
        let mut captured = snapshot(&config);
        captured.context.policy.spacing_held = owner == Owner::Spacing;
        captured.facts.ledge.observation = Some((GameplayContext {
            gameplay: true, held: true, can_act: true, can_control: true,
            facing: 1., motion_kind: 1, motion_rate: 1., ..Default::default()
        }, Some(Opponent { id: 8, status: status::CLIFF_CLIMB,
            previous_status: status::CLIFF_WAIT, ..Default::default() }), None));
        decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
        assert_eq!(state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending),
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
        decisions::evaluate(state, captured, &publication, 11, Instant::now());
    };
    captured.context.tech_obs.derived.clatter = true;
    captured.context.tech_obs.native.clatter_remaining = 30.;
    sample(&mut state, &mut captured);
    let first = state.delivery.policy.as_ref().unwrap().mash_stick().unwrap();
    captured.context.own.native.stopped = true;
    captured.context.tech_obs.derived.clatter = false;
    captured.context.tech_obs.native.clatter_remaining = f32::NAN;
    sample(&mut state, &mut captured);
    assert_eq!(state.delivery.policy.as_ref().unwrap().mash_stick(), None);
    captured.context.own.native.stopped = false;
    captured.context.own.native.motion_frame += 1.;
    captured.context.tech_obs.derived.clatter = true;
    captured.context.tech_obs.native.clatter_remaining = 29.;
    sample(&mut state, &mut captured);
    assert_ne!(state.delivery.policy.as_ref().unwrap().mash_stick().unwrap(), first);
    captured.context.tech_obs.derived.clatter = false;
    sample(&mut state, &mut captured);
    assert_eq!(state.delivery.policy.as_ref().unwrap().mash_stick(), None);
}

fn hold_spacing(state: &mut State, config: &Config) {
    use kirby_assist_core::shared::native_input::{MAPPER_DPAD_UP, MAPPER_L};
    PROFILES.get_or_init(FighterProfiles::default);
    let menu = state.presentation.settings_menu.as_mut().unwrap();
    menu.input(settings_menu::MenuInput {
        available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
        fighter_kind: Some(6), buttons: 0, physical: 0, layout: config.control_layout,
        base: config.assist, mash_default: false, grab_default: false, tech_default: false,
        damage_defaults: [false; 2], training: true,
    });
    menu.load_replay_bindings(6, "[kirby.dpad_up.spacing]\nbuiltin='l_mode_swap'\ndefault=true\n");
    for buttons in [0, MAPPER_DPAD_UP, 0, MAPPER_L] {
        menu.input(settings_menu::MenuInput {
            available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
            fighter_kind: Some(6), buttons, physical: buttons, layout: config.control_layout,
            base: config.assist, mash_default: false, grab_default: false, tech_default: false,
            damage_defaults: [false; 2], training: true,
        });
    }
    assert!(menu.auto_spacing_held());
}

#[test]
fn spacing_observation_demand_yields_to_committed_response_then_resumes() {
    use kirby_assist_core::shared::controller::action_owner::Intent;
    let config = Config::default();
    let (mut state, _) = ready_state();
    hold_spacing(&mut state, &config);
    assert!(captured_policy::observation_needs(&state, &config).observe_spacing);
    let response = Intent::sequence_receipt(Owner::RollRead, 0, true);
    for _ in 0..3 {
        assert_eq!(state.delivery.action_owner.select(true, &[response]), Some(Owner::RollRead));
        assert!(!captured_policy::observation_needs(&state, &config).observe_spacing);
        assert!(state.delivery.action_owner.allows(Owner::Safety));
    }
    state.delivery.action_owner.release(Owner::RollRead);
    assert!(captured_policy::observation_needs(&state, &config).observe_spacing);
}

#[test]
fn spacing_observation_gap_preserves_delivered_attack_and_release_history() {
    use kirby_assist_core::shared::native_input::MAPPED_ATTACK;
    use kirby_assist_core::shared::observations::gameplay::Opponent;
    let config = Config::default();
    let (mut state, mut publication) = ready_state();
    hold_spacing(&mut state, &config);
    state.delivery.action_owner.observe_manual(0, [0.; 4]);
    let mut captured = snapshot(&config);
    captured.context.fighter_kind = kirby_assist_core::fighters::fighter_kinds::LUCINA;
    captured.context.policy.spacing_held = true;
    captured.context.policy.spacing_allowed = state.spacing_allowed();
    captured.context.policy.analysis_settings.0[
        kirby_assist_core::fighters::fighter_tuning::AUTO_SPACING_ENGAGEMENT_RANGE
    ] = Some(20.);
    let spacing = captured.context.policy.analysis_settings.live_spacing(captured.context.fighter_kind, 1.).unwrap();
    let context = GameplayContext { gameplay: true, held: true, can_air_attack: true,
        can_control: true, facing: 1., situation: 2,
        air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.08, 2.),
        status: kirby_assist_core::fighters::native_states::status::FALL,
        ..Default::default() };
    captured.facts.spacing_observation = Some((spacing, context, Some(Opponent {
        id: 8, position: [10., 0.], vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(60.), attack_active: Some(false), ..Default::default()
    })));
    decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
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
    decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
    assert_eq!(state.combat.spacing.output(), Default::default());
    state.survival.oos.clear_output();
    state.delivery.evaluated_tick = None;
    state.delivery.raw_tick = 7;
    publication.tick = 7;
    captured.provenance.input_tick = 7;
    publication.snapshot.update += 1;
    captured.provenance.id = publication.snapshot;
    captured.facts.spacing_observation = Some((spacing, context, Some(Opponent {
        id: 8, position: [10., 0.], vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(60.), attack_active: Some(false), ..Default::default()
    })));
    decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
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
        decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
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
        let policy = &mut step.context.policy;
        policy.automatic_suspended = true;
        policy.rules_on = mode == 0;
        policy.grab_dodge_enabled = mode == 1;
        policy.oos_enabled = mode == 2;
        policy.automatic_limits[1] = Some((12., 8.));
        for (linked, stopped) in [(false, false), (true, false), (false, true)] {
            let own = &mut step.context.own;
            own.native.status = status::GUARD;
            own.native.situation = GROUND;
            own.native.stopped = stopped;
            let mut object = game::Object;
            let flags = unsafe {
                captured_policy::derive_automatic_flags(
                    &frame::FrameReads { linked }, &mut object, &config, 6, own, policy,
                )
            };
            assert_eq!(flags.scope.acquire, !linked && !stopped, "mode {mode}");
            assert!(!flags.trip_kirby);
        }
    }
}

#[test]
fn simultaneous_grab_exit_and_native_dodge_preserve_only_the_delivered_punish() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::spot_dodge::{Context, Target};
    let config = Config::default();
    for delivered in [false, true] {
        let (mut state, _) = ready_state();
        let mut step = snapshot(&config);
        step.context.policy.grab_dodge_enabled = true;
        step.context.policy.dodge_lookahead = 6.;
        let own = Context { object: 7, status: status::GUARD, situation: 0, motion: 1,
            frame: 4., rate: 0., stopped: false, can_spot_dodge: true,
            position: [0.; 2], velocity: [0.; 2] };
        let mut targets = [None; 8];
        targets[0] = Some(Target { id: 2, status: status::CATCH, motion: 2,
            frame: 5., rate: 1., position: [8., 0.], velocity: [0.; 2], facing: -1.,
            forecast: Default::default(), first: 6, last: 7, reach: 12. });
        step.facts.spot_observation = Some(([2., 8.], own, targets));
        decisions::sample_spot_dodge(&mut state, &step.context, &step.facts);
        let dodge = state.survival.spot_dodge.policy_mut().unwrap();
        assert_eq!(dodge.target(), Some(2));
        if delivered { dodge.mapped_dodge(1, 2); }
        step.context.own.native.status = status::ESCAPE;
        step.context.known_statuses[0] = Some((2, status::WAIT));
        step.facts.spot_observation = Some(([2., 8.], Context {
            status: status::ESCAPE, can_spot_dodge: false, rate: 1., ..own
        }, [None; 8]));
        decisions::observe_known_statuses(&mut state, &step.context);
        decisions::sample_spot_dodge(&mut state, &step.context, &step.facts);
        let dodge = state.survival.spot_dodge.policy().unwrap();
        assert_eq!(dodge.punish_pending(), delivered);
        assert_eq!(dodge.follow_target(), delivered.then_some(2));
    }
}

#[test]
fn incoming_grab_request_preempts_ordinary_work_but_respects_tech_and_retains_hitstop() {
    use kirby_assist_core::policies::spot_dodge::{Context, Target};
    use kirby_assist_core::shared::controller::action_owner::Intent;
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config::default();
    for blocked in 0..5 {
        let (mut state, mut publication) = ready_state();
        let mut captured = snapshot(&config);
        captured.context.policy.grab_dodge_enabled = true;
        captured.context.policy.dodge_lookahead = 6.;
        captured.context.tech_obs.derived.tech = blocked == 1;
        let own = Context {
            object: 7, status: 0, situation: 0, motion: 1, frame: 4., rate: 1.,
            stopped: false, can_spot_dodge: true, position: [0.; 2], velocity: [0.; 2],
        };
        let mut targets = [None; 8];
        targets[0] = Some(Target {
            id: 2, status: kirby_assist_core::fighters::native_states::CATCH,
            motion: 2, frame: 2., rate: 1., position: [10., 0.], velocity: [0.; 2],
            facing: -1., forecast: Default::default(), first: 6, last: 7, reach: 12.,
        });
        captured.facts.spot_observation = Some(([2., 8.], own, targets));
        if blocked == 3 {
            captured.context.policy.spacing_held = true;
            state.delivery.action_owner.set_l_mode_hold(Some(Owner::Spacing));
            state.delivery.action_owner.select(true, &[Intent {
                owner: Owner::Spacing, present: true, committed: true,
            }]);
        }
        if blocked == 4 {
            captured.context.policy.automatic_suspended = true;
            state.delivery.action_owner.select(true, &[Intent {
                owner: Owner::Ledge, present: true, committed: true,
            }]);
        }
        if blocked == 2 {
            state.delivery.action_owner.select(true, &[Intent {
                owner: Owner::OptionRead, present: true, committed: true,
            }]);
        }
        decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
        assert_eq!(state.survival.spot_dodge.output().requested, if blocked != 1 { MAPPER_ZR } else { 0 });
        if blocked == 0 {
            captured.facts.spot_observation = Some(([2., 8.], Context { stopped: true, can_spot_dodge: false, ..own }, targets));
            state.delivery.raw_tick += 1;
            publication.tick = state.delivery.raw_tick;
            captured.provenance.input_tick = publication.tick;
            publication.snapshot.update += 1;
            captured.provenance.id = publication.snapshot;
            decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
            assert_eq!(state.survival.spot_dodge.output().requested, 0);
            assert_eq!(state.survival.spot_dodge.policy().unwrap().target(), Some(2));
        }
    }
}

#[test]
fn copied_snapshot_publishes_once_and_replays_identically_in_another_state() {
    let config = Config::default();
    let snapshot = snapshot(&config);
    let (mut state, publication) = ready_state();
    decisions::evaluate(&mut state, &snapshot, &publication, 11, Instant::now());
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
    decisions::evaluate(&mut state, &snapshot, &publication, 11, Instant::now());
    assert_eq!(
        state.combat.posture_target,
        Some(99.),
        "same input tick must not advance policies twice"
    );
    assert_eq!(state.delivery.request_seen, Some(seen));
    let (mut replay, fence) = ready_state();
    decisions::evaluate(&mut replay, &snapshot, &fence, 11, Instant::now());
    assert_eq!(replay.survival.sdi_context, state.survival.sdi_context);
    assert_eq!(replay.delivery.policy_tick, state.delivery.policy_tick);
    assert_eq!(replay.combat.posture_target, Some(-1.));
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
            bindings_blocked: false,
            safety_jump: false,
            fighter_kind: Some(6),
            buttons: 0,
            physical: 0,
            layout: config.control_layout,
            base: config.assist,
            mash_default: false,
            grab_default: false,
            tech_default: false,
            damage_defaults: [false; 2],
            training: false,
        });
    state.combat.ledge_active = true;
    (state, publication)
}

#[test]
fn shield_hit_during_button_playback_beats_manual_attack_on_first_ready_frame() {
    use kirby_assist_core::fighters::native_states::{status, situation::GROUND};
    use kirby_assist_core::shared::controller::action_owner::Intent;
    use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_R};
    use kirby_assist_core::shared::observations::gameplay::ObservedOpponent;
    let config = Config::default();
    let (mut state, publication) = guard_state(&config);
    state.delivery.action_owner.observe_manual(MAPPER_A, [1., 0., 0., 0.]);
    state.delivery.action_owner.select(true, &[Intent::input_sequence(Owner::Ledge, 1)]);
    let mut step = snapshot(&config);
    step.context.policy.automatic_suspended = true;
    step.context.policy.oos_enabled = true;
    step.context.policy.self_shielded = true;
    step.context.own.native.status = status::GUARD_DAMAGE;
    step.context.tech_obs.derived.assessment.status = status::GUARD_DAMAGE;
    step.context.flags.limits.fallback_grab_range = 20.;
    // Zero remaining stun can coincide with the first observed damage frame.
    let own = GameplayContext { gameplay: true, held: true, status: status::GUARD,
        situation: GROUND, motion_kind: 1, motion_frame: 4., motion_rate: 1.,
        shield_stun_frames: Some(0), facing: 1., can_grab: true, ..Default::default() };
    let mut targets = [None; 8];
    targets[0] = Some(ObservedOpponent { id: 8, status: status::GUARD, situation: GROUND,
        motion: 2, frame: 1., rate: 1., position: [6., 0.], velocity: [0.; 2],
        air_physics: None, vulnerable_in: Some(0.), actionable_in: Some(120.) });
    step.facts.rule_observation = Some((own, targets, None));
    step.facts.oos_context = Some(kirby_assist_core::policies::out_of_shield::Context {
        object: 7, kind: 6, status: status::GUARD, motion: 1, frame: 4., rate: 1.,
        stopped: false, grounded: true, position: [0.; 2], facing: 1., shield_ready: true,
        can_grab: true, can_jump: false, can_up_special: false, threatened: false,
    });
    decisions::evaluate(&mut state, &step, &publication, 11, Instant::now());
    assert_ne!(state.survival.oos.output().requested & MAPPER_R, 0);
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
    step.context.policy.spacing_held = true;
    step.context.policy.spacing_allowed = state.spacing_allowed();
    let cfg = step.context.policy.analysis_settings.live_spacing(6, 1.).unwrap();
    let own = GameplayContext { gameplay: true, can_grab: true, can_control: true,
        facing: 1., situation: situation::GROUND, status: status::WAIT, ..Default::default() };
    let foe = Opponent { id: 8, position: [8., 0.], status: status::GUARD,
        situation: situation::GROUND, vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(0.), attack_active: Some(false), ..Default::default() };
    step.facts.spacing_observation = Some((cfg, own, Some(foe)));
    decisions::evaluate(&mut state, &step, &publication, 11, Instant::now());
    assert_eq!(state.combat.spacing.output().controller.requested, 0);
    // A separate out-of-shield grab can still own its delivery receipt.
    for (held, pending) in [(false, false), (true, false), (true, true), (false, true)] {
        if pending && !state.combat.grab_handoff.pending() {
            state.combat.grab_handoff.mapped(publication.tick, Some(Owner::OutOfShield), true, true, true);
        }
        step.context.policy.spacing_held = held;
        publication.tick += 1;
        state.delivery.raw_tick = publication.tick;
        step.provenance.input_tick = publication.tick;
        publication.snapshot.update += 1;
        step.provenance.id = publication.snapshot;
        decisions::evaluate(&mut state, &step, &publication, 11, Instant::now());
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
        step.context.own.native.situation = situation;
        step.facts.manual_context.situation = situation;
        decisions::evaluate(&mut state, &step, &publication, 11, Instant::now());
        assert_eq!(state.combat.grab_handoff.pending(), pending);
        assert_eq!(state.delivery.action_owner.allows(Owner::RollRead), !pending);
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
    step.context.own.native.status = status::GUARD;
    step.context.own.native.situation = GROUND;
    step.context.own.native.motion_rate = 0.;
    step.context.tech_obs.derived.assessment.status = status::GUARD;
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
        step.context.tech_obs.derived.clatter = (25..50).contains(&frame);
        step.context.grab_clock_opponent = if frame < 25 { None } else { opponent };
        decisions::evaluate(&mut state, &step, &publication, 11, Instant::now());
        assert_eq!(state.combat.grab_handoff.pending(), frame < 74, "frame {frame}");
    }
}

#[test]
fn copied_opponent_clock_expires_guard_tail_while_own_guard_pose_is_frozen() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status::ATTACK, GUARD};
    use kirby_assist_core::policies::autopilot_guard::GuardClock;
    let config = Config {
        autopilot_shield: true,
        ..Config::default()
    };
    let mut snapshot = snapshot(&config);
    let (mut state, mut publication) = guard_state(&config);
    snapshot.context.own.native.status = GUARD;
    snapshot.context.tech_obs.derived.assessment.status = GUARD;
    snapshot.context.tech_obs.derived.assessment.situation = GROUND;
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
    snapshot.context.policy.spacing_held = true;
    snapshot.facts.ledge.guard_ready = true;
    snapshot.facts.ledge.guard_threat = true;
    snapshot.context.guard_clock = Some((
        8,
        GuardClock {
            status: ATTACK,
            motion: 2,
            frame: 1.,
            rate: 1.,
            stopped: false,
        },
    ));
    decisions::evaluate(&mut state, &snapshot, &publication, 11, Instant::now());
    assert!(state.survival.autopilot_guarding);
    assert_ne!(state.survival.guard_output.requested, 0);
    snapshot.facts.ledge.guard_threat = false;
    snapshot.context.guard_clock.as_mut().unwrap().1.frame = 2.;
    publication.tick += 1;
    state.delivery.raw_tick = publication.tick;
    snapshot.provenance.input_tick = publication.tick;
    publication.snapshot.update += 1;
    snapshot.provenance.id = publication.snapshot;
    decisions::evaluate(&mut state, &snapshot, &publication, 11, Instant::now());
    assert!(
        state.survival.autopilot_guarding,
        "one copied native frame preserves the shield tail"
    );
    snapshot.context.guard_clock.as_mut().unwrap().1.frame = 7.;
    publication.tick += 1;
    state.delivery.raw_tick = publication.tick;
    snapshot.provenance.input_tick = publication.tick;
    publication.snapshot.update += 1;
    snapshot.provenance.id = publication.snapshot;
    decisions::evaluate(&mut state, &snapshot, &publication, 11, Instant::now());
    assert!(
        !state.survival.autopilot_guarding,
        "opponent progress expires the tail without own motion progress"
    );
    assert_eq!(state.survival.guard_output, ControllerOutput::NONE);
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
        decisions::evaluate(&mut state, &snapshot, &publication, 11, Instant::now());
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
        decisions::evaluate(&mut state, &snapshot, &publication, 11, Instant::now());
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
    use kirby_assist_core::policies::autopilot_guard::GuardClock;
    use kirby_assist_core::manual_controls::TurboOutput;
    use kirby_assist_core::shared::native_input::ButtonTrace;

    let config = Config { autopilot_shield: true, ..Config::default() };
    let origin = Instant::now();
    let mut captured = snapshot(&config);
    captured.context.own.native.status = GUARD;
    captured.context.tech_obs.derived.assessment.status = GUARD;
    captured.context.tech_obs.derived.assessment.situation = GROUND;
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
            step.context.guard_clock = Some((8, GuardClock {
                status: ATTACK, motion: 2, frame, rate: 1., stopped,
            }));
            decisions::evaluate(&mut state, &step, &publication, 11, now);
            let requested = if state.delivery.evaluated_tick == Some(publication.tick) {
                state.survival.guard_output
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
        step.context.own.native.motion_frame = frame;
        step.context.own.native.stopped = stopped;
        state.delivery.raw_tick = publication.tick;
        state.delivery.raw_seen = Some(now);
        decisions::evaluate(&mut state, &step, &publication, 11, now);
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
fn replay_auto_shield_holds_through_imminent_contact() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, GUARD};
    use kirby_assist_core::policies::autopilot_guard::IncomingAssessment;
    use kirby_assist_core::policies::ledge_trap::DPAD_DOWN;
    use kirby_assist_core::manual_controls::DPAD_RIGHT;
    use kirby_assist_core::shared::native_input::{MAPPER_L, MAPPER_MINUS, MAPPER_ZR};
    use kirby_assist_core::settings_menu::{MenuSelection, MenuRow};
    let config = Config::default();
    let (mut state, publication) = guard_state(&config);
    state.combat.ledge_active = false;
    let menu = state.presentation.settings_menu.as_mut().unwrap();
    let mut sample = |buttons| {
        menu.input(settings_menu::MenuInput {
            available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
            fighter_kind: Some(6), buttons, physical: buttons, layout: config.control_layout,
            base: config.assist, mash_default: false, grab_default: false, tech_default: false,
            damage_defaults: [false; 2], training: true,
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
    assert!(menu.auto_shield_active(false, false));

    let mut step = snapshot(&config);
    step.context.own.native.status = GUARD;
    step.context.tech_obs.derived.assessment.status = GUARD;
    step.context.tech_obs.derived.assessment.situation = GROUND;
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
    state.survival.autopilot_guarding = true;
    decisions::evaluate(&mut state, &step, &publication, 11, Instant::now());
    assert_eq!(state.survival.guard_output.requested, MAPPER_ZR);
}

#[test]
fn frozen_guard_tail_expires_on_new_snapshots_and_yields_to_physical_actions() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::policies::autopilot_guard::GuardClock;
    use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_R, MAPPER_ZR};
    let config = Config { autopilot_shield: true, ..Config::default() };
    for (button, stick) in [(0, [0.; 4]), (MAPPER_A, [0.; 4]), (MAPPER_B, [0.; 4]),
        (MAPPER_R, [0.; 4]), (MAPPER_X, [0.; 4]), (0, [0., 0., 1., 0.]),
        (MAPPER_ZR, [1., 0., 0., 0.])] {
        let (mut state, mut publication) = guard_state(&config);
        let mut step = snapshot(&config);
        step.context.own.native.status = status::GUARD;
        step.context.tech_obs.derived.assessment.status = status::GUARD;
        step.context.tech_obs.derived.assessment.situation = GROUND;
        step.facts.ledge.guard_context = Some(GameplayContext {
            status: status::GUARD, situation: GROUND, motion_kind: 1,
            motion_frame: 4., motion_rate: 0., ..Default::default()
        });
        step.facts.ledge.guard_ready = true;
        step.context.guard_clock = Some((8, GuardClock { status: status::WAIT, motion: 2,
            frame: 1., rate: 1., stopped: false }));
        for update in 0..=24 {
            step.facts.ledge.guard_threat = update == 0 || update == 24;
            state.delivery.action_owner.observe_manual(button, stick);
            publication.tick += 1;
            state.delivery.raw_tick = publication.tick;
            state.delivery.raw_seen = Some(Instant::now());
            step.provenance.input_tick = publication.tick;
            publication.snapshot.update += 1;
            step.provenance.id = publication.snapshot;
            for _ in 0..8 {
                decisions::evaluate(&mut state, &step, &publication, 11, Instant::now());
            }
            let manual = button != 0 || stick != [0.; 4];
            if update == 0 || update == 24 || update == 1 && !manual {
                assert_eq!(state.survival.guard_output.requested, MAPPER_ZR);
            } else if manual || update >= 20 {
                assert_eq!(state.survival.guard_output, ControllerOutput::NONE);
            }
        }
    }
}

#[test]
fn confirmation_or_interruption_releases_reflection_even_when_the_projectile_scan_is_missing() {
    use kirby_assist_core::fighters::{game_and_watch as gw, native_states::{fighter_status, status}};
    use kirby_assist_core::shared::controller::action_owner::Intent;
    use kirby_assist_core::shared::timing::AnimationSample;
    let config = Config::default();
    let mut captured = snapshot(&config);
    captured.context.fighter_kind = gw::GAMEWATCH;
    for phase in [
        fighter_status::GAMEWATCH_SPECIAL_LW_CATCH,
        fighter_status::GAMEWATCH_SPECIAL_LW_END,
        status::CAPTURE_WAIT,
        status::REBIRTH,
        status::DAMAGE_FLY,
    ] {
        let (mut state, _) = ready_state();
        let context = gw::Context {
            kind: gw::GAMEWATCH,
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            facing: 1.,
            can_special: true,
            gauge: 2.,
            stopped: false,
            animation: AnimationSample { object: 1, status: status::WAIT, kind: 1, frame: 1., auxiliary: 0. },
        };
        let shot = gw::Threat { id: 2, generation: 1, in_frames: 4., direction: 1. };
        let mut tuning = kirby_assist_core::fighters::fighter_tuning::Tuning::default();
        tuning.set("reflect_default", "true").unwrap();
        let settings = gw::Config::for_fighter(gw::GAMEWATCH, tuning);
        state.combat.reflector.evaluate(|policy| policy.sample(true, settings, context, Some(shot)));
        state.combat.reflector.acknowledge(1, true, Some(1));
        assert!(state.combat.reflector.policy().awaiting_receipt());
        state.delivery.action_owner.select(true, &[Intent { owner: Owner::Reflect, present: true, committed: true }]);
        captured.context.own.native.status = status::WAIT;
        captured.context.own.native.stopped = true;
        decisions::release_completed_owners(&mut state, &captured.context);
        assert!(state.combat.reflector.policy().awaiting_receipt());
        captured.context.own.native.status = phase;
        decisions::release_completed_owners(&mut state, &captured.context);
        assert!(!state.combat.reflector.policy().active());
        assert_eq!(state.delivery.action_owner.current_owner(), None);
    }
}

#[test]
fn missing_observations_release_inactive_owners() {
    use kirby_assist_core::shared::controller::action_owner::Intent;
    let config = Config::default();
    for owner in [Owner::GrabDodge, Owner::OptionRead, Owner::RollRead, Owner::Ledge,
        Owner::Trump, Owner::Fair, Owner::Trip, Owner::Reflect, Owner::Spacing] {
        let (mut state, publication) = ready_state();
        state.delivery.action_owner.select(true, &[Intent { owner, present: true, committed: true }]);
        assert_eq!(state.delivery.action_owner.current_owner(), Some(owner));
        let mut captured = snapshot(&config);
        captured.facts.ledge.observation = None;
        captured.facts.spot_observation = None;
        captured.facts.rule_observation = None;
        decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
        assert_eq!(state.delivery.action_owner.current_owner(), None, "{owner:?}");
    }
}

#[test]
fn held_spacing_ignores_manual_jump_fence_until_native_takeoff() {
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
        captured.context.policy.spacing_held = true;
        captured.context.policy.spacing_allowed = state.spacing_allowed();
        captured.facts.spacing_observation = Some((Default::default(), GameplayContext {
            gameplay: true, facing: 1., can_control: true, walk_stick: Some(0.6),
            safe_ground: [true; 2], ..Default::default()
        }, Some(Opponent { id: 8, position: [10., 0.], ..Default::default() })));
        state.combat.manual_context = Some(captured.facts.manual_context);
        state.observe_manual_jump(player, mapped);
        state.observe_manual_jump(false, 0);
        state.delivery.action_owner.observe_manual(0, [0.; 4]);
        decisions::evaluate(&mut state, &captured, &publication, 11, Instant::now());
        assert_eq!(state.combat.manual_jump_fence.pending(), pending);
        assert_eq!(state.combat.spacing.output().controller.stick, Some([-0.6, 0.]));
        state.combat.manual_context.as_mut().unwrap().status = status::JUMP_SQUAT;
        state.observe_manual_jump(false, 0);
        assert!(!state.combat.manual_jump_fence.pending());
        captured.facts.spacing_observation.as_mut().unwrap().1.status = status::JUMP_SQUAT;
        decisions::sample_spacing(&mut state, &captured.context, &captured.facts, 6);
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
    let mut trump = LedgeTrump::default();
    let run = trump.sample(true, 1, true, context, Some([5., 0.]));
    assert_ne!(run.owned, 0);
    state.combat.trump_output = trump.sample(true, 2, false,
        GameplayContext { stopped: true, can_act: false, ..context }, None);
    assert_eq!(state.combat.trump_output.owned, 0);
    state.combat.trump = Some(trump);
    state.cancel_non_owner(None);
    let resumed = state.combat.trump.as_mut().unwrap().sample(true, 3, false, context, None);
    assert_eq!(resumed.stick, run.stick);
    state.combat.trump_output = resumed;
    state.cancel_non_owner(Some(Owner::Safety));
    assert!(!state.combat.trump.as_ref().unwrap().active());
    assert_eq!(state.combat.trump_output.owned, 0);
}

#[path = "../../../src/game_reader/controller.rs"]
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
    use kirby_assist_core::manual_controls::TURBO_TRIGGER;
    use kirby_assist_core::shared::controller::action_owner::Intent;
    use kirby_assist_core::shared::native_input::*;
    use manual_tools::{DamageStickSample, ToolSamples};
    use physical_menu::OverlayFrame;
    use proposals::{Arbitration, PollGate};
    use kirby_assist_core::manual_controls::ManualFrame;
    use kirby_assist_core::shared::reliability::{ActionPhase, DecisionRecord, Rejection};
    use controller::MappedInputs;
    use std::ffi::c_void;
    const REQUEST_LIFETIME: Duration = CONTROLLER_SAMPLE_LIFETIME;

    mod game {
        pub struct Sample { pub local: u32 }
        impl Sample {
            pub fn identity(&self) -> super::SnapshotId { unreachable!() }
            pub fn fighter(&self, _: u32, _: ()) -> Option<Fighter> { unreachable!() }
        }
        pub struct Fighter { pub additional: Additional }
        pub struct Additional { pub readiness: Readiness }
        pub struct Readiness;
        impl Readiness {
            pub fn stable(&self) -> bool { unreachable!() }
        }
        pub fn with_current<T>(_: impl FnOnce(&Sample, ()) -> T) -> Option<T> { unreachable!() }
    }
    fn local_route_current(_: &State, _: i32) -> bool { unreachable!() }
    #[derive(Default)]
    struct MapperPreparation {
        menu_consumed: u32,
        restore: Option<ControllerRestore>,
        publication: Option<(u64, i64, u32)>,
        snapshot: Option<SnapshotId>,
        feedback: delivery::MapperDeliveryFeedback,
        decision: Option<DecisionRecord>,
    }
    // Only route validation is stubbed; the pending slot and feedback run production code.
    mod runtime {
        use super::*;
        pub(super) fn drain_delivery<'a, T>(
            pending: &'a Mutex<Option<T>>, state: &Mutex<State>,
            apply: impl FnOnce(&mut State, T),
        ) -> Option<std::sync::MutexGuard<'a, Option<T>>> {
            let mut slot = pending.try_lock().ok()?;
            if slot.is_some() {
                let mut state = state.try_lock().ok()?;
                apply(&mut state, slot.take()?);
            }
            Some(slot)
        }
        pub(super) fn mapper_output_current(
            state: &State, index: i32, ticket: SessionTicket, publication: Option<(u64, i64, u32)>,
        ) -> bool {
            publication.is_some_and(|(sequence, tick, object)| {
                state.session_route.session.accepts(ticket)
                    && state.session_route.mapping_index == Some(index)
                    && state.session_route.observation_sequence == sequence
                    && state.delivery.raw_tick == tick
                    && state.session_route.associated_object == Some(object)
                    && state.session_route.observed_object == Some(object)
            })
        }
    }
    #[path = "../../../src/live/mapper/delivery.rs"]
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
    #[path = "../../../src/live/mapper/manual_tools.rs"]
    mod manual_tools;
    #[path = "../../../src/live/mapper/proposals.rs"]
    mod proposals;
    #[path = "../../../src/live/mapper/overlay.rs"]
    mod overlay;

    #[test]
    fn reaction_original_receipts_and_rollback_survive_a_busy_state_and_new_snapshot() {
        use kirby_assist_core::policies::reaction_rules::{Candidate, Resolved};
        use kirby_assist_core::sequence_config::Catalog;
        use kirby_assist_core::shared::observations::gameplay::ObservedOpponent;
        let sequence = Catalog::parse("[mario.roll.rule]\nstart_delay=0\nreaction=auto_roll:20:12\nactions=jab:4\n")
            .unwrap().entries()[0].sequence;
        let mut rules = Resolved::default();
        rules.add(Candidate { slot: 0, index: 0, sequence }).unwrap();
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
                kirby_assist_core::policies::reaction_rules::sample_optional_simple(
                    engine, true, Some(&rules), settings, context, targets, None, [true; 3])
            });
            let selected = state.combat.reactions.output();
            assert_ne!(selected.requested & MAPPER_A, 0);
            let arbitration = proposals::Arbitration { winner: Some(Owner::RollRead),
                target: Some(8), proposed: 0, rejection: None, blocked: 0,
                selected, metadata: Default::default(), receipts: Default::default(),
                situation: context.situation, grab_eligible: false, tech_press: false,
                neutralize_right_stick: false };
            let samples = manual_tools::ToolSamples { turbo_stick: None, pivot_stick: None,
                manual_walk_stick: None, manual_context: None, posture: Default::default(),
                damage: manual_tools::DamageStickSample { di_stick: None, sdi_stick: None,
                    damage_stick: None } };
            let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
            let saved = ControllerRestore { controller: &mut pad, physical: Default::default(),
                stick: [0.; 2], right_stick: [0.; 2], triggers: [0.; 2] };
            let mut prep = MapperPreparation { restore: Some(saved),
                publication: Some((11, 5, 7)), snapshot: Some(BASELINE), ..Default::default() };
            let manual = kirby_assist_core::manual_controls::ManualOverlay::default().apply_for_owner(
                Some(Owner::RollRead), Default::default(), [0.; 2], 0, selected);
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
        let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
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
                publication: Some((11, 5, 7)), snapshot: Some(BASELINE), ..Default::default() };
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
        // Each freshness fence rejects pending reports before policy acknowledgements.
        for fence in [0, 1, 3, 2] {
            let slot = delivery::flush_delivery().unwrap();
            let mut state = STATE.lock().unwrap();
            let prep = MapperPreparation {
                restore: Some(restore(&mut pad)),
                publication: Some((if fence == 0 { 10 } else { 11 }, 5, 7)),
                snapshot: if fence == 1 { None } else { Some(BASELINE) },
                ..Default::default()
            };
            if fence == 2 { state.update_match(false); }
            unsafe { delivery::finish_mapper_overlay((&mapped as *const MappedInputs).cast(),
                if fence == 3 { 1 } else { 0 }, publication.session_ticket, prep, slot); }
            drop(state);
            drop(delivery::flush_delivery().unwrap());
            assert_eq!(STATE.lock().unwrap().delivery.last_mapped_stick, None);
        }
    }

    #[test]
    fn held_spacing_replaces_physical_reports_and_yields_to_native_safety() {
        use kirby_assist_core::fighters::{fighter_kinds, native_states::{status, situation}};
        use kirby_assist_core::shared::observations::gameplay::Opponent;
        static CONFIG: OnceLock<Config> = OnceLock::new();
        let config = CONFIG.get_or_init(Config::default);
        let context = GameplayContext {
            gameplay: true, status: status::WAIT, situation: situation::GROUND,
            facing: 1., can_control: true, can_tilt: true, can_down_tilt: true,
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
            (Some(Opponent { position: [8., 0.], ..foe }), [0.; 2], true, false, false),
            (Some(Opponent { position: [8., 0.], attack_active: Some(true), ..foe }), [-0.3, 0.], false, false, false),
            (None, [0.; 2], false, true, false),
            (None, [0.8, 0.], false, false, true),
        ] {
            let (mut state, _) = ready_state();
            hold_spacing(&mut state, config);
            let mut captured = snapshot(config);
            captured.context.policy.spacing_held = true;
            captured.context.policy.spacing_allowed = state.spacing_allowed();
            let own = if busy {
                GameplayContext { status: status::ATTACK, can_control: false, ..context }
            } else { context };
            captured.facts.spacing_observation = Some((
                kirby_assist_core::policies::auto_spacing::Config {
                    fighter_kind: fighter_kinds::LUCINA, ..Default::default()
                }, own, target,
            ));
            let physical = MAPPER_L | MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_ZR
                | MAPPER_LEFT_STICK_RIGHT | MAPPER_LEFT_STICK_UP | MAPPER_RIGHT_STICK_DOWN;
            state.delivery.action_owner.observe_manual(physical, [1., 1., 0., -1.]);
            decisions::sample_spacing(&mut state, &captured.context, &captured.facts, 5);
            let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
            pad.current_buttons = physical;
            pad.left_stick_x = 1.;
            pad.left_stick_y = 1.;
            pad.right_stick_y = -1.;
            pad.right_trigger = 1.;
            let frame = OverlayFrame {
                controller: &mut pad, index: 0, config,
                physical: ButtonTrace { held: physical, pressed: physical, ..Default::default() },
                physical_stick: [1., 1.], physical_right_stick: [0., -1.],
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
                else if busy { None } else { Some(Owner::Spacing) });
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
            if !busy && !safety {
                assert!(fully_owned(arbitration.selected.owned));
                assert_eq!([pad.left_stick_x, pad.left_stick_y], expected_stick);
                assert_eq!([pad.right_stick_x, pad.right_stick_y],
                    if attack { [1., 0.] } else { [0.; 2] });
                assert_eq!(pad.current_buttons & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_ZR
                    | MAPPER_LEFT_STICK_RIGHT | MAPPER_LEFT_STICK_UP | MAPPER_RIGHT_STICK_DOWN),
                    if attack { MAPPER_A } else { 0 });
                assert_eq!(pad.right_trigger, 0.);
            } else if busy {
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
        let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
        let mut previous = 0;
        for source in [MAPPER_DPAD_UP, MAPPER_X] {
            for (held, press, release) in [
                (0, false, false), (source, true, false), (source, false, true),
                (source, false, false), (0, false, false),
            ] {
                let menu = state.presentation.settings_menu.as_mut().unwrap();
                menu.input(settings_menu::MenuInput {
                    available: true, gameplay: true, bindings_blocked: true, safety_jump: true,
                    fighter_kind: Some(6), buttons: held, physical: held, layout: config.control_layout,
                    base: config.assist, mash_default: false, grab_default: false, tech_default: false,
                    damage_defaults: [false; 2], training: true,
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
                let di = Some([0.8, 0.]);
                samples.damage.di_stick = di;
                samples.damage.damage_stick = di;
                let winner = proposals::arbitrate_owner(&mut state, &gate, &samples);
                assert_eq!(winner.winner, Some(Owner::Safety));
                let request = overlay::compose_native_request(&gate, &samples, &winner, &prep);
                let manual = overlay::apply_manual_overlay(&mut state, &frame, &request);
                assert_eq!(manual.stick, di.unwrap());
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
        let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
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
fn idle_mapper_preserves_a_measured_threat_until_guard_becomes_ready() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config { autopilot_shield: true, ..Config::default() };
    let (mut state, _) = guard_state(&config);
    let mut step = snapshot(&config);
    for (frame, ready) in [(1., false), (2., false), (3., true)] {
        let own = GameplayContext {
            status: if ready { status::WAIT } else { status::LANDING },
            situation: GROUND, motion_kind: 1, motion_frame: frame, motion_rate: 1.,
            ..Default::default()
        };
        step.facts.ledge.guard_ready = ready;
        step.facts.ledge.guard_threat = frame == 1.;
        decisions::sample_defensive_guard(&mut state, &step.context, &step.facts, &own, true);
        assert_eq!(state.survival.guard_output.requested == MAPPER_ZR, ready);
        if !ready {
            state.cancel_non_owner(None);
        }
    }
}

#[test]
fn shieldstun_preserves_guard_without_a_target_scan() {
    use kirby_assist_core::fighters::native_states::{situation::GROUND, status};
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let config = Config::default();
    let (mut state, _) = guard_state(&config);
    let mut step = snapshot(&config);
    step.context.policy.oos_enabled = true;
    step.context.policy.self_shielded = true;
    step.context.own.native.status = status::GUARD_DAMAGE;
    step.context.own.native.situation = GROUND;
    step.context.own.native.shield_stun_frames = Some(2);
    step.facts.rule_observation = None;
    step.facts.oos_context = Some(kirby_assist_core::policies::out_of_shield::Context {
        object: 7, kind: 6, status: status::GUARD_DAMAGE, motion: 1, frame: 4., rate: 1.,
        grounded: true, stopped: false, position: [0.; 2], facing: 1., shield_ready: false,
        can_grab: false, can_jump: false, can_up_special: false, threatened: false,
    });
    decisions::sample_grab(&mut state, &step.context, &step.facts);
    assert_eq!(state.survival.oos.output().requested, MAPPER_ZR);
    assert!(state.survival.oos.passive_guard());
}
