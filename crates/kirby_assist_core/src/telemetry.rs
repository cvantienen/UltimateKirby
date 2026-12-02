//! Read-only Training observations; never controller commands.
//! Empty keys select explicitly unauthenticated LAN packets; nonempty keys require HMAC.
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::net::{Ipv4Addr, SocketAddrV4};

pub const FIELD_COUNT: usize = 64;
/// Additive observation group; older receivers reject it without misdecoding it.
pub const POLICY_GROUP: u16 = 10;
pub const POLICY_FEATURE_COUNT: usize = 18;
pub const FEATURE_GROUP_START: u16 = 11;
pub const FEATURE_GROUP_END: u16 = FEATURE_GROUP_START + POLICY_FEATURE_COUNT as u16 - 1;
pub const EXTENDED_OBJECT_GROUP: u16 = FEATURE_GROUP_END + 1;
pub const MAX_GROUP: u16 = EXTENDED_OBJECT_GROUP;
const LABEL_BYTES: usize = 96;

/// Fixed-size copied labels: no native pointers, allocations, or arbitrary queries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeatureDetail {
    pub configured: Option<bool>,
    pub held: Option<bool>,
    pub blockers: Option<u64>,
    pub proposed: Option<bool>,
    pub selected: Option<bool>,
    pub target: Option<u32>,
    pub committed: Option<bool>,
    mode: [u8; LABEL_BYTES],
    recipe: [u8; LABEL_BYTES],
}
impl FeatureDetail {
    pub fn new(configured: Option<bool>, mode: &str, recipe: &str) -> Self {
        fn label(text: &str) -> [u8; LABEL_BYTES] {
            let mut end = text.len().min(LABEL_BYTES);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            let mut value = [0; LABEL_BYTES];
            value[..end].copy_from_slice(&text.as_bytes()[..end]);
            value
        }
        Self {
            configured,
            held: None,
            blockers: None,
            proposed: None,
            selected: None,
            target: None,
            committed: None,
            mode: label(mode),
            recipe: label(recipe),
        }
    }
    pub fn observe_policy(&mut self, snapshot: crate::diagnostics::modes::Snapshot, feature: usize) {
        use crate::{action_owner::Owner, diagnostics::modes::bit};
        let owners = [Owner::Safety, Owner::Safety, Owner::Safety, Owner::Safety,
            Owner::OptionRead, Owner::Ledge, Owner::RollRead, Owner::Trip, Owner::Fair,
            Owner::Trump, Owner::Defense, Owner::Turbo, Owner::Posture, Owner::OutOfShield,
            Owner::GrabDodge, Owner::Reflect, Owner::Counter, Owner::Spacing];
        let Some(&owner) = owners.get(feature) else { return; };
        self.proposed = None;
        self.selected = None;
        let present = if feature < 4 {
            snapshot.safety & (1 << feature) != 0
        } else {
            snapshot.present & bit(owner) != 0
        };
        let mut blockers = u64::from(!snapshot.valid);
        if snapshot.valid {
            self.proposed = Some(present);
            self.selected = Some(present && snapshot.winner == Some(owner));
            if present && snapshot.winner.is_some_and(|winner| winner != owner) {
                blockers |= 8;
            }
        }
        if self.held == Some(false) && self.configured == Some(true) { blockers |= 16; }
        self.blockers = Some(blockers);
    }
    pub fn log_text(&self, object_id: u32, kind: i32, feature: usize) -> String {
        let label = |bytes: &[u8]| {
            let end = bytes.iter().position(|v| *v == 0).unwrap_or(bytes.len());
            String::from_utf8_lossy(&bytes[..end]).into_owned()
        };
        let flag = |value: Option<bool>| match value {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        };
        format!(
            "BATTLE FEATURE {feature}: object={object_id:#x}, fighter={kind}, mode={}, recipe={}, configured={}, held={}, proposed={}, selected={}, blockers={:#x}, target={:?}, committed={}. Blocker bits: 0x1=scope unavailable, 0x8=other owner priority, 0x10=trigger not held. No proposal does not establish a failed detection; selected is pre-mapping, not delivery/startup/hit confirmation.",
            label(&self.mode), label(&self.recipe), flag(self.configured), flag(self.held),
            flag(self.proposed), flag(self.selected), self.blockers.unwrap_or(0), self.target, flag(self.committed),
        )
    }
    pub fn sample(self, object_id: u32, kind: i32, feature: usize) -> Option<Sample> {
        if feature >= POLICY_FEATURE_COUNT {
            return None;
        }
        let mut sample = Sample {
            object_id,
            kind,
            group: FEATURE_GROUP_START + feature as u16,
            ..Sample::default()
        };
        sample.values[0] = self.configured.map(u64::from);
        sample.values[1] = self.held.map(u64::from);
        sample.values[2] = self.blockers;
        sample.values[3] = self.proposed.map(u64::from);
        sample.values[4] = self.selected.map(u64::from);
        sample.values[5] = self.target.map(u64::from);
        sample.values[6] = self.committed.map(u64::from);
        for (offset, bytes) in [(8, self.mode), (20, self.recipe)] {
            if bytes[0] == 0 {
                continue;
            }
            for (index, word) in bytes.chunks_exact(8).enumerate() {
                sample.values[offset + index] = Some(u64::from_le_bytes(word.try_into().unwrap()));
            }
        }
        Some(sample)
    }
}
#[derive(Default)]
pub struct FeatureLog {
    session: u64,
    previous: Option<(u32, i32, [FeatureDetail; POLICY_FEATURE_COUNT])>,
    at_ms: Option<u64>,
}
impl FeatureLog {
    pub const fn new() -> Self {
        Self {
            session: 0,
            previous: None,
            at_ms: None,
        }
    }

