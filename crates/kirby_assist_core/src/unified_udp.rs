//! AutoSmash-compatible copied scalar packets; no native pointers or sockets.
use std::time::Instant;

/// The only Switch mailbox; the desktop always uses the other port.
pub const SWITCH_PORT: u16 = 4244;
/// Desktop receive and send mailbox for every packet family.
pub const DESKTOP_PORT: u16 = 4245;
/// Fresh callback samples expire rather than pretending an old fighter still exists.
pub const MAX_SAMPLE_AGE: std::time::Duration = std::time::Duration::from_millis(250);

/// Scalars copied by the existing native callback, never read by networking.
#[derive(Clone, Copy, Debug)]
pub struct FighterObservation {
    pub player_entry_identifier: u32,
    pub fighter_object_identifier: u32,
    pub fighter_kind: i32,
    pub status_kind: i32,
    pub situation_kind: i32,
    pub position_x: f32,
    pub position_y: f32,
    pub facing_direction: f32,
    pub damage_percent: f32,
    pub animation_frame: f32,
    pub motion_identifier: u64,
    pub remaining_stocks: Option<u32>,
    pub velocity_x: f32,
    pub velocity_y: f32,
}
impl FighterObservation {
    /// Prevents invalid native values from reaching a desktop decoder.
    pub fn is_valid(self) -> bool {
        self.player_entry_identifier < 8
            && [
                self.position_x,
                self.position_y,
                self.facing_direction,
                self.damage_percent,
                self.animation_frame,
                self.velocity_x,
                self.velocity_y,
            ]
            .into_iter()
            .all(f32::is_finite)
            && self.damage_percent >= 0.0
            && self.animation_frame >= 0.0
    }
}
/// Callback-local time permits expiry without comparing clocks across machines.
#[derive(Clone, Copy)]
pub struct TimedFighterObservation {
    pub observation: FighterObservation,
    pub sampled_instant: Instant,
}
/// Native battle context copied without inventing scene or menu identities.
#[derive(Clone, Copy)]
pub struct GameContextObservation {
    pub ready_go: bool,
    pub result_mode: bool,
    pub fighter_entry_count: u32,
    pub stage_identifier: i32,
    pub sampled_instant: Instant,
}
/// Exact AutoSmash ASMS heartbeat fields, all big endian.
#[derive(Clone, Copy, Debug)]
pub struct DiagnosticDatagram {
    pub sender_session_identifier: u64,
    pub sender_packet_sequence_number: u64,
    pub sender_monotonic_timestamp_microseconds: u64,
    pub acknowledged_peer_packet_sequence_number: u64,
    pub echoed_peer_monotonic_timestamp_microseconds: u64,
    pub sender_received_packet_count: u64,
    pub example_application_value: u64,
}
impl DiagnosticDatagram {
    /// Writes the exact 64-byte role-labelled AutoSmash heartbeat.
    pub fn encode(self, role: u8) -> [u8; 64] {
        let mut bytes = [0; 64];
        bytes[..4].copy_from_slice(b"ASMS");
        bytes[4] = 1;
        bytes[5] = role;
        for (index, value) in [
            self.sender_session_identifier,
            self.sender_packet_sequence_number,
            self.sender_monotonic_timestamp_microseconds,
            self.acknowledged_peer_packet_sequence_number,
            self.echoed_peer_monotonic_timestamp_microseconds,
            self.sender_received_packet_count,
            self.example_application_value,
        ]
        .into_iter()
        .enumerate()
        {
            bytes[8 + index * 8..16 + index * 8].copy_from_slice(&value.to_be_bytes());
        }
        bytes
    }
    /// Accepts only exact versioned directional packets with nonzero session and sequence.
    pub fn decode(bytes: &[u8], role: u8) -> Option<Self> {
        if bytes.len() != 64 || &bytes[..4] != b"ASMS" || bytes[4..8] != [1, role, 0, 0] {
            return None;
        }
        let mut values = [0; 7];
        for (index, value) in values.iter_mut().enumerate() {
            *value = u64::from_be_bytes(bytes[8 + index * 8..16 + index * 8].try_into().ok()?);
        }
        (values[0] != 0 && values[1] != 0).then_some(Self {
            sender_session_identifier: values[0],
            sender_packet_sequence_number: values[1],
            sender_monotonic_timestamp_microseconds: values[2],
            acknowledged_peer_packet_sequence_number: values[3],
            echoed_peer_monotonic_timestamp_microseconds: values[4],
            sender_received_packet_count: values[5],
            example_application_value: values[6],
        })
    }
}
/// Writes ASCT64, including explicit unavailable context when callbacks stop.
pub fn encode_game_context(
    session: u64,
    sequence: u64,
    context: Option<GameContextObservation>,
) -> [u8; 64] {
    let mut bytes = [0; 64];
    bytes[..4].copy_from_slice(b"ASCT");
    bytes[4] = 1;
    bytes[5] = 2;
    bytes[8..16].copy_from_slice(&session.to_be_bytes());
    bytes[16..24].copy_from_slice(&sequence.to_be_bytes());
    if let Some(context) = context {
        bytes[24..32]
            .copy_from_slice(&(context.sampled_instant.elapsed().as_micros() as u64).to_be_bytes());
        for (index, value) in [
            1,
            u32::from(context.ready_go),
            u32::from(context.result_mode),
            context.fighter_entry_count,
            context.stage_identifier as u32,
        ]
        .into_iter()
        .enumerate()
        {
            bytes[32 + index * 4..36 + index * 4].copy_from_slice(&value.to_be_bytes());
        }
    }
    bytes
}
/// Writes ASOB104 version 2, preserving motion, optional stocks, and kinetic velocity.
pub fn encode_fighter_observation(
    observation: FighterObservation,
    session: u64,
    sequence: u64,
    age: u64,
) -> [u8; 104] {
    let mut bytes = [0; 104];
    bytes[..4].copy_from_slice(b"ASOB");
    bytes[4] = 2;
    bytes[5] = 2;
    for (index, value) in [session, sequence, age].into_iter().enumerate() {
        bytes[8 + index * 8..16 + index * 8].copy_from_slice(&value.to_be_bytes());
    }
    for (index, value) in [
        observation.player_entry_identifier,
        observation.fighter_object_identifier,
        observation.fighter_kind as u32,
        observation.status_kind as u32,
        observation.situation_kind as u32,
        observation.position_x.to_bits(),
        observation.position_y.to_bits(),
        observation.facing_direction.to_bits(),
        observation.damage_percent.to_bits(),
        observation.animation_frame.to_bits(),
    ]
    .into_iter()
    .enumerate()
    {
        bytes[32 + index * 4..36 + index * 4].copy_from_slice(&value.to_be_bytes());
    }
    bytes[72..80].copy_from_slice(&observation.motion_identifier.to_be_bytes());
    bytes[80..84].copy_from_slice(
        &observation
            .remaining_stocks
            .unwrap_or(u32::MAX)
            .to_be_bytes(),
    );
    bytes[84..88].copy_from_slice(&observation.velocity_x.to_be_bytes());
    bytes[88..92].copy_from_slice(&observation.velocity_y.to_be_bytes());
    bytes
}
/// ASDT keeps the established sparse field representation, without emitting legacy KATM packets.
pub fn encode_detail(
    sample: &crate::telemetry::Sample,
    out: &mut [u8; 1200],
) -> Result<usize, &'static str> {
    let mut payload = [0; 1200];
    let length = crate::telemetry::encode(sample, &[], &mut payload)?;
    out[..4].copy_from_slice(b"ASDT");
    out[4] = 1;
    out[5] = 0;
    out[6..8].copy_from_slice(&((length - 4) as u16).to_be_bytes());
    out[8..16].copy_from_slice(&sample.session.to_be_bytes());
    out[16..24].copy_from_slice(&sample.sequence.to_be_bytes());
    out[24..20 + length].copy_from_slice(&payload[4..length]);
    Ok(20 + length)
}
/// Copies at most 1024 UTF-8 bytes; truncation never splits a character.
pub fn bounded_log(text: &str) -> crate::telemetry::LogMessage {
    let mut end = text.len().min(1024);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut message = crate::telemetry::LogMessage::new(&text[..end]);
    message.truncated |= end < text.len();
    message
}
/// ASLG reuses the documented 36-byte log header with a new transport magic.
pub fn encode_log(
    message: &crate::telemetry::LogMessage,
    session: u64,
    sequence: u64,
    dropped: u64,
    out: &mut [u8; 1200],
) -> Result<usize, &'static str> {
    let length = crate::telemetry::encode_log(message, session, sequence, dropped, out)?;
    if length > 1060 {
        return Err("log payload exceeds 1024 bytes");
    }
    out[..4].copy_from_slice(b"ASLG");
    Ok(length)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heartbeat_direction_length_and_nonzero_identity_are_enforced() {
        let packet = DiagnosticDatagram {
            sender_session_identifier: 9,
            sender_packet_sequence_number: 2,
            sender_monotonic_timestamp_microseconds: 3,
            acknowledged_peer_packet_sequence_number: 4,
            echoed_peer_monotonic_timestamp_microseconds: 5,
            sender_received_packet_count: 6,
            example_application_value: 7,
        }
        .encode(1);
        assert_eq!(&packet[..8], b"ASMS\x01\x01\0\0");
        assert_eq!(
            DiagnosticDatagram::decode(&packet, 1)
                .unwrap()
                .example_application_value,
            7
        );
        assert!(DiagnosticDatagram::decode(&packet, 2).is_none());
        assert!(DiagnosticDatagram::decode(&packet[..63], 1).is_none());
        let mut invalid = packet;
        invalid[8..16].fill(0);
        assert!(DiagnosticDatagram::decode(&invalid, 1).is_none());
    }
    #[test]
    fn fighter_v2_preserves_motion_stocks_velocity_and_context_unavailability() {
        let observation = FighterObservation {
            player_entry_identifier: 2,
            fighter_object_identifier: 7,
            fighter_kind: 6,
            status_kind: -1,
            situation_kind: 2,
            position_x: -4.5,
            position_y: 9.0,
            facing_direction: -1.0,
            damage_percent: 31.5,
            animation_frame: 2.0,
            motion_identifier: 0x123456789abcdef,
            remaining_stocks: None,
            velocity_x: -1.25,
            velocity_y: 0.5,
        };
        assert!(observation.is_valid());
        let bytes = encode_fighter_observation(observation, 9, 12, 50);
        assert_eq!(&bytes[..8], b"ASOB\x02\x02\0\0");
        assert_eq!(
            u64::from_be_bytes(bytes[72..80].try_into().unwrap()),
            observation.motion_identifier
        );
        assert_eq!(
            u32::from_be_bytes(bytes[80..84].try_into().unwrap()),
            u32::MAX
        );
        assert_eq!(f32::from_be_bytes(bytes[84..88].try_into().unwrap()), -1.25);
        assert_eq!(f32::from_be_bytes(bytes[88..92].try_into().unwrap()), 0.5);
        assert_eq!(&bytes[92..104], &[0; 12]);
        let unavailable = encode_game_context(9, 13, None);
        assert_eq!(&unavailable[..8], b"ASCT\x01\x02\0\0");
        assert_eq!(&unavailable[32..64], &[0; 32]);
        assert!(!FighterObservation {
            velocity_x: f32::NAN,
            ..observation
        }
        .is_valid());
    }
    #[test]
    fn detail_preserves_sparse_values_and_log_truncation_preserves_utf8() {
        let mut sample = crate::telemetry::Sample {
            session: 9,
            sequence: 2,
            ..Default::default()
        };
        sample.values[63] = Some((-1.25f64).to_bits());
        let mut bytes = [0; 1200];
        let length = encode_detail(&sample, &mut bytes).unwrap();
        assert_eq!(
            usize::from(u16::from_be_bytes(bytes[6..8].try_into().unwrap())),
            length - 24
        );
        let mut legacy = b"KATM".to_vec();
        legacy.extend_from_slice(&bytes[24..length]);
        assert_eq!(
            crate::telemetry::decode(&legacy, &[]).unwrap().values[63],
            Some((-1.25f64).to_bits())
        );
        let message = bounded_log(&format!("{}🦀", "x".repeat(1023)));
        let length = encode_log(&message, 9, 2, 4, &mut bytes).unwrap();
        assert_eq!(length, 1059);
        assert_eq!(&bytes[..4], b"ASLG");
        bytes[..4].copy_from_slice(b"KALG");
        let record = crate::telemetry::decode_log(&bytes[..length]).unwrap();
        assert!(record.truncated);
        assert_eq!(record.dropped, 4);
    }
}
