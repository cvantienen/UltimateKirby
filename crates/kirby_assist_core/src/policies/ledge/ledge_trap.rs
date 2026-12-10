//! Shared ledge recognition and routing. The sole option catalog and every
//! fighter-specific input schedule live in startup-loaded sequences.txt.
//! No fighter recipe, move-start delay, hitbox window or retry engine lives here.
use crate::fighters::fighter_profiles::presets::PresetSlot;
pub use crate::shared::native_input::ASSIST_BUTTONS;
use crate::shared::native_input::MAPPER_L;
mod attempt {
    //! Read-only native-progress clock; no fighter timing, retries or wall-clock input scheduling.
    use super::{GameplayContext, Opponent};
    /// Type alias for the `Stamp` data used by this policy.
    type Stamp = (i32, u64, f32, f32);
    /// Runtime Smash data carried by `NativeAttempt`.
    #[derive(Default)]
    pub(crate) struct NativeAttempt {
        /// Runtime previous value used by NativeAttempt..
        previous: Option<Stamp>,
        /// Runtime previous enemy value used by NativeAttempt..
        previous_enemy: Option<(u32, Stamp)>,
        /// Runtime enemy was fresh value used by NativeAttempt..
        enemy_was_fresh: bool,
        /// Runtime age value used by NativeAttempt..
        age: f32,
        /// Runtime expired value used by NativeAttempt..
        pub expired: bool,
    }
    impl NativeAttempt {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                previous: None,
                previous_enemy: None,
                enemy_was_fresh: false,
                age: 0.,
                expired: false,
            }
        }

        /// Rebase a completed loop without discarding native actor stamps.
        pub fn consume(&mut self, frames: f32) {
            self.age -= frames;
        }
        /// Returns the `elapsed` result.
        pub fn elapsed(&self) -> f32 {
            self.age
        }
        /// Advances the pause.
        pub fn advance_pause(
            &mut self,
            ctx: GameplayContext,
            enemy: Option<Opponent>,
            timeout: u16,
        ) {
            if ctx.stopped {
                self.enemy_was_fresh = false;
                return;
            }
            if ctx.motion_kind == crate::shared::timing::NO_MOTION_KIND
                || !ctx.motion_frame.is_finite()
                || ctx.motion_frame < 0.0
                || !ctx.motion_rate.is_finite()
                || ctx.motion_rate < 0.0
            {
                self.expired = true;
                return;
            }
            let current = (
                ctx.status,
                ctx.motion_kind,
                ctx.motion_frame,
                ctx.motion_rate,
            );
            let own = progress(self.previous, current);
            let fresh = enemy
                .and_then(|e| {
                    e.motion
                        .map(|m| (e.id, (e.status, m.kind, m.frame, m.rate)))
                })
                .filter(|(_, m)| {
                    m.1 != 0 && m.2.is_finite() && m.2 >= 0.0 && m.3.is_finite() && m.3 > 0.0
                });
            let other = fresh
                .and_then(|(id, m)| {
                    self.previous_enemy
                        .filter(|(before, _)| *before == id)
                        .map(|(_, before)| progress(Some(before), m))
                })
                .unwrap_or(0.0);
            // Prefer our clock; never add the two actors' elapsed times. After a
            // missing opponent sample or hitstop, rebase instead of charging a gap.
            // Shield/edge balancing may hold a pose at a positive reported rate;
            // only these known static states opt into opponent-clock fallback.
            let delta = if own > 0.0 {
                own
            } else if super::needs_opponent_clock(ctx.status, ctx.motion_rate)
                && self.enemy_was_fresh
            {
                other
            } else {
                0.0
            };
            self.previous = Some(current);
            if let Some(stamp) = fresh {
                self.previous_enemy = Some(stamp);
            }
            self.enemy_was_fresh = fresh.is_some();
            if !delta.is_finite() || !(0.0..=8.0).contains(&delta) {
                self.expired = true;
                return;
            }
            // Motion frames are f32; tiny division error must not turn an exact
            // one-frame wait into two. This is precision normalization, not delay.
            let nearest = delta.round();
            let delta = if (delta - nearest).abs() < 0.001 {
                nearest
            } else {
                delta
            };
            self.age += delta;
            let nearest = self.age.round();
            if (self.age - nearest).abs() < 0.001 {
                self.age = nearest;
            }
            self.expired |= self.age > f32::from(timeout);
        }
    }
    /// Returns the `progress` result.
    fn progress(previous: Option<Stamp>, current: Stamp) -> f32 {
        let Some(p) = previous else {
            return 0.0;
        };
        if p.3 == 0.0 && current.3 == 0.0 {
            return 0.0;
        }
        if p.0 != current.0 || p.1 != current.1 {
            return 1.0;
        }
        if current.2 < p.2 {
            return 1.0;
        } // One observed animation wrap.
        if current.2 == p.2 {
            return 0.0;
        }
        // Locomotion and special phases can change rate within one motion.
        // Dividing a new-rate update by the old rate can invent a missed frame.
        // Normalize only an exact single update; real gaps still abort.
        let advance = current.2 - p.2;
        if ((1..=8).contains(&current.0)
            || current.0 >= crate::fighters::native_states::status::SPECIAL_N)
            && !super::sequence_interrupted(current.0)
            && p.3 > 0.0
            && current.3 > 0.0
            && (p.3 - current.3).abs() > 0.0001
            && (advance - current.3).abs() <= 0.001 * current.3.max(1.0)
        {
            return 1.0;
        }
        let rate = if p.3 > 0.0 {
            p.3
        } else if current.3 > 0.0 {
            current.3
        } else {
            return 0.0;
        };
        (current.2 - p.2) / rate
    }

    #[cfg(test)]
    include!("../../../tests/unit/policy_ledge_trap_attempt.rs");
}
pub(crate) use attempt::NativeAttempt;
#[path = "ledge_trap/file_timeline.rs"]
mod file_timeline;
pub use file_timeline::Timeline as InputTimeline;
mod identity {
    //! Fighter identities only; no option lists, move recipes or schedules.
    /// Available `ResponseImplementation` choices for the Smash assistance menu.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ResponseImplementation {
        /// `Kirby` option in the `ResponseImplementation` Smash policy state.
        Kirby,
        /// `Luigi` option in the `ResponseImplementation` Smash policy state.
        Luigi,
        /// `CaptainFalcon` option in the `ResponseImplementation` Smash policy state.
        CaptainFalcon,
        /// `Mario` option in the `ResponseImplementation` Smash policy state.
        Mario,
        /// `DonkeyKong` option in the `ResponseImplementation` Smash policy state.
        DonkeyKong,
        /// `Link` option in the `ResponseImplementation` Smash policy state.
        Link,
        /// `Samus` option in the `ResponseImplementation` Smash policy state.
        Samus,
        /// `Yoshi` option in the `ResponseImplementation` Smash policy state.
        Yoshi,
        /// `Fox` option in the `ResponseImplementation` Smash policy state.
        Fox,
        /// `Pikachu` option in the `ResponseImplementation` Smash policy state.
        Pikachu,
        /// `Sonic` option in the `ResponseImplementation` Smash policy state.
        Sonic,
        /// `KingKRool` option in the `ResponseImplementation` Smash policy state.
        KingKRool,
        /// `Isabelle` option in the `ResponseImplementation` Smash policy state.
        Isabelle,
        /// `PacMan` option in the `ResponseImplementation` Smash policy state.
        PacMan,
        /// `LittleMac` option in the `ResponseImplementation` Smash policy state.
        LittleMac,
        /// `DarkSamus` option in the `ResponseImplementation` Smash policy state.
        DarkSamus,
        /// `Ness` option in the `ResponseImplementation` Smash policy state.
        Ness,
        /// `Jigglypuff` option in the `ResponseImplementation` Smash policy state.
        Jigglypuff,
        /// `Peach` option in the `ResponseImplementation` Smash policy state.
        Peach,
        /// `Daisy` option in the `ResponseImplementation` Smash policy state.
        Daisy,
        /// `Bowser` option in the `ResponseImplementation` Smash policy state.
        Bowser,
        /// `Sheik` option in the `ResponseImplementation` Smash policy state.
        Sheik,
        /// `Zelda` option in the `ResponseImplementation` Smash policy state.
        Zelda,
        /// `DrMario` option in the `ResponseImplementation` Smash policy state.
        DrMario,
        /// `Pichu` option in the `ResponseImplementation` Smash policy state.
        Pichu,
        /// `Falco` option in the `ResponseImplementation` Smash policy state.
        Falco,
        /// `Marth` option in the `ResponseImplementation` Smash policy state.
        Marth,
        /// `Lucina` option in the `ResponseImplementation` Smash policy state.
        Lucina,
        /// `YoungLink` option in the `ResponseImplementation` Smash policy state.
        YoungLink,
        /// `Ganondorf` option in the `ResponseImplementation` Smash policy state.
        Ganondorf,
        /// `Mewtwo` option in the `ResponseImplementation` Smash policy state.
        Mewtwo,
        /// `Roy` option in the `ResponseImplementation` Smash policy state.
        Roy,
        /// `Chrom` option in the `ResponseImplementation` Smash policy state.
        Chrom,
        /// `MrGameAndWatch` option in the `ResponseImplementation` Smash policy state.
        MrGameAndWatch,
        /// `MetaKnight` option in the `ResponseImplementation` Smash policy state.
        MetaKnight,
        /// `Pit` option in the `ResponseImplementation` Smash policy state.
        Pit,
        /// `DarkPit` option in the `ResponseImplementation` Smash policy state.
        DarkPit,
        /// `ZeroSuitSamus` option in the `ResponseImplementation` Smash policy state.
        ZeroSuitSamus,
        /// `Wario` option in the `ResponseImplementation` Smash policy state.
        Wario,
        /// `Snake` option in the `ResponseImplementation` Smash policy state.
        Snake,
        /// `Ike` option in the `ResponseImplementation` Smash policy state.
        Ike,
        /// `Squirtle` option in the `ResponseImplementation` Smash policy state.
        Squirtle,
        /// `Ivysaur` option in the `ResponseImplementation` Smash policy state.
        Ivysaur,
        /// `Charizard` option in the `ResponseImplementation` Smash policy state.
        Charizard,
        /// `DiddyKong` option in the `ResponseImplementation` Smash policy state.
        DiddyKong,
        /// `Lucas` option in the `ResponseImplementation` Smash policy state.
        Lucas,
        /// `KingDedede` option in the `ResponseImplementation` Smash policy state.
        KingDedede,
        /// `Olimar` option in the `ResponseImplementation` Smash policy state.
        Olimar,
        /// `Lucario` option in the `ResponseImplementation` Smash policy state.
        Lucario,
        /// `Rob` option in the `ResponseImplementation` Smash policy state.
        Rob,
        /// `ToonLink` option in the `ResponseImplementation` Smash policy state.
        ToonLink,
        /// `Wolf` option in the `ResponseImplementation` Smash policy state.
        Wolf,
        /// `Villager` option in the `ResponseImplementation` Smash policy state.
        Villager,
        /// `MegaMan` option in the `ResponseImplementation` Smash policy state.
        MegaMan,
        /// `WiiFitTrainer` option in the `ResponseImplementation` Smash policy state.
        WiiFitTrainer,
        /// `RosalinaAndLuma` option in the `ResponseImplementation` Smash policy state.
        RosalinaAndLuma,
        /// `Greninja` option in the `ResponseImplementation` Smash policy state.
        Greninja,
        /// `Palutena` option in the `ResponseImplementation` Smash policy state.
        Palutena,
        /// `Robin` option in the `ResponseImplementation` Smash policy state.
        Robin,
        /// `Shulk` option in the `ResponseImplementation` Smash policy state.
        Shulk,
        /// `BowserJr` option in the `ResponseImplementation` Smash policy state.
        BowserJr,
        /// `DuckHunt` option in the `ResponseImplementation` Smash policy state.
        DuckHunt,
        /// `Ryu` option in the `ResponseImplementation` Smash policy state.
        Ryu,
        /// `Ken` option in the `ResponseImplementation` Smash policy state.
        Ken,
        /// `Cloud` option in the `ResponseImplementation` Smash policy state.
        Cloud,
        /// `Corrin` option in the `ResponseImplementation` Smash policy state.
        Corrin,
        /// `Bayonetta` option in the `ResponseImplementation` Smash policy state.
        Bayonetta,
        /// `Inkling` option in the `ResponseImplementation` Smash policy state.
        Inkling,
        /// `Ridley` option in the `ResponseImplementation` Smash policy state.
        Ridley,
        /// `Simon` option in the `ResponseImplementation` Smash policy state.
        Simon,
        /// `Richter` option in the `ResponseImplementation` Smash policy state.
        Richter,
        /// `Incineroar` option in the `ResponseImplementation` Smash policy state.
        Incineroar,
        /// `MiiBrawler` option in the `ResponseImplementation` Smash policy state.
        MiiBrawler,
        /// `MiiSwordfighter` option in the `ResponseImplementation` Smash policy state.
        MiiSwordfighter,
        /// `MiiGunner` option in the `ResponseImplementation` Smash policy state.
        MiiGunner,
        /// `IceClimbers` option in the `ResponseImplementation` Smash policy state.
        IceClimbers,
        /// `IceClimbersNana` option in the `ResponseImplementation` Smash policy state.
        IceClimbersNana,
        /// `PiranhaPlant` option in the `ResponseImplementation` Smash policy state.
        PiranhaPlant,
        /// `Joker` option in the `ResponseImplementation` Smash policy state.
        Joker,
        /// `Hero` option in the `ResponseImplementation` Smash policy state.
        Hero,
        /// `BanjoAndKazooie` option in the `ResponseImplementation` Smash policy state.
        BanjoAndKazooie,
        /// `Terry` option in the `ResponseImplementation` Smash policy state.
        Terry,
        /// `Byleth` option in the `ResponseImplementation` Smash policy state.
        Byleth,
        /// `MinMin` option in the `ResponseImplementation` Smash policy state.
        MinMin,
        /// `Steve` option in the `ResponseImplementation` Smash policy state.
        Steve,
        /// `Sephiroth` option in the `ResponseImplementation` Smash policy state.
        Sephiroth,
        /// `Pyra` option in the `ResponseImplementation` Smash policy state.
        Pyra,
        /// `Mythra` option in the `ResponseImplementation` Smash policy state.
        Mythra,
        /// `Kazuya` option in the `ResponseImplementation` Smash policy state.
        Kazuya,
        /// `Sora` option in the `ResponseImplementation` Smash policy state.
        Sora,
    }
    impl ResponseImplementation {
        /// Returns an optional `for_kind` value.
        pub fn for_kind(kind: i32) -> Option<Self> {
            match kind {
                0 => Some(Self::Mario),
                1 => Some(Self::DonkeyKong),
                2 => Some(Self::Link),
                3 => Some(Self::Samus),
                5 => Some(Self::Yoshi),
                7 => Some(Self::Fox),
                8 => Some(Self::Pikachu),
                6 => Some(Self::Kirby),
                9 => Some(Self::Luigi),
                11 => Some(Self::CaptainFalcon),
                crate::fighters::fighter_profiles::sonic::FIGHTER_KIND => Some(Self::Sonic),
                crate::fighters::fighter_profiles::krool::FIGHTER_KIND => Some(Self::KingKRool),
                crate::fighters::fighter_profiles::isabelle::FIGHTER_KIND => Some(Self::Isabelle),
                crate::fighters::fighter_profiles::pacman::FIGHTER_KIND => Some(Self::PacMan),
                crate::fighters::fighter_profiles::littlemac::FIGHTER_KIND => Some(Self::LittleMac),
                4 => Some(Self::DarkSamus),
                10 => Some(Self::Ness),
                12 => Some(Self::Jigglypuff),
                13 => Some(Self::Peach),
                14 => Some(Self::Daisy),
                15 => Some(Self::Bowser),
                16 => Some(Self::Sheik),
                17 => Some(Self::Zelda),
                18 => Some(Self::DrMario),
                19 => Some(Self::Pichu),
                20 => Some(Self::Falco),
                21 => Some(Self::Marth),
                22 => Some(Self::Lucina),
                23 => Some(Self::YoungLink),
                24 => Some(Self::Ganondorf),
                25 => Some(Self::Mewtwo),
                26 => Some(Self::Roy),
                27 => Some(Self::Chrom),
                28 => Some(Self::MrGameAndWatch),
                29 => Some(Self::MetaKnight),
                30 => Some(Self::Pit),
                31 => Some(Self::DarkPit),
                32 => Some(Self::ZeroSuitSamus),
                33 => Some(Self::Wario),
                34 => Some(Self::Snake),
                35 => Some(Self::Ike),
                36 => Some(Self::Squirtle),
                37 => Some(Self::Ivysaur),
                38 => Some(Self::Charizard),
                39 => Some(Self::DiddyKong),
                40 => Some(Self::Lucas),
                42 => Some(Self::KingDedede),
                43 => Some(Self::Olimar),
                44 => Some(Self::Lucario),
                45 => Some(Self::Rob),
                46 => Some(Self::ToonLink),
                47 => Some(Self::Wolf),
                48 => Some(Self::Villager),
                49 => Some(Self::MegaMan),
                50 => Some(Self::WiiFitTrainer),
                51 => Some(Self::RosalinaAndLuma),
                53 => Some(Self::Greninja),
                54 => Some(Self::Palutena),
                56 => Some(Self::Robin),
                57 => Some(Self::Shulk),
                58 => Some(Self::BowserJr),
                59 => Some(Self::DuckHunt),
                60 => Some(Self::Ryu),
                61 => Some(Self::Ken),
                62 => Some(Self::Cloud),
                63 => Some(Self::Corrin),
                64 => Some(Self::Bayonetta),
                65 => Some(Self::Inkling),
                66 => Some(Self::Ridley),
                67 => Some(Self::Simon),
                68 => Some(Self::Richter),
                71 => Some(Self::Incineroar),
                72 => Some(Self::MiiBrawler),
                73 => Some(Self::MiiSwordfighter),
                74 => Some(Self::MiiGunner),
                75 => Some(Self::IceClimbers),
                76 => Some(Self::IceClimbersNana),
                81 => Some(Self::PiranhaPlant),
                82 => Some(Self::Joker),
                83 => Some(Self::Hero),
                84 => Some(Self::BanjoAndKazooie),
                85 => Some(Self::Terry),
                86 => Some(Self::Byleth),
                87 => Some(Self::MinMin),
                88 => Some(Self::Steve),
                89 => Some(Self::Sephiroth),
                90 => Some(Self::Pyra),
                91 => Some(Self::Mythra),
                92 => Some(Self::Kazuya),
                93 => Some(Self::Sora),
                _ => None,
            }
        }
    }
}
#[path = "ledge_trap/visits.rs"]
mod visits;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;
use crate::config::settings::AssistSettings;
pub use identity::ResponseImplementation;
pub use visits::LedgeVisits;

