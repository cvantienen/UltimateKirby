//! The roster-wide fighter statistics and frame-data catalog.
use super::native_states::status::{CATCH, CATCH_DASH, CATCH_TURN};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

/// Embedded roster statistics and frame-data JSON.
const DATA_FILE: &str = include_str!("../../resources/Ultimate_stats.json");
/// Schema version required from the embedded fighter-data catalog.
const DATA_SCHEMA_VERSION: u32 = 1;
/// Roster entry count required for the embedded catalog.
const EXPECTED_FIGHTER_COUNT: usize = 90;
/// Largest move-frame value accepted from the embedded catalog.
const MAX_VALID_MOVE_FRAME: u16 = 120;

// 13.0.5 Training, motion 0xa18b4d5e5, scale 1. Root-relative world sphere
// centers (forward, up, depth), right then left; native frames 3–5 = chart 4–6.
const KIRBY_DOWN_TILT: [[[[f32; 3]; 2]; 3]; 2] = [
    [
        [[18.001, 3.035, 1.969], [8.404, 1.947, 1.241]],
        [[18.882, 3.071, -4.743], [9.266, 2.017, 0.639]],
        [[16.271, 2.511, -7.229], [9.539, 2.029, -0.164]],
    ],
    [
        [[18.017, 3.009, 1.922], [8.410, 1.940, 1.228]],
        [[18.879, 3.029, -4.793], [9.268, 2.009, 0.624]],
        [[16.260, 2.467, -7.264], [9.539, 2.020, -0.179]],
    ],
];

/// Ground damage spheres measured at normal scale, in chart frames and world axes.
pub(crate) fn ground_spheres(kind: i32, name: &str, facing: f32) -> impl Iterator<Item = (u16, [f32; 3], f32)> {
    let samples = match (kind, name) {
        (super::fighter_kinds::KIRBY, "Down Tilt") => Some(&KIRBY_DOWN_TILT[usize::from(facing < 0.)]),
        _ => None,
    };
    samples.into_iter().flatten().enumerate().flat_map(move |(i, pair)| {
        pair.iter().map(move |&[x, y, z]| (4 + i as u16, [x * facing, y, z], 3.7))
    })
}

/// Standing, dash, and pivot-grab statuses used for grab-data lookup.
const GRAB_STATUSES: [i32; 3] = [CATCH, CATCH_DASH, CATCH_TURN];

/// Inclusive startup-to-last-active frame interval for one hitbox window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct Span {
    /// First active frame in this hitbox window.
    pub first: u16,
    /// Last active frame in this hitbox window.
    pub last: u16,
}

impl Span {
    /// Catalog frames are one-based and inclusive. Native motion starts at zero.
    pub fn native_frames(self) -> std::ops::Range<f32> {
        let start = f32::from(self.first) - 1.;
        start..f32::from(self.last)
    }
}

/// One named fighter statistic exactly as loaded from the embedded data catalog.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Stat {
    /// Catalog key naming the fighter statistic.
    pub key: String,
    /// Raw catalog value for the fighter statistic.
    pub value: String,
}

/// Validated frame data and motion hashes for one fighter move.
#[derive(Clone, Debug)]
pub struct MoveData {
    /// Display name of the move.
    pub name: String,
    /// Total animation frames when the catalog supplies them.
    pub total: Option<u16>,
    /// Aerial landing lag in frames, when applicable.
    pub landing_lag: Option<u16>,
    /// All validated active-hitbox frame windows.
    pub active: Vec<Span>,
    /// Native motion hashes that identify this move.
    pub motions: Vec<u64>,
    /// Whether the move may produce a whiff-punish recovery estimate.
    pub whiff_eligible: bool,
    /// Unparsed statistics retained from the source catalog.
    pub raw: Vec<Stat>,
}

impl MoveData {
    pub fn has_damage_data(&self) -> bool {
        self.raw
            .iter()
            .find(|stat| stat.key == "basedamage")
            .is_some_and(|stat| !stat.value.is_empty() && stat.value != "--")
    }

    /// Returns the most recently active frame.
    pub fn last_active(&self) -> Option<u16> {
        self.active.iter().map(|span| span.last).max()
    }
}

