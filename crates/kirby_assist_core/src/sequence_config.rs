//! Text-file catalog and bounded controller-input recipes.
//!
//! A section identifies a fighter, menu slot and stable choice ID. Its ordered
//! [`Action`] values describe proposed buttons/sticks or observation checks, not
//! forced moves, hitboxes or animation changes. [`Sequence::default`] supplies
//! storage defaults; a text recipe still requires explicit `start_delay` and
//! nonempty `actions`. [`Catalog::parse`] checks grammar; [`Catalog::validate`]
//! additionally checks fighter/menu limits, facing blocks and reaction constraints.
//!
//! Parsing and persistence may allocate at startup or explicit save. Execution
//! receives a fixed-size recipe rather than parsing text in the frame path.
//! The private parser and editor helpers remain implementation details. The
//! separate [`sequence`] samplers are experimental building blocks, not the
//! live SD-file executor.
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::fighters::fighter_profiles::FighterProfiles;
pub use toml_format::layout;
mod library {
    //! Compact dormant recipe definitions. Only the selected fighter is expanded
    //! into owned live menus; no per-fighter static timeline allocations are leaked.
    use super::{Action, Catalog, Entry, Sequence, Template};
    use crate::config::button_bindings::{Builtin, ModeBinding};
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    use crate::config::fighter::Tuning;
    use crate::policies::reaction_rules::Rule;
    use std::collections::BTreeMap;