/// `DPAD_DOWN` is a configuration value used by the Smash runtime.
pub const DPAD_DOWN: u32 = crate::shared::native_input::MAPPER_DPAD_DOWN;
/// `LEDGE_TRIGGER` is a configuration value used by the Smash runtime.
pub const LEDGE_TRIGGER: u32 = MAPPER_L;
/// `CLIFF_CATCH_MOVE` is a configuration value used by the Smash runtime.
pub const CLIFF_CATCH_MOVE: i32 = crate::fighters::native_states::status::CLIFF_CATCH_MOVE;
/// `CLIFF_WAIT` is a configuration value used by the Smash runtime.
pub const CLIFF_WAIT: i32 = crate::fighters::native_states::status::CLIFF_WAIT;
/// `CLIFF_ATTACK` is a configuration value used by the Smash runtime.
pub const CLIFF_ATTACK: i32 = crate::fighters::native_states::status::CLIFF_ATTACK;
/// `CLIFF_CLIMB` is a configuration value used by the Smash runtime.
pub const CLIFF_CLIMB: i32 = crate::fighters::native_states::status::CLIFF_CLIMB;
/// `CLIFF_ESCAPE` is a configuration value used by the Smash runtime.
pub const CLIFF_ESCAPE: i32 = crate::fighters::native_states::status::CLIFF_ESCAPE;
/// `CLIFF_JUMP1` is a configuration value used by the Smash runtime.
pub const CLIFF_JUMP1: i32 = crate::fighters::native_states::status::CLIFF_JUMP1;
/// `CLIFF_JUMP3` is a configuration value used by the Smash runtime.
pub const CLIFF_JUMP3: i32 = crate::fighters::native_states::status::CLIFF_JUMP3;
/// Held shield/edge balancing can freeze a pose at a positive reported rate.
/// Keep a read-only clock sample of the locked opponent in those states too.
pub fn needs_opponent_clock(status: i32, motion_rate: f32) -> bool {
    motion_rate == 0.0
        || matches!(
            status,
            crate::fighters::native_states::GUARD_ON
                | crate::fighters::native_states::GUARD
                | crate::fighters::native_states::status::OTTOTTO
                | crate::fighters::native_states::status::OTTOTTO_WAIT
        )
}
/// Exclusive literal-sequence ownership; pause/menu remain available.
pub const SEQUENCE_BUTTONS: u32 = ASSIST_BUTTONS
    | crate::shared::native_input::MAPPER_DPAD_BUTTONS
    | crate::manual_controls::LEFT_STICK_DIRECTIONS;
