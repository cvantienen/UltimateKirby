use crate::assistance::survival::auto_di;
use crate::assistance::{
    auto_spacing, autopilot_guard, counter as counter_policy, out_of_shield, spot_dodge,
};
use crate::fighters::{game_and_watch, kirby};
use crate::shared::observations::gameplay::{ObservedOpponent, Opponent};

use crate::bridge::tech_types::TechAssessment;
use crate::assistance::survival::combat_assist::SdiContext;
use crate::bridge::serde;
use crate::manual_controls::ManualContext;
use crate::shared::observations::gameplay::{GameplayContext, NativeFighterPose};

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct TechObservation {
    pub assessment: TechAssessment,
    pub clatter_remaining: f32,
    pub native_guard: bool,
    pub reaction_remaining: Option<f32>,
    pub clatter: bool,
    pub tech: bool,
    pub auto_tech_enabled: bool,
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct NativeObservationBasics {
    pub native: NativeFighterPose,
    pub sequence_input_delay: f32,
    /// Gated by DI/SDI settings, distinct from ordinary hitstop.
    pub damage_stop: bool,
}

impl NativeObservationBasics {
    pub fn gameplay_context(&self) -> GameplayContext {
        self.native.gameplay_context(self.sequence_input_delay)
    }
}

/// Copied fighter observations shared by the combat policies.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct CapturedFacts {
    /// Optional reaction-rule context and candidate targets.
    pub rule_observation: Option<RuleObservation>,
    /// Per-event readiness results for simple rules.
    pub simple_readiness: [bool; 3],
    /// Ledge, trump, and defensive guard facts.
    pub ledge: LedgeFacts,
    /// Trip, aerial follow-up, and attacker-direction facts.
    pub combat: CombatFacts,
    /// Posture target and floor-safety facts.
    pub posture: PostureFacts,
    /// Validated gameplay context for manual actions.
    pub manual_context: ManualContext,
    /// Vertical velocity copied for combo decisions.
    pub combo_velocity_y: f32,
    /// Whether dodge-response conditions were satisfied.
    pub dodge_response_ready: bool,
    /// Spot-dodge context and bounded candidate target array.
    pub spot_observation: Option<([f32; 2], spot_dodge::Context, spot_dodge::GrabTargets)>,
    /// Damage-stop, launch, and survival geometry facts.
    pub damage: DamageFacts,
    /// Optional out-of-shield response context.
    pub oos_context: Option<out_of_shield::Context>,
    /// Optional projectile-reflection mode, context, and threat.
    pub reflect_observation: Option<ReflectObservation>,
    /// Optional configured melee counter.
    pub counter_observation: Option<CounterObservation>,
    pub counter_attacker_poses: [Option<(u32, i32, u64, f32)>; 16],
    pub spacing_observation:
        Option<(auto_spacing::Config, GameplayContext, Option<Opponent>)>,
    pub counter_aim_direction: Option<f32>,
}
/// Own context, nearby Auto React targets and the actor being followed.
pub type RuleObservation = (
    GameplayContext,
    [Option<ObservedOpponent>; 8],
    Option<Opponent>,
);
/// The configured reflector mode, its context and the best incoming projectile threat.
pub type ReflectObservation = (
    game_and_watch::Config,
    game_and_watch::Context,
    Option<game_and_watch::Threat>,
);
pub type CounterObservation = (
    counter_policy::Config,
    counter_policy::Context,
    Option<counter_policy::Threat>,
);

/// Own-fighter and opponent facts for the ledge, trump and defensive-guard policies.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct LedgeFacts {
    /// Optional copied context for ledge/trump/ground rules.
    pub observation: Option<LedgeObservation>,
    /// Whether native guard input is available for a ledge response.
    pub guard_ready: bool,
    /// Whether an incoming threat requires defensive guard.
    pub guard_threat: bool,
    pub guard_assessment: autopilot_guard::IncomingAssessment,
    pub guard_context: Option<GameplayContext>,
}
/// Own context, the ledge opponent and the trump edge.
pub type LedgeObservation = (GameplayContext, Option<Opponent>, Option<[f32; 2]>);

/// Copied target and movement facts for combat and launch policies.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct CombatFacts {
    /// Native-compatible Kirby trip target context.
    pub trip_context: kirby::TripContext,
    /// Native-compatible fair follow-up context.
    pub fair_context: kirby::FairContext,
    /// Whether a fair follow-up request is pending.
    pub fair_pending: bool,
    /// Whether a fair hit window is currently active.
    pub fair_hit_window: bool,
    /// Signed attacker direction used for outward DI.
    pub outward: f32,
}

/// Captures the selected facing target and platform safety result.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct PostureFacts {
    /// Opponent-relative target side, if an opponent was observed.
    pub target: Option<f32>,
    /// Whether the proposed posture movement is safe on the current floor.
    pub floor_safe: bool,
}