    pub fn due(&self, session: u64, ms: u64) -> bool {
        session != 0 && (session != self.session || self.at_ms.is_none_or(|at| ms < at || ms.saturating_sub(at) >= 250))
    }
    pub fn sample(&mut self, session: u64, ms: u64, object_id: u32, kind: i32, details: [FeatureDetail; POLICY_FEATURE_COUNT]) -> u32 {
        if !self.due(session, ms) { return 0; }
        if self.session != session || self.at_ms.is_some_and(|at| ms < at) {
            self.previous = None;
        }
        self.session = session;
        self.at_ms = Some(ms);
        let changed = details.iter().enumerate().fold(0, |mask, (i, detail)| {
            let same = self.previous.as_ref().is_some_and(|(id, fighter, previous)|
                *id == object_id && *fighter == kind && previous[i] == *detail);
            mask | if same { 0 } else { 1 << i }
        });
        self.previous = Some((object_id, kind, details));
        changed
    }
}

/// Decode only complete, valid UTF-8 copied labels; malformed/missing is unknown.
pub fn feature_label(sample: &Sample, recipe: bool) -> Option<String> {
    if !(FEATURE_GROUP_START..=FEATURE_GROUP_END).contains(&sample.group) {
        return None;
    }
    let offset = if recipe { 20 } else { 8 };
    let mut bytes = [0; LABEL_BYTES];
    for (i, word) in sample.values[offset..offset + LABEL_BYTES / 8]
        .iter()
        .enumerate()
    {
        bytes[i * 8..i * 8 + 8].copy_from_slice(&(*word)?.to_le_bytes());
    }
    let end = bytes.iter().position(|v| *v == 0).unwrap_or(LABEL_BYTES);
    if end == 0 {
        return None;
    }
    std::str::from_utf8(&bytes[..end]).ok().map(str::to_owned)
}
/// Maximum encoded length; sparse packets use 92 + 8 bytes per present field.
pub const PACKET_LEN: usize = 604;
const MAGIC: &[u8; 4] = b"KATM";
const VERSION: u16 = 1;
const LAN_VERSION: u16 = 2;
const TAG_LEN: usize = 32;
pub const SUBSCRIPTION: &[u8] = b"KATM SUBSCRIBE 1";
pub const TELEMETRY_PORT: u16 = 4243;
pub const SUBSCRIBER_LEASE: std::time::Duration = std::time::Duration::from_secs(3);