/// Numbered jab motions share the ATTACK status. They do not have entries
/// in the catalog's motion lists. Never substitute one jab for another.
fn jab_motion(motion: u64) -> Option<&'static str> {
    use crate::shared::timing::motion_hash;
    const JABS: [(u64, &str); 3] = [
        (motion_hash("attack_11"), "Jab 1"),
        (motion_hash("attack_12"), "Jab 2"),
        (motion_hash("attack_13"), "Jab 3"),
    ];
    JABS.into_iter().find_map(|(hash, name)| (hash == motion).then_some(name))
}

/// One timing lookup for spacing, shield and counter. Numbered jabs and
/// angled attacks require an exact motion and the matching native status.
pub(crate) fn observed_attack(kind: i32, status: i32, motion: u64) -> Option<&'static MoveData> {
    use super::native_states::status as st;
    use crate::shared::timing::motion_hash;
    if let Some(name) = jab_motion(motion) {
        return if status == st::ATTACK { named_move(kind, name) } else { None };
    }
    if let Some(data) = fighter(kind)?.move_for_motion(motion) {
        return Some(data);
    }
    match status {
        st::ATTACK_S3 if [motion_hash("attack_s3_hi"), motion_hash("attack_s3_lw")].contains(&motion) =>
            named_move(kind, "Forward Tilt"),
        st::ATTACK_S4_START | st::ATTACK_S4
            if [motion_hash("attack_s4_hi"), motion_hash("attack_s4_lw")].contains(&motion) =>
            named_move(kind, "Forward Smash"),
        _ => None,
    }
}

/// Only counter startup may estimate an unlisted, unambiguous base special.
pub(crate) fn counter_special(kind: i32, status: i32, motion: u64) -> Option<&'static MoveData> {
    use super::native_states::status as st;
    use crate::shared::timing::motion_hash;
    let (prefix, ground, air) = match status {
        st::SPECIAL_N => ("Neutral B", motion_hash("special_n"), motion_hash("special_air_n")),
        st::SPECIAL_S => ("Side B", motion_hash("special_s"), motion_hash("special_air_s")),
        st::SPECIAL_HI => ("Up B", motion_hash("special_hi"), motion_hash("special_air_hi")),
        st::SPECIAL_LW => ("Down B", motion_hash("special_lw"), motion_hash("special_air_lw")),
        _ => return None,
    };
    if motion != ground && motion != air { return None; }
    unique(fighter(kind)?.moves.iter().filter(|m| m.name.starts_with(prefix)))
}

/// Resolve the last swing for spacing. A charge can still be held or released.
pub fn spacing_attack(kind: i32, status: i32, motion: u64) -> Option<&'static MoveData> {
    use super::native_states::status as st;
    match status {
        st::ATTACK_S4_START | st::ATTACK_S4_HOLD | st::ATTACK_LW4_START | st::ATTACK_LW4_HOLD
            | st::ATTACK_HI4_START | st::ATTACK_HI4_HOLD => None,
        st::ATTACK..=st::ATTACK_AIR => observed_attack(kind, status, motion),
        _ => None,
    }
}

/// Time left to punish after the last active frame, limited by both the
/// native cancel clock and the catalog. Startup and multi-hit gaps are unsafe.
pub fn punish_recovery(
    kind: i32, status: i32, motion: crate::shared::observations::gameplay::MotionTiming, remaining: f32,
) -> Option<f32> {
    if !crate::shared::timing::clock_known(motion.kind, motion.frame, motion.rate)
        || !remaining.is_finite() || remaining <= 0.
    { return None; }
    let (last, total) = if matches!(status, CATCH | CATCH_DASH | CATCH_TURN) {
        (u16::from(ordinary_grab(kind, status)?.last), None)
    } else {
        let data = spacing_attack(kind, status, motion.kind)?;
        // Chained jabs and landing aerials can end before their animation.
        if !data.whiff_eligible { return None; }
        (data.last_active()?, data.total)
    };
    // The inclusive one-based last frame is the exclusive native end.
    if motion.frame < f32::from(last) { return None; }
    let deadline = total.map_or(remaining, |end| {
        remaining.min((f32::from(end) - motion.frame) / motion.rate)
    });
    (deadline > 0.).then_some(deadline)
}

/// Remaining lifetime of an already measured attack. A catalog gap permits
/// current overlap only. An unlisted motion has no catalog bound.
pub fn active_remaining(kind: i32, status: i32, motion: u64, frame: f32, rate: f32) -> Option<f32> {
    if !crate::shared::timing::clock_known(motion, frame, rate) {
        return None;
    }
    let data = observed_attack(kind, status, motion)?;
    if !data.has_damage_data() {
        return None;
    }
    let first = data.active.iter().min_by_key(|span| span.first)?.native_frames();
    let end = if frame < first.start {
        // A measured early activation still expires with the first swing.
        first.end
    } else {
        data.active.iter().map(|span| span.native_frames())
            .find(|window| window.contains(&frame)).map_or(frame, |window| window.end)
    };
    Some((end - frame) / rate)
}