/// Copied launch and environment inputs for damage survival policies.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct DamageFacts {
    /// SDI context derived from the current damage-stop observation.
    pub sdi_context: SdiContext,
    /// Optional DI context for the current launch.
    pub di_context: Option<auto_di::Context>,
    /// Cached blast-zone bounds used for trajectory analysis.
    pub geometry: Option<(u32, u64, Option<auto_di::BlastZone>)>,
    /// Copied position and blast bounds for SDI safety.
    pub safety: Option<([f32; 2], auto_di::BlastZone)>,
    /// Optional predicted launch trajectory.
    pub trajectory: Option<auto_di::Trajectory>,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct ObservationNeeds {
    /// Whether to inspect a new ledge-trump edge.
    pub find_trump_edge: bool,
    /// Whether general ledge tracking is needed.
    pub observe_ledge: bool,
    /// Whether an active ledge response needs another observation.
    pub continue_ledge_response: bool,
    /// Whether a literal sequence's ledge timeline needs observation.
    pub literal_ledge_timeline: bool,
    /// Whether a file sequence's ledge timeline needs observation.
    pub file_ledge_timeline: bool,
    /// Whether ground-specific ledge timeline facts are needed.
    pub ground_ledge_timeline: bool,
    /// Whether to observe the ledge-trump helper.
    pub observe_trump: bool,
    pub observe_spacing: bool,
    pub observe_guard: bool,
}
/// Copied policy decisions and thresholds shared with one observation pass.
#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct ObservationPolicySnapshot {
    /// Whether automatic policy actions are currently suspended.
    pub automatic_suspended: bool,
    /// Counter settings captured once for this observation.
    pub counter_config: Option<crate::assistance::counter::Config>,
    /// Physical spacing hold captured before native queries.
    pub spacing_held: bool,
    pub spacing_allowed: bool,
    pub counter_held: bool,
    /// Whether a trip follow-up is queued.
    pub trip_queued: bool,
    /// Whether grab dodge is enabled.
    pub grab_dodge_enabled: bool,
    /// Idle-crouch and tilt-turn mode switches.
    pub posture_modes: (bool, bool),
    /// Whether out-of-shield assistance is enabled.
    pub oos_enabled: bool,
    /// Target id currently held by out-of-shield assistance.
    pub oos_target: Option<u32>,
    /// Whether reaction rules are enabled.
    pub rules_on: bool,
    /// Target id currently locked by a reaction rule.
    pub rule_target: Option<u32>,
    /// Actor selected for the shared follow-up sample.
    pub reaction_target: Option<u32>,
    /// Target retained for a dodge follow-up.
    pub dodge_follow: Option<u32>,
    /// Whether an automatic sequence currently owns the action reservation.
    pub automatic_sequence_committed: bool,
    /// Whether an up-special receipt is pending confirmation.
    pub up_b_receipt: bool,
    /// Ground-rule distance, height, and active settings.
    pub rules_ground: Option<(f32, f32, bool)>,
    /// Simple-rule start conditions for the three rule slots.
    pub simple_starts:
        [Option<crate::assistance::reaction_rules::SimpleStart>; 3],
    /// Configured dodge lookahead in frames.
    pub dodge_lookahead: f32,
    /// Input epoch used to correlate observation with physical input.
    pub manual_input_epoch: u64,
    /// Fighter-specific tuning used for analysis.
    pub analysis_settings: crate::config::fighter::Tuning,
    /// Time/distance limits for the three automatic sequences.
    pub automatic_limits: [Option<(f32, f32)>; 3],
    /// Whether dodge rules can directly issue up-special.
    pub dodge_direct_up_b: bool,
    /// Whether any enabled policy requests an up-special observation.
    pub want_up_special: bool,
    /// Whether ordinary backup rules are available.
    pub ordinary_backup: bool,
    /// Whether native policy inputs indicate shielding.
    pub self_shielded: bool,
    pub damage_geometry: Option<(u32, u64, Option<auto_di::BlastZone>)>,
    pub reflect_config: Option<crate::fighters::game_and_watch::Config>,
    pub reflect_targets:
        Option<crate::fighters::game_and_watch::ReflectionTargets>,
    pub reflect_allowed: bool,
    pub counter_allowed: bool,
    pub counter_aim_target: Option<u32>,
    pub guard_clock_source: Option<u32>,
    pub grab_handoff_pending: bool,
    pub grab_handoff_target: Option<u32>,
    pub floor_history:
        crate::assistance::survival::tech_prediction::FloorMotionHistory,
    pub auto_tech_enabled: bool,
    pub fair_pending: bool,
}

/// Automatic-mode scope and follow-up watches derived from the policy snapshot.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct AutomaticFlags {
    /// Whether a command-grab capture link requires clock observation.
    pub capture_link: bool,
    /// Scope rules governing automatic observations.
    pub scope: crate::assistance::reaction_rules::AutomaticObservationScope,
    /// Whether Kirby-specific trip observation is enabled.
    pub trip_kirby: bool,
    /// Whether trip-target watches are active.
    pub trip_watch: bool,
    /// Used only when the configured shield-grab recipe supplies no range.
    pub fallback_grab_range: f32,
}