    #[derive(Debug)]
    struct PackedSequence {
        actions: Box<[Action]>,
        start_delay: u16,
        timeout: u16,
        spatial_timeout: u16,
        mode: Option<ModeBinding>,
        builtin: Option<Builtin>,
        while_held: bool,
        ground_only: bool,
        reaction: Rule,
    }
    impl PackedSequence {
        /// Encodes the value into its compact packed representation.
        fn pack(sequence: Sequence) -> Self {
            Self {
                actions: sequence.actions().into(),
                start_delay: sequence.start_delay,
                timeout: sequence.timeout,
                spatial_timeout: sequence.spatial_timeout,
                mode: sequence.mode,
                builtin: sequence.builtin,
                while_held: sequence.while_held,
                ground_only: sequence.ground_only,
                reaction: sequence.reaction,
            }
        }
        /// Expands the compact representation into its component values.
        fn expand(&self) -> Sequence {
            let mut sequence = Sequence {
                len: self.actions.len() as u8,
                start_delay: self.start_delay,
                timeout: self.timeout,
                spatial_timeout: self.spatial_timeout,
                mode: self.mode,
                builtin: self.builtin,
                while_held: self.while_held,
                ground_only: self.ground_only,
                reaction: self.reaction,
                ..Sequence::default()
            };
            sequence.actions[..self.actions.len()].copy_from_slice(&self.actions);
            sequence
        }
    }
    #[derive(Debug)]
    struct PackedEntry {
        slot: PresetSlot,
        choice: String,
        /// player-facing move/fighter name.
        name: Option<String>,
        default: bool,
        explicit_start: bool,
        sequence: PackedSequence,
    }
    #[derive(Debug, Default)]
    struct Fighter {
        /// player-facing move/fighter name.
        name: String,
        entries: Vec<PackedEntry>,
    }
    /// Parsed once at startup/on the explicit save worker. Dormant fighters retain
    /// only their actual action payloads, not MAX_ACTIONS-sized live tapes/menus.
    /// Lookup is indexed by native fighter identity; it never falls back to Kirby.
    #[derive(Debug, Default)]
    pub struct SequenceLibrary {
        fighters: BTreeMap<i32, Fighter>,
        entries: usize,
        pub tuning: BTreeMap<i32, Tuning>,
        pub templates: Vec<Template>,
    }
    impl SequenceLibrary {
        /// Constructs a value from the catalog.
        pub fn from_catalog(catalog: Catalog) -> Self {
            let mut library = Self {
                entries: catalog.entries.len(),
                tuning: catalog.tuning,
                templates: catalog.templates,
                ..Self::default()
            };
            for entry in catalog.entries {
                let fighter = library.fighters.entry(entry.fighter_kind).or_default();
                if fighter.name.is_empty() {
                    fighter.name = entry.fighter;
                }
                fighter.entries.push(PackedEntry {
                    slot: entry.slot,
                    choice: entry.choice,
                    name: entry.name,
                    default: entry.default,
                    explicit_start: entry.explicit_start,
                    sequence: PackedSequence::pack(entry.sequence),
                });
            }
            // Do not retain geometric spare capacity from grouping the startup Vec.
            for fighter in library.fighters.values_mut() {
                fighter.entries.shrink_to_fit();
            }
            library
        }
        /// Replace only the saved fighter, retaining every other packed fighter and shared template.
        pub fn replace_fighter(&mut self, kind: i32, mut catalog: Catalog) {
            catalog.entries.retain(|entry| entry.fighter_kind == kind);
            catalog.tuning.retain(|fighter_kind, _| *fighter_kind == kind);
            let mut replacement = Self::from_catalog(catalog);
            if let Some(old) = self.fighters.remove(&kind) {
                self.entries -= old.entries.len();
            }
            self.tuning.remove(&kind);
            if let Some(fighter) = replacement.fighters.remove(&kind) {
                self.entries += fighter.entries.len();
                self.fighters.insert(kind, fighter);
            }
            self.tuning.extend(replacement.tuning);
        }
        /// Returns the number of stored elements.
        pub fn len(&self) -> usize {
            self.entries
        }
        pub fn is_empty(&self) -> bool {
            self.entries == 0
        }
        pub fn fighter_entries(&self, kind: i32) -> usize {
            self.fighters.get(&kind).map_or(0, |f| f.entries.len())
        }
        /// Creation/change-of-fighter only. Generic templates are shared separately
        /// by the identity registry; no other fighter is expanded or scanned here.
        pub fn for_fighter(&self, kind: i32) -> Catalog {
            let entries = self.fighters.get(&kind).map_or_else(Vec::new, |fighter| {
                fighter
                    .entries
                    .iter()
                    .map(|entry| Entry {
                        fighter_kind: kind,
                        fighter: fighter.name.clone(),
                        slot: entry.slot,
                        choice: entry.choice.clone(),
                        name: entry.name.clone(),
                        default: entry.default,
                        explicit_start: entry.explicit_start,
                        sequence: entry.sequence.expand(),
                    })
                    .collect()
            });
            let mut tuning = BTreeMap::new();
            if let Some(value) = self.tuning.get(&kind) {
                tuning.insert(kind, *value);
            }
            Catalog {
                entries,
                tuning,
                ..Catalog::default()
            }
        }
        /// Useful for startup diagnostics/host checks, never needed by frame policy.
        pub fn action_slots(&self) -> usize {
            self.fighters
                .values()
                .flat_map(|f| &f.entries)
                .map(|e| e.sequence.actions.len())
                .sum()
        }
    }
}
mod parser;
pub mod persist;
pub mod toml_format;
pub use library::SequenceLibrary;
pub use parser::validate_facing_blocks;
use parser::{parse_slot, slot_name, valid_id, words_id};
/// Maximum number of actions in a sequence.
pub const MAX_ACTIONS: usize = 32;
/// Maximum size of a sequence file in bytes.
pub const MAX_FILE_BYTES: u64 = 512 * 1024;
/// Maximum number of frames in a sequence.
pub const MAX_SEQUENCE_FRAME_COUNT: u16 = 3600;
// Admission bound only: parser allocation uses the actual header count, and
// without removing any saved choices; the 512 KiB file limit remains unchanged.
/// Maximum number of entries in the sequence library.
pub const MAX_ENTRIES: usize = 2432;