pub fn private_peer(peer: SocketAddrV4) -> bool {
    peer.port() != 0 && peer.ip().is_private() && !matches!(peer.ip().octets()[3], 0 | 255)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    pub session: u64,
    pub sequence: u64,
    pub sample_us: u64,
    pub object_id: u32,
    pub category: u32,
    pub kind: i32,
    pub group: u16,
    pub dropped: u64,
    pub values: [Option<u64>; FIELD_COUNT],
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            session: 0,
            sequence: 0,
            sample_us: 0,
            object_id: 0,
            category: 0,
            kind: 0,
            group: 0,
            dropped: 0,
            values: [None; FIELD_COUNT],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
    Float,
    Signed,
    Unsigned,
    Boolean,
    Hex,
}
#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub name: &'static str,
    pub kind: ValueKind,
    pub source: &'static str,
}
macro_rules! field {
    ($name:literal, $kind:ident) => {
        Field {
            name: $name,
            kind: ValueKind::$kind,
            source: "native read-only observation",
        }
    };
}
pub const FIELDS: [Field; FIELD_COUNT] = [
    field!("status", Signed),
    field!("previous_status", Signed),
    field!("situation", Signed),
    field!("motion", Hex),
    field!("motion_frame", Float),
    field!("motion_rate", Float),
    field!("motion_end_frame", Float),
    field!("position_x", Float),
    field!("position_y", Float),
    field!("position_z", Float),
    field!("facing", Float),
    field!("scale", Float),
    field!("velocity_x", Float),
    field!("velocity_y", Float),
    field!("team", Unsigned),
    field!("team_owner", Unsigned),
    field!("stopped", Boolean),
    field!("damage_stopped", Boolean),
    field!("hitstop_remaining", Unsigned),
    field!("damage_percent", Float),
    field!("hit_status", Unsigned),
    field!("cancel_enabled", Boolean),
    field!("cancel_frame", Float),
    field!("normal_hit_frame", Float),
    field!("passable_ground", Boolean),
    field!("capture_link", Boolean),
    field!("capture_stop_link", Boolean),
    field!("clatter_time", Float),
    field!("hit_infliction", Boolean),
    Field {
        name: "shield_infliction",
        kind: ValueKind::Boolean,
        source: "unavailable: native getter not verified",
    },
    field!("attack_active_mask", Hex),
    field!("air_accel_y", Float),
    field!("air_speed_y_stable", Float),
    field!("ground_brake", Float),
    field!("damage_launch_x", Float),
    field!("damage_launch_y", Float),
    RESERVED,
    field!("shield_stun_frames", Signed),
    field!("cliff_hit_normal_frame", Float),
    field!("reaction_frames", Float),
    field!("passive_disabled", Boolean),
    field!("can_passive", Boolean),
    field!("can_passive_fb", Boolean),
    field!("can_passive_wall", Boolean),
    Field {
        name: "can_passive_wall_jump",
        kind: ValueKind::Boolean,
        source: "unavailable: native getter not verified",
    },
    field!("can_passive_ceiling", Boolean),
    field!("can_catch", Boolean),
    field!("can_jump_squat", Boolean),
    field!("can_guard", Boolean),
    field!("can_escape_air", Boolean),
    field!("game_guard", Boolean),
    field!("game_guard_hold", Boolean),
    field!("damage_fly_top_gravity", Float),
    field!("damage_fly_top_terminal_speed", Float),
    field!("walk_stick_x", Float),
    field!("dash_stick_x", Float),
    field!("gamewatch_oil_gauge", Float),
    field!("last_attacker_entry", Signed),
    field!("capture_object", Hex),
    field!("can_jump_squat_native", Boolean),
    field!("can_attack", Boolean),
    field!("can_special_lw", Boolean),
    Field {
        name: "fighter_roster_capacity",
        kind: ValueKind::Unsigned,
        source: "telemetry coverage limit",
    },
    Field {
        name: "projectile_capacity",
        kind: ValueKind::Unsigned,
        source: "telemetry coverage limit",
    },
];
const RESERVED: Field = Field {
    name: "reserved",
    kind: ValueKind::Hex,
    source: "reserved",
};
pub const ATTACK_FIELDS: [Field; FIELD_COUNT] = {
    let mut f = [RESERVED; FIELD_COUNT];
    f[0] = field!("active", Boolean);
    f[1] = field!("node", Hex);
    f[2] = field!("local_x", Float);
    f[3] = field!("local_y", Float);
    f[4] = field!("local_z", Float);
    f[5] = field!("local_x2", Float);
    f[6] = field!("local_y2", Float);
    f[7] = field!("local_z2", Float);
    f[8] = field!("radius", Float);
    f[9] = field!("power", Float);
    f[10] = field!("angle", Signed);
    f[11] = field!("kbg", Signed);
    f[12] = field!("fkb", Signed);
    f[13] = field!("bkb", Signed);
    f[14] = field!("hitlag", Float);
    f[15] = field!("sdi", Float);
    f[17] = field!("slip", Float);
    f[23] = field!("check_type", Unsigned);
    f[24] = field!("situation_mask", Unsigned);
    f[25] = field!("world_start_x", Float);
    f[26] = field!("world_start_y", Float);
    f[27] = field!("world_start_z", Float);
    f[28] = field!("world_end_x", Float);
    f[29] = field!("world_end_y", Float);
    f[30] = field!("world_end_z", Float);
    f[31] = field!("world_radius", Float);
    f
};
pub const INPUT_FIELDS: [Field; FIELD_COUNT] = {
    let mut f = [RESERVED; FIELD_COUNT];
    f[0] = field!("physical_held", Hex);
    f[1] = field!("physical_previous", Hex);
    f[2] = field!("physical_pressed", Hex);
    f[3] = field!("physical_released", Hex);
    f[4] = field!("left_stick_x", Float);
    f[5] = field!("left_stick_y", Float);
    f[6] = field!("right_stick_x", Float);
    f[7] = field!("right_stick_y", Float);
    f[8] = field!("left_trigger", Float);
    f[9] = field!("right_trigger", Float);
    f[10] = field!("physical_autorepeat", Hex);
    f[11] = field!("mapped_buttons", Hex);
    f[12] = field!("mapped_left_x", Signed);
    f[13] = field!("mapped_left_y", Signed);
    f[14] = field!("mapped_right_x", Signed);
    f[15] = field!("mapped_right_y", Signed);
    f
};
/// Configured preferences and current arbitration evidence are separate observations.
/// Neither a proposal nor a selected owner proves the game accepted an action.
pub const POLICY_FIELDS: [Field; FIELD_COUNT] = {
    let mut f = [RESERVED; FIELD_COUNT];
    f[0] = Field {
        name: "observation_valid",
        kind: ValueKind::Boolean,
        source: "fresh mapper policy scope; not a delivery receipt",
    };
    f[1] = Field {
        name: "selected_owner",
        kind: ValueKind::Hex,
        source: "arbitration owner bit; zero means no selected owner",
    };
    f[2] = Field {
        name: "proposed_owners",
        kind: ValueKind::Hex,
        source: "arbitration proposal mask; not delivered input",
    };
    f[3] = Field {
        name: "committed",
        kind: ValueKind::Boolean,
        source: "selected policy owns a committed input sequence",
    };
    f[4] = Field {
        name: "requested_buttons",
        kind: ValueKind::Hex,
        source: "policy request before final mapper delivery",
    };
    f[5] = Field {
        name: "safety_proposals",
        kind: ValueKind::Hex,
        source: "tech, mash, SDI, DI proposals; not delivery receipts",
    };
    f[6] = Field {
        name: "can_act",
        kind: ValueKind::Boolean,
        source: "policy movement readiness; not every move is legal",
    };
    f[7] = Field {
        name: "hit_confirmed",
        kind: ValueKind::Boolean,
        source: "optional policy hit observation; absent means unknown",
    };
    f[8] = Field {
        name: "status",
        kind: ValueKind::Signed,
        source: "native status observed by mapper policy",
    };
    f[9] = Field {
        name: "motion",
        kind: ValueKind::Hex,
        source: "native motion observed by mapper policy",
    };
    f[10] = Field {
        name: "stopped",
        kind: ValueKind::Boolean,
        source: "native animation stop observed by mapper policy",
    };
    f[11] = Field {
        name: "native_frame",
        kind: ValueKind::Unsigned,
        source: "copied policy animation frame; not a simulation tick",
    };
    f[12] = Field {
        name: "proposed_stick_x",
        kind: ValueKind::Signed,
        source: "selected left-stick direction before mapping; absent means physical/unknown",
    };
    f[13] = Field {
        name: "proposed_stick_y",
        kind: ValueKind::Signed,
        source: "selected left-stick direction before mapping; absent means physical/unknown",
    };
    let names = [
        "auto_tech",
        "auto_mash",
        "auto_sdi",
        "auto_di",
        "dodge_follow_up",
        "ledge_trap",
        "roll_read",
        "trip_follow_up",
        "fair_follow_up",
        "ledge_trump",
        "defense",
        "turbo",
        "posture",
        "out_of_shield",
        "grab_dodge",
        "reflect",
        "counter",
        "spacing",
    ];
    let mut i = 0;
    while i < POLICY_FEATURE_COUNT {
        f[16 + i] = Field {
            name: names[i],
            kind: ValueKind::Boolean,
            source: "configured preference; not active or delivered; absent means unknown",
        };
        i += 1;
    }
    f
};