/// Validated statistics and move data for one roster fighter.
#[derive(Clone, Debug)]
pub struct FighterData {
    /// Native fighter-kind ID.
    pub kind: i32,
    /// Roster display name.
    pub name: String,
    /// Validated fighter-wide statistics.
    pub stats: Vec<Stat>,
    /// Validated move frame data.
    pub moves: Vec<MoveData>,
    /// First defensive frame of an unconditional down-special counter.
    pub counter_startup: Option<u8>,
}

impl FighterData {
    /// Resolves the configured move associated with the observed motion.
    pub fn move_for_motion(&self, motion: u64) -> Option<&MoveData> {
        unique(self.moves.iter().filter(|move_data| move_data.motions.contains(&motion)))
    }

    /// Returns the fighter statistic selected by the key.
    pub fn stat(&self, key: &str) -> Option<&str> {
        self.stats.iter().find(|stat| stat.key == key).map(|stat| stat.value.as_str())
    }

    /// The catalog includes jump squat in these out-of-shield startup times.
    pub(crate) fn out_of_shield_startup(&self, action: &str) -> Option<f32> {
        [
            ("outofshield.fastestmoves", "outofshield.1"),
            ("outofshield.2ndfastestmoves", "outofshield.2"),
            ("outofshield.3rdfastestmoves", "outofshield.3"),
        ].into_iter().filter_map(|(moves, frames)| {
            let listed = self.stat(moves)?.split(',').flat_map(|group| group.split(" or "))
                .map(str::trim).any(|name| {
                    name.eq_ignore_ascii_case(action)
                        || action == "UpB" && name.eq_ignore_ascii_case("Up B")
                });
            if !listed { return None; }
            self.numeric_stat(frames).filter(|t| (1.0..=120.0).contains(t))
        }).min_by(f32::total_cmp)
    }

    /// Returns the numeric fighter statistic selected by the key.
    pub fn numeric_stat(&self, key: &str) -> Option<f32> {
        self.stat(key)?.parse().ok()
    }
}

/// Startup, active-window, and optional reach data for one grab type.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, Deserialize)]
pub struct GrabReference {
    /// First frame on which the grab box is active.
    pub first: u8,
    /// Last frame on which the grab box is active.
    pub last: u8,
    /// Optional root-relative grab reach from the data catalog.
    pub reach: Option<f32>,
}

/// Top-level shape of the embedded fighter-data JSON file.
#[derive(Deserialize)]
struct DataFile {
    /// Schema version declared by the embedded fighter-data file.
    schema_version: u32,
    /// Serialized roster entries from the embedded fighter-data file.
    fighters: Vec<FighterRecord>,
}

/// Serialized fighter entry read from the embedded data catalog.
#[derive(Deserialize)]
struct FighterRecord {
    /// Native fighter-kind ID from the serialized record.
    kind: i32,
    /// Roster name from the serialized record.
    name: String,
    /// Serialized fighter-wide statistics.
    stats: Vec<Stat>,
    /// Serialized move frame data.
    moves: Vec<MoveRecord>,
}

/// Serialized move frame-data entry from the embedded data catalog.
#[derive(Deserialize)]
struct MoveRecord {
    /// Serialized move name.
    name: String,
    /// Serialized total animation frames.
    total: Option<u16>,
    /// Serialized aerial landing lag.
    landing_lag: Option<u16>,
    /// Serialized active-frame intervals.
    active: Vec<[u16; 2]>,
    /// Serialized native motion names or hashes.
    motions: Vec<String>,
    /// Serialized permission to estimate whiff recovery.
    whiff_eligible: bool,
    /// Additional move statistics retained by key.
    raw: BTreeMap<String, String>,
}

/// Native grab status paired with standing, dash, and pivot reference data.
type GrabFacts = (i32, [Option<GrabReference>; 3]);
/// Lazily parsed and validated roster fighter data.
static FIGHTERS: OnceLock<Result<Vec<FighterData>, String>> = OnceLock::new();
/// Lazily derived grab startup, active-window, and reach data.
static GRAB_FACTS: OnceLock<Vec<GrabFacts>> = OnceLock::new();