named_enum! {
    /// Physical, fighter-relative and ledge-relative input directions.
    #[derive(Default)]
    pub enum Direction {
        #[default]
        Opponent => "opponent" | "enemy" | "toward" | "towards" | "toward_opponent"
            | "towards_opponent" | "toward_enemy" | "towards_enemy",
        AwayFromOpponent => "away_from_opponent" | "away" | "away_from_enemy",
        Ledge => "ledge",
        Inward => "inward",
        Outward => "outward",
        Facing => "facing" | "forward",
        Backward => "backward" | "back",
        SavedLedge => "saved_ledge" | "toward_saved_ledge",
        AwayFromLedge => "away_from_ledge" | "away_from_saved_ledge",
    }
}

impl Direction {
    /// Directions resolved against saved ledge geometry; onstage reaction
    /// recipes have none.
    pub fn needs_ledge(self) -> bool {
        matches!(
            self,
            Self::Ledge | Self::Inward | Self::Outward | Self::SavedLedge | Self::AwayFromLedge
        )
    }

    /// Returns the display label for the value.
    pub fn label(self) -> &'static str {
        match self {
            Self::Opponent => "Opponent",
            Self::AwayFromOpponent => "Away from opponent",
            Self::Ledge => "Ledge (legacy)",
            Self::Inward => "Inward",
            Self::Outward => "Outward",
            Self::Facing => "Facing",
            Self::Backward => "Backward",
            Self::SavedLedge => "Toward saved ledge",
            Self::AwayFromLedge => "Away from saved ledge",
        }
    }
}
/// Specifies how to check the range for an action or condition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RangeCheck {
    Ignore,
    Verify(
        /// Carries the verification threshold in `RangeCheck`.
        f32,
    ),
    FighterGrabRange,
    /// Check once on entry and cancel immediately when outside standing reach.
    FighterGrabRangeInstant,
}

named_enum! {
    pub enum Condition {
        SelfGrounded => "self_grounded",
        SelfAirborne => "self_airborne",
        EnemyGrounded => "enemy_grounded",
        EnemyAirborne => "enemy_airborne",
        EnemyShielding => "enemy_shielding",
        EnemyNotShielding => "enemy_not_shielding",
        EnemyInFront => "enemy_in_front",
        EnemyBehind => "enemy_behind",
        EnemyWithin => "enemy_within",
        EnemyOutside => "enemy_outside",
        EnemyYWithin => "enemy_y_within",
        EnemyYOutside => "enemy_y_outside",
        EnemyNextXWithin => "enemy_next_x_within",
        EnemyNextXOutside => "enemy_next_x_outside",
    }
}
impl Condition {
    /// Determines whether the action requires an enemy target.
    pub fn needs_enemy(self) -> bool {
        !matches!(self, Self::SelfGrounded | Self::SelfAirborne)
    }
    pub fn has_distance(self) -> bool {
        self.distance_choices().is_some()
    }

    pub(crate) fn is_max_distance(self) -> bool {
        matches!(self, Self::EnemyWithin | Self::EnemyYWithin | Self::EnemyNextXWithin)
    }

    // Keep the comparison fixed when changing the measurement.
    pub(crate) fn distance_choices(self) -> Option<[Self; 3]> {
        use Condition::*;
        match self {
            EnemyWithin | EnemyYWithin | EnemyNextXWithin =>
                Some([EnemyWithin, EnemyYWithin, EnemyNextXWithin]),
            EnemyOutside | EnemyYOutside | EnemyNextXOutside =>
                Some([EnemyOutside, EnemyYOutside, EnemyNextXOutside]),
            _ => None,
        }
    }
}
named_enum! {
    #[derive(Default)]
    pub enum InputReference {
        #[default]
        Screen => "screen",
        Facing => "facing",
        Opponent => "opponent",
    }
}
impl InputReference {
    fn parse(s: &str) -> Result<Self, String> {
        Self::from_token(s)
            .ok_or_else(|| "input reference must be screen, facing or opponent".into())
    }
}
/// Canonical button spellings, in the order saves list chords.
const BUTTON_TOKENS: [(u32, &str); 8] = [
    (crate::shared::native_input::MAPPER_A, "a"),
    (crate::shared::native_input::MAPPER_B, "b"),
    (crate::shared::native_input::MAPPER_X, "x"),
    (crate::shared::native_input::MAPPER_Y, "y"),
    (crate::shared::native_input::MAPPER_L, "l"),
    (crate::shared::native_input::MAPPER_R, "r"),
    (crate::shared::native_input::MAPPER_ZL, "zl"),
    (crate::shared::native_input::MAPPER_ZR, "zr"),
];

