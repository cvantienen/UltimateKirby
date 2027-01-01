use crate::assistance::survival::auto_di;
use crate::assistance::{
    auto_spacing, autopilot_guard, out_of_shield, spot_dodge,
};
use crate::fighters::kirby;
use crate::shared::observations::gameplay::{ObservedOpponent, Opponent};

use crate::bridge::tech_types::TechAssessment;
use crate::assistance::survival::combat_assist::SdiContext;
use crate::bridge::serde;
use crate::manual_controls::ManualContext;
use crate::shared::observations::gameplay::{GameplayContext, NativeFighterPose};

/// Resolve a known target in a partial roster. Without a target, require a complete duel.
pub fn opponent_id(
    roster: &game_reader_api::objects::FightersInGame,
    unresolved: u64,
    local: u32,
    target: Option<u32>,
) -> Option<u32> {
    let unique = |id| roster.iter().filter(|&&slot| slot == Some(id)).count() == 1;
    if !unique(local) {
        return None;
    }
    if let Some(id) = target {
        return (id != local && unique(id)).then_some(id);
    }
    let mut others = roster.iter().flatten().copied().filter(|&id| id != local);
    let id = others.next()?;
    (unresolved == 0 && others.next().is_none()).then_some(id)
}

/// Only a stable enemy motion may advance a pending grab's timeout.
pub fn opponent_clock(own: &game_reader_api::Actor, enemy: &game_reader_api::Actor) -> Option<Opponent> {
    use crate::shared::observations::gameplay::MotionTiming;
    if own.id == enemy.id
        || own.team == enemy.team
        || [own, enemy].iter().any(|actor| {
            actor.present != 1 || !actor.stable_combat_pose() || actor.stopped_value() || actor.team == u64::MAX
        })
        || !crate::shared::timing::clock_known(enemy.motion, enemy.frame, enemy.rate)
    {
        return None;
    }
    Some(Opponent {
        id: enemy.id,
        status: enemy.status,
        motion: Some(MotionTiming {
            kind: enemy.motion,
            frame: enemy.frame,
            rate: enemy.rate,
            remaining: None,
        }),
        ..Opponent::default()
    })
}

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
    pub spot_observation: Option<(spot_dodge::Context, spot_dodge::GrabTargets)>,
    /// Damage-stop, launch, and survival geometry facts.
    pub damage: DamageFacts,
    /// Optional out-of-shield response context.
    pub oos_context: Option<out_of_shield::Context>,
    pub spacing_observation:
        Option<(auto_spacing::Config, GameplayContext, Option<Opponent>)>,
}
/// Own context, nearby Auto React targets and the actor being followed.
pub type RuleObservation = (
    GameplayContext,
    [Option<ObservedOpponent>; 8],
    Option<Opponent>,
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
    pub strikes: [Option<auto_spacing::Strike>; 8],
    pub targets: kirby::TripTargets,
    pub facing: f32,
    pub recovery_frames: Option<f32>,
    pub hit_now: Option<bool>,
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
    pub observe_counter: bool,
    /// Learn first-active geometry only while the current fighter has the binding.
    #[serde(default)]
    pub learn_counter: bool,
}
/// Copied policy decisions and thresholds shared with one observation pass.
#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct ObservationPolicySnapshot {
    /// Whether automatic policy actions are currently suspended.
    pub automatic_suspended: bool,
    /// Physical spacing hold captured before native queries.
    pub spacing_held: bool,
    pub spacing_allowed: bool,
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
    /// Only the saved follow-up may request a transition after a dodge.
    #[serde(default)]
    pub dodge_start: Option<crate::assistance::reaction_rules::SimpleStart>,
    /// Whether any enabled policy requests an up-special observation.
    pub want_up_special: bool,
    /// A custom grab opening with Up-B needs both the grab opportunity and Up-B.
    #[serde(default)]
    pub shield_grab_up_special: bool,
    /// First input of the current fighter's shield backup, if configured.
    #[serde(default)]
    pub backup_start: Option<crate::assistance::reaction_rules::SimpleStart>,
    /// Whether native policy inputs indicate shielding.
    pub self_shielded: bool,
    pub damage_geometry: Option<(u32, u64, Option<auto_di::BlastZone>)>,
    pub guard_clock_source: Option<u32>,
    pub grab_handoff_pending: bool,
    pub grab_handoff_target: Option<u32>,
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