pub fn policy_sample(
    object_id: u32,
    kind: i32,
    snapshot: crate::diagnostics::modes::Snapshot,
    configured: [Option<bool>; POLICY_FEATURE_COUNT],
) -> Sample {
    let mut sample = Sample {
        object_id,
        kind,
        group: POLICY_GROUP,
        ..Sample::default()
    };
    let v = &mut sample.values;
    v[0] = Some(u64::from(snapshot.valid));
    // Invalid policy scope must not turn stale/absent context into confirmed facts.
    if snapshot.valid {
        v[1] = Some(
            snapshot
                .winner
                .map_or(0, |o| u64::from(crate::diagnostics::modes::bit(o))),
        );
        v[2] = Some(u64::from(snapshot.present));
        v[3] = Some(u64::from(snapshot.committed));
        v[4] = Some(u64::from(snapshot.requested));
        v[5] = Some(u64::from(snapshot.safety));
        v[6] = Some(u64::from(snapshot.can_act));
        v[7] = snapshot.hit.map(u64::from);
        v[8] = Some(snapshot.status as i64 as u64);
        v[9] = Some(snapshot.motion);
        v[10] = Some(u64::from(snapshot.stopped));
        v[11] = Some(u64::from(snapshot.native_frame));
        if let Some([x, y]) = snapshot.stick {
            v[12] = Some(x as i64 as u64);
            v[13] = Some(y as i64 as u64);
        }
    }
    for (i, configured) in configured.into_iter().enumerate() {
        v[16 + i] = configured.map(u64::from);
    }
    sample
}