/// Native incapacitation ends an input tape. Keep ordinary get-up, attack,
/// shield, dodge and special recovery distinct from knockdown/damage.
/// Verified against pinned skyline-smash d2ca90d9, src/lua_const.rs:
/// CAPTURE_PULLED..DAMAGE_FALL, DOWN..DOWN_WAIT_CONTINUE, DOWN_DAMAGE/REFLECT_LR
/// and DAMAGE_FLY_REFLECT_JUMP_BOARD. THROW (0x40) is our attack, THROWN (0x46) is the victim.
pub use crate::fighters::native_states::sequence_interrupted;
/// Checks whether hanging.
fn is_hanging(status: i32) -> bool {
    (CLIFF_CATCH_MOVE..=CLIFF_WAIT).contains(&status)
}
/// Any native ledge state: the hang plus every option taken from it.
fn is_ledge_status(status: i32) -> bool {
    is_hanging(status) || is_ledge_option(status)
}
/// A get-up, roll, ledge attack or ledge jump.
fn is_ledge_option(status: i32) -> bool {
    option_slot(status).is_some()
}
/// Both axes of a copied native position/velocity are usable.
pub(crate) fn finite2(p: [f32; 2]) -> bool {
    p[0].is_finite() && p[1].is_finite()
}
/// Determines whether the `finite_opponent` condition holds.
/// Checks whether finite opponent.
fn finite_opponent(e: &Opponent) -> bool {
    finite2(e.position) && finite2(e.velocity)
}
/// Our own native sample is finite with a real left/right facing.
fn usable_context(ctx: GameplayContext) -> bool {
    finite2(ctx.position)
        && finite2(ctx.velocity)
        && ctx.facing.is_finite()
        && ctx.facing.abs() >= 0.5
}
/// The ledge option slot whose input recipe answers this native status.
fn option_slot(status: i32) -> Option<PresetSlot> {
    match status {
        CLIFF_CLIMB => Some(PresetSlot::Neutral),
        CLIFF_ESCAPE => Some(PresetSlot::Roll),
        CLIFF_ATTACK => Some(PresetSlot::Attack),
        CLIFF_JUMP1..=CLIFF_JUMP3 => Some(PresetSlot::Jump),
        _ => None,
    }
}
/// The response slot for an observed opponent: a ledge option it is taking (or
/// just took, as its sticky previous status shows), or a drop from the hang.
fn response_slot(enemy: Opponent, from_hang: bool) -> Option<PresetSlot> {
    option_slot(enemy.status)
        .or_else(|| option_slot(enemy.previous_status))
        .or_else(|| {
            (enemy.situation == crate::fighters::native_states::situation::AIR
                && from_hang
                && !is_hanging(enemy.status)
                && !matches!(
                    enemy.status,
                    crate::fighters::native_states::THROW
                        ..=crate::fighters::native_states::status::DAMAGE_FALL
                            | crate::fighters::native_states::status::DEAD
                            | crate::fighters::native_states::status::REBIRTH
                ))
            .then_some(PresetSlot::Drop)
        })
}