/// Represents a single action that can be performed by a fighter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Action {
    #[default]
    Empty,
    /// Literal canonical controller input, with no action-readiness gate.
    Input {
        buttons: u32,
        stick: [f32; 2],
        frames: u8,
        relative: bool,
    },
    /// Literal input with horizontal axis toward (+) / away from (-) the target.
    /// Direction is captured at step entry; requires a fresh observed target.
    OpponentInput {
        buttons: u32,
        stick: [f32; 2],
        frames: u8,
    },
    /// Simultaneous gameplay buttons and both sticks; no readiness/move writes.
    Controller {
        buttons: u32,
        stick: [f32; 2],
        cstick: [f32; 2],
        frames: u8,
        reference: InputReference,
        cstick_reference: InputReference,
    },
    /// Repeated literal pulses; release stick/buttons between presses.
    Tap {
        buttons: u32,
        stick: [f32; 2],
        hold: u8,
        gap: u8,
        frames: u16,
    },
    CStick { stick: [f32; 2], frames: u8 },
    /// Skip when already near; otherwise chase for exactly frames before continuing.
    Chase { gap: f32, strength: f32, frames: u8 },
    Wait(
        /// Carries the number of frames to wait in `Action`.
        u8,
    ),
    Face(
        /// Carries the facing direction in `Action`.
        Direction,
    ),
    IfFacingLedge { away: bool },
    /// Instant current opponent-side branch; no turn or input is performed.
    IfFacingOpponent { away: bool },
    ElseFacing,
    EndFacing,
    /// Input-only positioning at a locked ledge's inward offset.
    LedgePosition {
        offset: f32,
        strength: f32,
        tolerance: f32,
        brake: f32,
        frames: u16,
    },
    Approach {
        airborne: bool,
        strength: f32,
        frames: u8,
        gap: f32,
    },
    Walk {
        direction: Direction,
        units: f32,
        strength: f32,
        min_gap: Option<f32>,
    },
    Run { direction: Direction, units: f32 },
    /// Timed horizontal stick; resolves its spatial direction each update.
    Drift {
        direction: Direction,
        strength: f32,
        frames: u8,
    },
    Range(
        /// Carries the range condition in `Action`.
        RangeCheck,
    ),
    ShieldUntilBlock(
        /// Carries the maximum shield duration in `Action`.
        u8,
    ),
    /// Grounded shield until a fresh physical input takes control.
    ShieldUntilManual,
    /// Continue if true, else wait up to `wait` native frames, then end. Zero is immediate.
    Check {
        condition: Condition,
        value: f32,
        wait: u8,
    },
}

impl Action {
    /// One continuous button/stick report. Taps and C-stick pulses have their own edges.
    pub(crate) fn held_input(self) -> Option<(u32, [f32; 2], [f32; 2], u8)> {
        match self {
            Self::Input { buttons, stick, frames, .. }
            | Self::OpponentInput { buttons, stick, frames } => Some((buttons, stick, [0.; 2], frames)),
            Self::Controller { buttons, stick, cstick, frames, .. } => Some((buttons, stick, cstick, frames)),
            _ => None,
        }
    }

    /// Raw axes and total duration. A tap's budget includes its release frames.
    pub(crate) fn literal_input(self) -> Option<(u32, [f32; 2], [f32; 2], u16)> {
        match self {
            Self::Tap { buttons, stick, frames, .. } => Some((buttons, stick, [0.; 2], frames)),
            Self::CStick { stick, frames } => Some((0, [0.; 2], stick, u16::from(frames))),
            _ => self.held_input().map(|(buttons, stick, right, n)| (buttons, stick, right, u16::from(n))),
        }
    }