pub const FEATURE_FIELDS: [Field; FIELD_COUNT] = {
    let mut f = [RESERVED; FIELD_COUNT];
    f[0] = Field {
        name: "configured",
        kind: ValueKind::Boolean,
        source: "effective preference; not active or delivered",
    };
    f[1] = Field {
        name: "hold_trigger",
        kind: ValueKind::Boolean,
        source: "observed hold trigger; absent if not applicable or unknown",
    };
    f[2] = Field {
        name: "observed_constraints",
        kind: ValueKind::Hex,
        source:
            "observed bits: 1=invalid scope, 8=another owner, 16=hold released; not exhaustive causes",
    };
    f[3] = Field {
        name: "proposed",
        kind: ValueKind::Boolean,
        source: "feature-specific proposal in valid policy scope; not delivered input",
    };
    f[4] = Field {
        name: "selected",
        kind: ValueKind::Boolean,
        source: "feature-specific proposal selected by arbitration; not a game receipt",
    };
    f[5] = Field {
        name: "target_object",
        kind: ValueKind::Hex,
        source: "existing feature target; absent means unknown or no retained target",
    };
    f[6] = Field {
        name: "committed",
        kind: ValueKind::Boolean,
        source: "existing feature commitment state; not native startup or hit confirmation",
    };
    let mut i = 8;
    while i < 32 {
        f[i] = Field {
            name: "label_utf8_word",
            kind: ValueKind::Hex,
            source: "bounded copied UTF-8 label; mode words8–19, recipe words20–31",
        };
        i += 1;
    }
    f
};

pub const EXTENDED_OBJECT_FIELDS: [Field; FIELD_COUNT] = {
    let mut f = [RESERVED; FIELD_COUNT];
    f[0] = field!("previous_motion_frame", Float);
    f[1] = field!("motion_ended", Boolean);
    f[2] = field!("motion_looped", Boolean);
    f[3] = field!("next_status", Signed);
    f[4] = field!("status_changing", Boolean);
    f[5] = field!("previous_situation", Signed);
    f[6] = field!("kinetic_type", Signed);
    f
};