/// Acquisition can use the actual cliff anchor instead of a hanging fighter's
/// much lower root. Tracked opponents get a separate, bounded follow-up box.
pub fn in_tracking_range(
    settings: AssistSettings,
    position: [f32; 2],
    enemy: Opponent,
    tracked: bool,
) -> bool {
    if settings.distance_agnostic {
        return finite2(position) && finite2(enemy.position);
    }
    let reference = if !tracked && is_hanging(enemy.status) {
        enemy.cliff_position.unwrap_or(enemy.position)
    } else {
        enemy.position
    };
    let dx = reference[0] - position[0];
    let dy = reference[1] - position[1];
    let limits = if tracked {
        [settings.follow_range, settings.follow_vertical_range]
    } else {
        [settings.horizontal_range, settings.vertical_range]
    };
    dx.is_finite() && dy.is_finite() && dx.abs() <= limits[0] && dy.abs() <= limits[1]
}

/// Owns optional ledge playback and its current proposal; visit and positioning state remain independent.
#[derive(Default)]
pub struct Runtime {
    policy: Option<LedgeTrap>,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: None,
            output: ControllerOutput::NONE,
        }
    }
    pub fn policy(&self) -> Option<&LedgeTrap> {
        self.policy.as_ref()
    }
    pub fn acquire_policy(&mut self) -> &mut LedgeTrap {
        self.policy.get_or_insert_with(Default::default)
    }
    pub fn output(&self) -> ControllerOutput {
        self.output
    }
    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }
    pub fn discard_policy(&mut self) {
        self.policy = None;
    }
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    pub fn evaluate(&mut self, sample: impl FnOnce(&mut LedgeTrap) -> ControllerOutput) {
        self.output = sample(self.policy.get_or_insert_with(Default::default));
    }
    pub fn override_positioning(&mut self, output: ControllerOutput) {
        if output.owned != 0 {
            self.output = output;
        }
    }
    pub fn preview(&mut self, slot: PresetSlot) {
        let mut policy = LedgeTrap::default();
        policy.request_preview(slot);
        self.policy = Some(policy);
    }
}