pub fn standing_reach(kind: i32, scale: f32) -> Option<f32> {
    if !(0.01..=10.).contains(&scale) { return None; }
    Some(ordinary_grab(kind, CATCH)?.reach? * scale)
}

/// Parses and validates the embedded roster-wide fighter-data catalog.
fn load_fighters() -> Result<Vec<FighterData>, String> {
    let file: DataFile = serde_json::from_str(DATA_FILE)
        .map_err(|error| format!("cannot parse embedded Ultimate_stats.json: {error}"))?;
    if file.schema_version != DATA_SCHEMA_VERSION {
        return Err(format!("unsupported Ultimate_stats.json schema version {}", file.schema_version));
    }
    if file.fighters.len() != EXPECTED_FIGHTER_COUNT {
        return Err(format!(
            "Ultimate_stats.json has {} fighter records; expected {EXPECTED_FIGHTER_COUNT}",
            file.fighters.len()
        ));
    }

    // Validate each record while converting it into the smaller runtime types.
    let fighters = file.fighters.into_iter().map(parse_fighter).collect::<Result<Vec<_>, _>>()?;

    if !fighters.windows(2).all(|pair| pair[0].kind < pair[1].kind) {
        return Err("Ultimate_stats.json fighter records must be ordered by unique kind".into());
    }
    Ok(fighters)
}

/// Validates one serialized fighter and converts it to runtime frame data.
fn parse_fighter(record: FighterRecord) -> Result<FighterData, String> {
    if record.name.is_empty() || record.stats.is_empty() || record.moves.is_empty() {
        return Err(format!(
            "fighter record {} ({}) is missing identity, stats, or frame data",
            record.kind, record.name
        ));
    }

    if record.stats.iter().any(|stat| stat.key.is_empty()) {
        return Err(format!("fighter {} has a statistic with an empty key", record.name));
    }

    let moves = record
        .moves
        .into_iter()
        .map(|move_record| parse_move(&record.name, move_record))
        .collect::<Result<Vec<_>, _>>()?;

    let counter_startup = defensive_startup(&moves);
    Ok(FighterData { kind: record.kind, name: record.name, stats: record.stats, moves, counter_startup })
}

/// Only fixed down specials with explicit activation evidence qualify. Forms,
/// loadout choices, directional belly armor and neutral specials need other facts.
/// Never substitute the retaliation's first damaging frame.
fn defensive_startup(moves: &[MoveData]) -> Option<u8> {
    let counter = unique(moves.iter().filter(|m| {
        m.name.starts_with("Down B (") && m.name != "Down B (Gut Check)"
            && !m.name.contains(',')
            && m.raw.iter().any(|stat| stat.key == "startup"
                && matches!(stat.value.split_once(' '), Some((_, label)) if
                    label.eq_ignore_ascii_case("(start of counter)")
                    || label.eq_ignore_ascii_case("(start of counter/reflect)")))
    }))?;
    let raw = counter.raw.iter().find(|stat| stat.key == "startup")?;
    let frames = raw.value.split_once(' ')?.0.parse::<u8>().ok()?;
    (1..=12).contains(&frames).then_some(frames)
}

/// Validates one serialized move and converts its active frames and motion IDs.
fn parse_move(fighter_name: &str, record: MoveRecord) -> Result<MoveData, String> {
    let active = record.active.into_iter().map(|[first, last]| Span { first, last }).collect::<Vec<_>>();
    if active.iter().any(|span| span.first == 0 || span.first > span.last) {
        return Err(format!("fighter {fighter_name} has an invalid active-frame span for {}", record.name));
    }

    // Convert readable motion names to hashes once, not during live lookups.
    let motions = record.motions.iter().map(|name| crate::shared::timing::motion_hash(name)).collect();
    let raw = record.raw.into_iter().map(|(key, value)| Stat { key, value }).collect();

    Ok(MoveData {
        name: record.name,
        total: record.total,
        landing_lag: record.landing_lag,
        active,
        motions,
        whiff_eligible: record.whiff_eligible,
        raw,
    })
}

/// Validate and initialize the embedded roster before installing live hooks.
pub fn initialize() -> Result<(), &'static str> {
    try_all().map(|_| ())
}

fn try_all() -> Result<&'static [FighterData], &'static str> {
    FIGHTERS.get_or_init(load_fighters).as_deref().map_err(String::as_str)
}