pub fn fields(group: u16) -> &'static [Field; FIELD_COUNT] {
    match group {
        0 => &FIELDS,
        1..=8 => &ATTACK_FIELDS,
        9 => &INPUT_FIELDS,
        POLICY_GROUP => &POLICY_FIELDS,
        FEATURE_GROUP_START..=FEATURE_GROUP_END => &FEATURE_FIELDS,
        EXTENDED_OBJECT_GROUP => &EXTENDED_OBJECT_FIELDS,
        _ => &[RESERVED; FIELD_COUNT],
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub switch: SocketAddrV4,
    pub computer: SocketAddrV4,
    pub token: String,
}
fn valid_token(key: &[u8]) -> bool {
    (32..=128).contains(&key.len())
        && key
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-')
}
fn private_ip(value: &str) -> Result<Ipv4Addr, &'static str> {
    let ip: Ipv4Addr = value.parse().map_err(|_| "invalid numeric IPv4 address")?;
    // Conservatively exclude subnet boundary addresses as well as non-private ranges.
    if !ip.is_private() || matches!(ip.octets()[3], 0 | 255) {
        return Err("expected private unicast IPv4 address");
    }
    Ok(ip)
}
impl Config {
    pub fn parse(source: &str) -> Result<Self, &'static str> {
        if source.len() > 2048 {
            return Err("Telemetry setup exceeds 2048 bytes");
        }
        let mut values: [Option<&str>; 4] = [None; 4];
        for line in source.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, value) = line.split_once('=').ok_or("expected key=value")?;
            let index = match name.trim() {
                "switch_ip" => 0,
                "computer_ip" => 1,
                "port" => 2,
                "token" => 3,
                _ => return Err("unknown config field"),
            };
            if values[index].replace(value.trim()).is_some() {
                return Err("duplicate config field");
            }
        }
        let [switch, computer, port, token] = values;
        let switch = private_ip(switch.ok_or("missing switch_ip")?)?;
        let computer = private_ip(computer.ok_or("missing computer_ip")?)?;
        if switch == computer {
            return Err("switch and computer must differ");
        }
        let port = port.ok_or("missing port")?;
        if !port.bytes().all(|b| b.is_ascii_digit()) {
            return Err("invalid port");
        }
        let port: u16 = port.parse().map_err(|_| "invalid port")?;
        if port == 0 {
            return Err("invalid port");
        }
        let token = token.ok_or("missing token")?;
        if !valid_token(token.as_bytes()) {
            return Err("invalid token");
        }
        Ok(Self {
            switch: SocketAddrV4::new(switch, port),
            computer: SocketAddrV4::new(computer, port),
            token: token.into(),
        })
    }
}

pub fn encode(sample: &Sample, key: &[u8], out: &mut [u8; 1200]) -> Result<usize, &'static str> {
    if !key.is_empty() && !valid_token(key) {
        return Err("invalid token");
    }
    if sample.group > MAX_GROUP {
        return Err("invalid group");
    }
    let mut pos = 0;
    macro_rules! put {
        ($bytes:expr) => {{
            let bytes = $bytes;
            out[pos..pos + bytes.len()].copy_from_slice(&bytes);
            pos += bytes.len();
        }};
    }
    put!(*MAGIC);
    put!((if key.is_empty() { LAN_VERSION } else { VERSION }).to_le_bytes());
    put!(sample.group.to_le_bytes());
    put!(sample.session.to_le_bytes());
    put!(sample.sequence.to_le_bytes());
    put!(sample.sample_us.to_le_bytes());
    put!(sample.object_id.to_le_bytes());
    put!(sample.category.to_le_bytes());
    put!(sample.kind.to_le_bytes());
    put!(sample.dropped.to_le_bytes());
    let valid = sample
        .values
        .iter()
        .enumerate()
        .fold(0u64, |bits, (i, value)| {
            bits | (u64::from(value.is_some()) << i)
        });
    put!(valid.to_le_bytes());
    for value in sample.values.into_iter().flatten() {
        put!(value.to_le_bytes());
    }
    if key.is_empty() {
        put!([0u8; TAG_LEN]);
    } else {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|_| "invalid key")?;
        mac.update(&out[..pos]);
        put!(mac.finalize().into_bytes());
    }
    debug_assert_eq!(pos, 60 + valid.count_ones() as usize * 8 + TAG_LEN);
    Ok(pos)
}