/// Runtime Smash data carried by `LedgeTrap`.
#[derive(Default)]
pub struct LedgeTrap {
    /// selected opponent/projectile target.
    target: Option<u32>,
    /// Runtime preview value used by LedgeTrap..
    preview: Option<PresetSlot>,
    /// Runtime slot value used by LedgeTrap..
    slot: Option<PresetSlot>,
    /// Runtime anchor value used by LedgeTrap..
    anchor: Option<[f32; 2]>,
    /// Runtime inward value used by LedgeTrap..
    inward: f32,
    /// Runtime last status value used by LedgeTrap..
    last_status: i32,
    /// Runtime observed velocity value used by LedgeTrap..
    observed_velocity: [f32; 2],
    /// Runtime file timeline value used by LedgeTrap..
    file_timeline: Option<file_timeline::Timeline>,
    /// Runtime complete value used by LedgeTrap..
    complete: bool,
    /// Runtime visit consumed value used by LedgeTrap..
    visit_consumed: bool,
    /// Runtime captured value used by LedgeTrap..
    captured: bool,
    /// Runtime last output value used by LedgeTrap..
    last_output: ControllerOutput,
    /// Runtime last tick value used by LedgeTrap..
    last_tick: Option<i64>,
}
impl LedgeTrap {
    /// Arm a one-shot input preview; never synthesize opponent status or game state.
    pub fn request_preview(&mut self, slot: PresetSlot) {
        *self = Self {
            preview: Some(slot),
            ..Self::default()
        };
    }
    /// Determines whether the `preview_active` condition holds.
    pub fn preview_active(&self) -> bool {
        self.preview.is_some() && !self.complete
    }
    /// Determines whether the `manual_after_response` condition holds.
    pub fn manual_after_response(&self) -> bool {
        self.complete
    }
    /// Determines whether the `file_timeline_active` condition holds.
    pub fn file_timeline_active(&self) -> bool {
        self.file_timeline.is_some()
    }
    /// Determines whether the `file_needs_ground` condition holds.
    pub fn file_needs_ground(&self) -> bool {
        self.file_timeline
            .as_ref()
            .is_some_and(|t| t.needs_ground())
    }
    /// Determines whether the `file_inputs_only` condition holds.
    pub fn file_inputs_only(&self) -> bool {
        self.file_timeline.as_ref().is_some_and(|t| t.inputs_only())
    }
    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Determines whether the `engaged` condition holds.
    fn engaged(&self) -> bool {
        self.preview.is_some() || self.target.is_some() || self.file_timeline.is_some()
    }
    /// Determines whether response observation.
    pub fn needs_response_observation(&self) -> bool {
        !self.complete && self.engaged()
    }
    /// Returns an optional `observation_target` value.
    pub fn observation_target(&self) -> Option<u32> {
        self.target.filter(|_| self.needs_response_observation())
    }
    /// Determines whether the `reserves_response` condition holds.
    pub fn reserves_response(&self, enemy: Option<Opponent>) -> bool {
        !self.visit_consumed
            && !self.complete
            && (self.engaged()
                || enemy
                    .is_some_and(|e| is_ledge_status(e.status) || is_hanging(e.previous_status)))
    }
    /// Determines whether the `committed_input_pending` condition holds.
    pub fn committed_input_pending(&self) -> bool {
        self.file_timeline_active()
    }
    /// The selected walking step owns this analog input, not a movement/physics override.
    pub fn requested_walk_stick(&self) -> Option<[f32; 2]> {
        self.file_timeline
            .as_ref()
            .filter(|t| t.walking())
            .and(self.last_output.stick)
    }
    /// Determines whether the `requests_attack_hold` condition holds.
    pub fn requests_attack_hold(&self) -> bool {
        self.file_timeline.as_ref().is_some_and(|t| t.attack_hold())
    }
    /// Returns an optional `requested_right_stick` value.
    pub fn requested_right_stick(&self) -> Option<[f32; 2]> {
        self.file_timeline.as_ref().map(|t| t.right_stick())
    }
    /// Determines whether the `owns_jump_state` condition holds.
    pub fn owns_jump_state(&self, status: i32) -> bool {
        self.file_timeline_active() && !sequence_interrupted(status)
    }
    /// Updates the `prepare_stance` state using the supplied inputs.
    pub fn prepare_stance(&mut self, anchor: [f32; 2], inward: f32) {
        if finite2(anchor) && inward.is_finite() {
            self.anchor = Some(anchor);
            self.inward = inward.signum();
        }
    }
    /// Determines whether the `owns_roll_navigation` condition holds.
    pub fn owns_roll_navigation(&self) -> bool {
        self.file_timeline_active() && self.slot == Some(PresetSlot::Roll)
    }
    /// Returns the `observed_target_velocity` result.
    pub fn observed_target_velocity(&self) -> [f32; 2] {
        self.observed_velocity
    }
    /// Returns the `action_name` result.
    pub fn action_name(&self) -> &'static str {
        if self.visit_consumed {
            "await_new_ledge_visit"
        } else if self.complete {
            "file_complete"
        } else if self.file_timeline.is_some() {
            "file_timeline"
        } else if self.target.is_some() {
            "watch_ledge"
        } else {
            "unarmed"
        }
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        settings: AssistSettings,
        tick: i64,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        if !settings.enabled
            || !ctx.held
            || !ctx.gameplay
            || self.last_tick.is_some_and(|last| tick < last)
        {
            *self = Self {
                    ..Self::default()
            };
            return ControllerOutput::default();
        }
        self.last_tick = Some(tick);
        if self.complete {
            return ControllerOutput::default();
        }
        if !usable_context(ctx) {
            return self.end_visit();
        }
        if self.file_timeline.is_some() {
            return self.continue_timeline(settings, ctx, enemy);
        }
        if let Some(slot) = self.preview {
            return self.sample_preview(settings, ctx, enemy, slot);
        }
        let Some(enemy) = enemy.filter(finite_opponent) else {
            self.target = None;
            return ControllerOutput::default();
        };
        if !in_tracking_range(settings, ctx.position, enemy, self.target == Some(enemy.id)) {
            self.target = None;
            return ControllerOutput::default();
        }
        let hang = is_hanging(enemy.status);
        let from_hang = self.target == Some(enemy.id) && is_hanging(self.last_status)
            || is_hanging(enemy.previous_status);
        let slot = response_slot(enemy, from_hang);
        if hang || slot.is_some() {
            self.target = Some(enemy.id);
            self.observed_velocity = enemy.velocity;
            if let Some(anchor) = enemy.cliff_position.filter(|p| finite2(*p)) {
                self.anchor = Some(anchor);
                if (ctx.position[0] - anchor[0]).abs() > 0.5 {
                    self.inward = (ctx.position[0] - anchor[0]).signum();
                }
            }
        }
        self.last_status = enemy.status;
        let Some(slot) = slot else {
            return ControllerOutput::default();
        };
        self.slot = Some(slot);
        self.start_timeline(settings, ctx, slot, enemy)
    }
    /// Editor preview: answer the one observed opponent with the chosen slot,
    /// whatever its native status.
    fn sample_preview(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
        slot: PresetSlot,
    ) -> ControllerOutput {
        let Some(enemy) = enemy.filter(finite_opponent) else {
            return self.end_visit();
        };
        self.target = Some(enemy.id);
        self.slot = Some(slot);
        self.anchor = enemy.cliff_position.filter(|p| finite2(*p));
        if let Some(anchor) = self.anchor {
            self.inward = (ctx.position[0] - anchor[0]).signum();
        }
        self.start_timeline(settings, ctx, slot, enemy)
    }
    /// Starts the timeline.
    fn start_timeline(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        slot: PresetSlot,
        enemy: Opponent,
    ) -> ControllerOutput {
        // No file recipe means no response. There is no compiled fighter fallback.
        // An explicitly empty row is a completed no-response choice; it must
        // not reserve other input helpers for the rest of this visit.
        let Some(sequence) = settings.sequence_overrides[slot as usize] else {
            return self.end_visit();
        };
        let timeline = file_timeline::Timeline::new(sequence, enemy);
        self.file_timeline = Some(timeline);
        self.continue_timeline(settings, ctx, Some(enemy))
    }
    /// Complete this visit without a response (or after an unusable observation).
    fn end_visit(&mut self) -> ControllerOutput {
        self.file_timeline = None;
        self.complete = true;
        self.last_output = ControllerOutput::default();
        self.last_output
    }
    /// Returns the `continue_timeline` result.
    fn continue_timeline(
        &mut self,
        settings: AssistSettings,
        ctx: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        let timeline = self.file_timeline.as_mut().expect("active timeline");
        let out = timeline.sample(settings, ctx, enemy, self.anchor, self.inward);
        if timeline.finished() {
            self.file_timeline = None;
            self.complete = true;
            self.captured = matches!(
                ctx.status,
                crate::fighters::native_states::CATCH_PULL
                    | crate::fighters::native_states::CATCH_DASH_PULL
                    | crate::fighters::native_states::status::CATCH_WAIT
                    | crate::fighters::native_states::status::CATCH_ATTACK
            );
        }
        self.last_output = out;
        out
    }
}
#[cfg(test)]
#[path = "../../../tests/unit/ledge_trap.rs"]
mod tests;