/// All fighter records, independent of player/opponent role.
pub fn all() -> &'static [FighterData] {
    try_all().unwrap_or_else(|error| panic!("invalid embedded fighter data: {error}"))
}

/// Exact native fighter-kind lookup. Unknown kinds never borrow another row.
pub fn fighter(kind: i32) -> Option<&'static FighterData> {
    let fighters = all();
    fighters
        .binary_search_by_key(&kind, |fighter| fighter.kind)
        .ok()
        .map(|index| &fighters[index])
}

/// Prepare the compact native-kind grab lookup once before live callbacks.
pub fn prepare_grab_references() -> Result<(), &'static str> {
    let fighters = try_all()?;
    GRAB_FACTS.get_or_init(|| {
        fighters
            .iter()
            .map(|fighter| {
                (fighter.kind, GRAB_STATUSES.map(|status| ordinary_grab_uncached(fighter.kind, status)))
            })
            .collect()
    });
    Ok(())
}

/// First active frame of a standing grab, before any shield-specific timing.
pub(crate) fn standing_grab_startup(kind: i32) -> Option<f32> {
    ordinary_grab(kind, CATCH).map(|grab| f32::from(grab.first))
}

/// Exact standing, dash, or pivot grab facts for any fighter-data row.
pub fn ordinary_grab(kind: i32, status: i32) -> Option<GrabReference> {
    let slot = GRAB_STATUSES.iter().position(|&known| known == status)?;
    if let Some(facts) = GRAB_FACTS.get() {
        return facts
            .binary_search_by_key(&kind, |(fighter_kind, _)| *fighter_kind)
            .ok()
            .and_then(|index| facts[index].1[slot]);
    }
    ordinary_grab_uncached(kind, status)
}

/// Reads and validates ordinary-grab data before the shared cache exists.
fn ordinary_grab_uncached(kind: i32, status: i32) -> Option<GrabReference> {
    let move_name = match status {
        CATCH => "Grab",
        CATCH_DASH => "Dash Grab",
        CATCH_TURN => "Pivot Grab",
        _ => return None,
    };
    let fighter = fighter(kind)?;
    let mut active_window = None;
    for move_data in fighter.moves.iter().filter(|move_data| {
        move_data.name == move_name || (status == CATCH && move_data.name.ends_with(" Grabs"))
    }) {
        // Some fighters have more than one grab variant. Conflicting timings
        // are unknown, so do not select one variant arbitrarily.
        let candidate = (
            move_data.active.iter().map(|span| span.first).min()?,
            move_data.active.iter().map(|span| span.last).max()?,
        );
        if active_window.is_some_and(|known| known != candidate) {
            return None;
        }
        active_window = Some(candidate);
    }
    let (first, last) = active_window?;
    if first == 0 || last < first || last > MAX_VALID_MOVE_FRAME {
        return None;
    }
    let reach = (status == CATCH).then(|| fighter.numeric_stat("grabs.grabrange")).flatten()
        .filter(|reach| reach.is_finite() && (1.0..=60.0).contains(reach));
    Some(GrabReference { first: first as u8, last: last as u8, reach })
}

/// Return one unambiguous named move; variants are never guessed.
pub fn named_move(kind: i32, name: &str) -> Option<&'static MoveData> {
    unique(fighter(kind)?.moves.iter().filter(|move_data| move_data.name == name))
}

/// The only item of `matches`; zero or several candidates are ambiguous.
fn unique<'a, T>(mut matches: impl Iterator<Item = &'a T>) -> Option<&'a T> {
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

#[cfg(test)]
#[path = "../../tests/unit/fighter_data_grab_reference_cache.rs"]
mod grab_reference_cache_tests;

/// A single unmodified tilt tap selects the standard, first or light hit.
/// Only admit unambiguous catalog entries. Distance and equipment variants
/// require additional native facts, even when several share a startup.
pub(crate) fn first_tilt(kind: i32, tilt: &str) -> Option<&'static MoveData> {
    unique(fighter(kind)?.moves.iter().filter(|data| {
        matches!(data.name.strip_prefix(tilt), Some("" | " 1" | " (Light)"))
            || matches!((tilt, data.name.as_str()),
                ("Up Tilt", "Up Tilt (Twin Pistons)")
                | ("Forward Tilt", "Forward Tilt (Oni Front Kick)")
                | ("Down Tilt", "Down Tilt (Neijiri Uraken)"))
    }))
}