pub fn decode(bytes: &[u8], key: &[u8]) -> Result<Sample, &'static str> {
    if !(92..=PACKET_LEN).contains(&bytes.len()) {
        return Err("invalid packet length");
    }
    let valid = u64::from_le_bytes(bytes[52..60].try_into().map_err(|_| "invalid validity")?);
    if bytes.len() != 60 + valid.count_ones() as usize * 8 + TAG_LEN {
        return Err("invalid packet length");
    }
    if !key.is_empty() && !valid_token(key) {
        return Err("invalid token");
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    let expected_version = if key.is_empty() { LAN_VERSION } else { VERSION };
    if version != expected_version {
        return Err("unsupported version");
    }
    let body = bytes.len() - TAG_LEN;
    if key.is_empty() {
        if bytes[body..].iter().any(|b| *b != 0) {
            return Err("invalid unauthenticated tag");
        }
    } else {
        let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|_| "invalid key")?;
        mac.update(&bytes[..body]);
        mac.verify_slice(&bytes[body..])
            .map_err(|_| "authentication failed")?;
    }
    if &bytes[..4] != MAGIC {
        return Err("invalid magic");
    }
    let mut pos = 4;
    macro_rules! read {
        ($ty:ty, $n:expr) => {{
            let mut raw = [0u8; $n];
            raw.copy_from_slice(&bytes[pos..pos + $n]);
            pos += $n;
            <$ty>::from_le_bytes(raw)
        }};
    }
    if read!(u16, 2) != expected_version {
        return Err("unsupported version");
    }
    let group = read!(u16, 2);
    if group > MAX_GROUP {
        return Err("invalid group");
    }
    let session = read!(u64, 8);
    let sequence = read!(u64, 8);
    let sample_us = read!(u64, 8);
    let object_id = read!(u32, 4);
    let category = read!(u32, 4);
    let kind = read!(i32, 4);
    let dropped = read!(u64, 8);
    let valid = read!(u64, 8);
    let mut values = [None; FIELD_COUNT];
    for (i, value) in values.iter_mut().enumerate() {
        if valid & (1 << i) != 0 {
            *value = Some(read!(u64, 8));
        }
    }
    debug_assert_eq!(pos, body);
    Ok(Sample {
        session,
        sequence,
        sample_us,
        object_id,
        category,
        kind,
        group,
        dropped,
        values,
    })
}

/// Unauthenticated diagnostic log framing, distinct from KATM observations.
/// Logs contain only copied, already-produced UTF-8 text, never native pointers.
pub const LOG_MAGIC: &[u8; 4] = b"KALG";
pub const LOG_PACKET_LEN: usize = 1200;
pub const LOG_HEADER_LEN: usize = 36;
pub const LOG_TEXT_LEN: usize = LOG_PACKET_LEN - LOG_HEADER_LEN;

#[derive(Clone, Copy)]
pub struct LogMessage {
    bytes: [u8; LOG_TEXT_LEN],
    length: u16,
    pub truncated: bool,
}
impl LogMessage {
    pub fn new(text: &str) -> Self {
        let mut end = text.len().min(LOG_TEXT_LEN);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let mut bytes = [0; LOG_TEXT_LEN];
        bytes[..end].copy_from_slice(&text.as_bytes()[..end]);
        Self { bytes, length: end as u16, truncated: end < text.len() }
    }
}

#[derive(Debug, PartialEq)]
pub struct LogRecord<'a> {
    pub session: u64,
    pub sequence: u64,
    pub dropped: u64,
    pub truncated: bool,
    pub text: &'a str,
}