    pub(crate) fn requests_grab(self) -> bool {
        self.literal_input().is_some_and(|(buttons, ..)| buttons & crate::shared::native_input::SEQUENCE_GRAB_BUTTONS != 0)
    }

    /// Onstage reaction recipes have no saved ledge geometry.
    pub fn needs_ledge(self) -> bool {
        match self {
            Self::IfFacingLedge { .. } | Self::LedgePosition { .. } => true,
            Self::Face(direction)
            | Self::Walk { direction, .. }
            | Self::Run { direction, .. }
            | Self::Drift { direction, .. } => direction.needs_ledge(),
            _ => false,
        }
    }
}
/// Bounded input tape plus activation metadata.
///
/// Only the first `len` actions are meaningful; keep `len <= MAX_ACTIONS` when
/// constructing a value in Rust. Durations are native-progress input frames,
/// not attack startup or wall-clock milliseconds. A default value is empty and
/// is not, by itself, a valid executable text recipe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sequence {
    /// Fixed storage; trailing unused elements remain `Action::Empty`.
    pub actions: [Action; MAX_ACTIONS],
    /// Number of initialized actions, bounded by `MAX_ACTIONS`.
    pub len: u8,
    /// Neutral input frames before the first action; text range 0–3600.
    pub start_delay: u16,
    /// Whole-tape native-progress budget; text range 1–3600, default 3600.
    pub timeout: u16,
    /// Budget for supported observation-dependent steps; default 60 frames.
    pub spatial_timeout: u16,
    pub mode: Option<crate::config::button_bindings::ModeBinding>,
    pub builtin: Option<crate::config::button_bindings::Builtin>,
    pub while_held: bool,
    /// Opt-in: stop this tape if the fighter becomes airborne.
    pub ground_only: bool,
    pub reaction: crate::policies::reaction_rules::Rule,
}
impl Default for Sequence {
    fn default() -> Self {
        Self {
            actions: [Action::Empty; MAX_ACTIONS],
            len: 0,
            start_delay: 0,
            timeout: MAX_SEQUENCE_FRAME_COUNT,
            spatial_timeout: 60,
            mode: None,
            builtin: None,
            while_held: false,
            ground_only: false,
            reaction: crate::policies::reaction_rules::Rule::default(),
        }
    }
}
impl Sequence {
    /// Returns the actions represented by the parsed input.
    pub fn actions(&self) -> &[Action] {
        &self.actions[..usize::from(self.len).min(MAX_ACTIONS)]
    }
}
/// Represents a single entry in the catalog, corresponding to a specific fighter and preset slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub fighter_kind: i32,
    pub fighter: String,
    pub slot: PresetSlot,
    pub choice: String,
    /// player-facing move/fighter name.
    pub name: Option<String>,
    pub default: bool,
    explicit_start: bool,
    pub sequence: Sequence,
}

impl Entry {
    pub fn table_name(&self) -> String {
        format!("{}.{}.{}", self.fighter, parser::slot_name(self.slot), self.choice)
    }
}

/// Inert, fighter-independent Training editor starter; never a live response.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    /// Stable text identifier from `[template.ID]`, not a battle-object ID.
    pub id: String,
    /// Human-readable starter label shown in the generic template picker.
    pub name: String,
    pub sequence: Sequence,
}
/// Sets the upper bound for templates.
pub const MAX_TEMPLATES: usize = 64;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    entries: Vec<Entry>,
    pub templates: Vec<Template>,
    pub universal: Option<String>,
    pub tuning: std::collections::BTreeMap<i32, crate::config::fighter::Tuning>,
}
#[cfg(test)]
#[path = "../tests/unit/sequence_config.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/sequence_facing_blocks.rs"]
mod facing_block_tests;

#[cfg(test)]
#[path = "../tests/unit/sequence_templates.rs"]
mod generic_template_tests;