pub fn encode_log(message: &LogMessage, session: u64, sequence: u64, dropped: u64,
    out: &mut [u8]) -> Result<usize, &'static str> {
    let length = LOG_HEADER_LEN + usize::from(message.length);
    if out.len() < length { return Err("short log buffer"); }
    out[..4].copy_from_slice(LOG_MAGIC);
    out[4..6].copy_from_slice(&1u16.to_le_bytes());
    out[6..8].copy_from_slice(&u16::from(message.truncated).to_le_bytes());
    out[8..10].copy_from_slice(&(length as u16).to_le_bytes());
    out[10..12].copy_from_slice(&message.length.to_le_bytes());
    out[12..20].copy_from_slice(&session.to_le_bytes());
    out[20..28].copy_from_slice(&sequence.to_le_bytes());
    out[28..36].copy_from_slice(&dropped.to_le_bytes());
    out[LOG_HEADER_LEN..length].copy_from_slice(&message.bytes[..usize::from(message.length)]);
    Ok(length)
}

pub fn decode_log(bytes: &[u8]) -> Result<LogRecord<'_>, &'static str> {
    if !(LOG_HEADER_LEN..=LOG_PACKET_LEN).contains(&bytes.len()) {
        return Err("invalid log length");
    }
    if &bytes[..4] != LOG_MAGIC { return Err("invalid log magic"); }
    if bytes[4..6] != 1u16.to_le_bytes() { return Err("unsupported log version"); }
    let flags = u16::from_le_bytes([bytes[6], bytes[7]]);
    if flags & !1 != 0 { return Err("invalid log flags"); }
    let length = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
    let text_length = u16::from_le_bytes([bytes[10], bytes[11]]) as usize;
    if length != bytes.len() || LOG_HEADER_LEN + text_length != length {
        return Err("invalid log framing");
    }
    let text = std::str::from_utf8(&bytes[LOG_HEADER_LEN..]).map_err(|_| "invalid log UTF-8")?;
    Ok(LogRecord {
        session: u64::from_le_bytes(bytes[12..20].try_into().unwrap()),
        sequence: u64::from_le_bytes(bytes[20..28].try_into().unwrap()),
        dropped: u64::from_le_bytes(bytes[28..36].try_into().unwrap()),
        truncated: flags == 1,
        text,
    })
}

#[cfg(test)]
mod log_wire_tests {
    use super::*;
    #[test]
    fn log_roundtrip_truncates_on_utf8_boundary_and_bounds_output() {
        let mut wire = [0; LOG_PACKET_LEN];
        let text = format!("{}🦀suffix", "x".repeat(LOG_TEXT_LEN - 2));
        let message = LogMessage::new(&text);
        let n = encode_log(&message, 7, 9, 11, &mut wire).unwrap();
        let record = decode_log(&wire[..n]).unwrap();
        assert_eq!((record.session, record.sequence, record.dropped), (7, 9, 11));
        assert!(record.truncated);
        assert_eq!(record.text.len(), LOG_TEXT_LEN - 2);
        assert!(encode_log(&message, 7, 9, 11, &mut wire[..n - 1]).is_err());
        let n = encode_log(&LogMessage::new("<script>🦀</script>\n"), 7, 10, 0, &mut wire).unwrap();
        assert_eq!(decode_log(&wire[..n]).unwrap().text, "<script>🦀</script>\n");
        assert!(!decode_log(&wire[..n]).unwrap().truncated);
        assert!(decode(&wire[..n], b"").is_err());
        assert_eq!(encode_log(&LogMessage::new(&"x".repeat(2000)), 1, 1, 0, &mut wire).unwrap(), LOG_PACKET_LEN);
    }
    #[test]
    fn log_rejects_short_oversized_malformed_and_invalid_utf8_frames() {
        let mut wire = [0; LOG_PACKET_LEN];
        let n = encode_log(&LogMessage::new("abc"), 1, 2, 0, &mut wire).unwrap();
        for length in 0..n { assert!(decode_log(&wire[..length]).is_err()); }
        assert!(decode_log(&[0; LOG_PACKET_LEN + 1]).is_err());
        for offset in [0, 4, 6, 8, 10, LOG_HEADER_LEN] {
            let mut malformed = wire;
            malformed[offset] = 255;
            assert!(decode_log(&malformed[..n]).is_err(), "offset {offset}");
        }
        assert!(decode_log(&wire[..n + 1]).is_err());
        let n = encode_log(&LogMessage::new(""), 1, 2, 0, &mut wire).unwrap();
        assert_eq!(decode_log(&wire[..n]).unwrap().text, "");
    }
}
