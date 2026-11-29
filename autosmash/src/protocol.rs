//! Fixed-size, versioned transport data; no native Switch or fighter-memory dependencies.
use crate::observation::FighterObservation;

/// Separate packet marker preserves the existing 64-byte diagnostic format unchanged.
/// Layout: ASOB/version/role/reserved, session, sample sequence, sample age (microseconds),
/// five 32-bit identity/status fields, five IEEE-754 floats, motion u64, stocks u32,
/// velocity X/Y floats, then twelve reserved bytes. Observation version 2 is 104 bytes.
pub const OBSERVATION_DATAGRAM_LENGTH_BYTES: usize = 104;

/// Context heartbeat, emitted even without a recent native callback (availability flag zero).
pub fn encode_game_context(
    session: u64,
    sequence: u64,
    context: Option<crate::observation::GameContextObservation>,
) -> [u8; 64] {
    let mut bytes = [0; 64];
    bytes[..4].copy_from_slice(b"ASCT");
    bytes[4] = 1;
    bytes[5] = SWITCH_SENDER_ROLE;
    bytes[8..16].copy_from_slice(&session.to_be_bytes());
    bytes[16..24].copy_from_slice(&sequence.to_be_bytes());
    if let Some(context) = context {
        bytes[24..32]
            .copy_from_slice(&(context.sampled_instant.elapsed().as_micros() as u64).to_be_bytes());
        bytes[32..36].copy_from_slice(&1u32.to_be_bytes());
        bytes[36..40].copy_from_slice(&u32::from(context.ready_go).to_be_bytes());
        bytes[40..44].copy_from_slice(&u32::from(context.result_mode).to_be_bytes());
        bytes[44..48].copy_from_slice(&context.fighter_entry_count.to_be_bytes());
        bytes[48..52].copy_from_slice(&context.stage_identifier.to_be_bytes());
    }
    bytes
}

/// Encodes copied fighter facts only; age is measured on the Switch, not across unsynchronized clocks.
pub fn encode_fighter_observation(
    observation: FighterObservation,
    session: u64,
    sample_sequence: u64,
    sample_age_microseconds: u64,
) -> [u8; OBSERVATION_DATAGRAM_LENGTH_BYTES] {
    let mut bytes = [0; OBSERVATION_DATAGRAM_LENGTH_BYTES];
    bytes[..4].copy_from_slice(b"ASOB");
    bytes[4] = 2;
    bytes[5] = SWITCH_SENDER_ROLE;
    for (index, value) in [session, sample_sequence, sample_age_microseconds]
        .into_iter()
        .enumerate()
    {
        bytes[8 + index * 8..16 + index * 8].copy_from_slice(&value.to_be_bytes());
    }
    let values = [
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
    ];
    for (index, value) in values.into_iter().enumerate() {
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

/// Exact datagram size, below typical network MTUs so IP fragmentation is unnecessary.
/// Beginner explanation: each message is a small 64-byte envelope, not a file transfer.
pub const DATAGRAM_LENGTH_BYTES: usize = 64;
/// Identifies requests originating on the computer; replies cannot trigger echo loops.
/// Beginner explanation: this label tells the Switch which messages to accept.
pub const COMPUTER_SENDER_ROLE: u8 = 1;
/// Identifies continuous Switch snapshots destined for the dashboard.
/// Beginner explanation: this label tells the computer which messages to accept.
pub const SWITCH_SENDER_ROLE: u8 = 2;

/// One diagnostic snapshot, encoded as big-endian integers on both machines.
/// Beginner explanation: these numbers measure the connection; none controls a fighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiagnosticDatagram {
    /// Sender identity that changes on restart; separates old and new streams.
    pub sender_session_identifier: u64,
    /// Increasing message number; gaps indicate skipped or reordered arrivals.
    pub sender_packet_sequence_number: u64,
    /// Microseconds on the sender's own monotonic clock, not wall-clock time.
    pub sender_monotonic_timestamp_microseconds: u64,
    /// Latest peer sequence received; acknowledges without retransmitting old data.
    pub acknowledged_peer_packet_sequence_number: u64,
    /// Unmodified peer timestamp; lets that peer measure its own round-trip delay.
    pub echoed_peer_monotonic_timestamp_microseconds: u64,
    /// Count of accepted peer datagrams in this sender's current process.
    pub sender_received_packet_count: u64,
    /// Harmless example integer for applications to replace with their own data.
    pub example_application_value: u64,
}

impl DiagnosticDatagram {
    /// Packs one snapshot without allocations or platform-dependent Rust layouts.
    /// Beginner explanation: both programs write numbers into the same envelope slots.
    pub fn encode(self, sender_role: u8) -> [u8; DATAGRAM_LENGTH_BYTES] {
        let mut encoded_datagram = [0; DATAGRAM_LENGTH_BYTES];
        encoded_datagram[..4].copy_from_slice(b"ASMS");
        encoded_datagram[4] = 1;
        encoded_datagram[5] = sender_role;
        let diagnostic_values = [
            self.sender_session_identifier,
            self.sender_packet_sequence_number,
            self.sender_monotonic_timestamp_microseconds,
            self.acknowledged_peer_packet_sequence_number,
            self.echoed_peer_monotonic_timestamp_microseconds,
            self.sender_received_packet_count,
            self.example_application_value,
        ];
        for (field_index, diagnostic_value) in diagnostic_values.into_iter().enumerate() {
            let field_start = 8 + field_index * 8;
            encoded_datagram[field_start..field_start + 8]
                .copy_from_slice(&diagnostic_value.to_be_bytes());
        }
        encoded_datagram
    }

    /// Rejects malformed, foreign-version, wrong-direction, and zero-session messages.
    /// Beginner explanation: random network traffic is not allowed into our measurements.
    pub fn decode(encoded_datagram: &[u8], expected_sender_role: u8) -> Option<Self> {
        if encoded_datagram.len() != DATAGRAM_LENGTH_BYTES
            || &encoded_datagram[..4] != b"ASMS"
            || encoded_datagram[4] != 1
            || encoded_datagram[5] != expected_sender_role
            || encoded_datagram[6..8] != [0, 0]
        {
            return None;
        }
        let mut diagnostic_values = [0u64; 7];
        for (field_index, diagnostic_value) in diagnostic_values.iter_mut().enumerate() {
            let field_start = 8 + field_index * 8;
            *diagnostic_value = u64::from_be_bytes(
                encoded_datagram[field_start..field_start + 8]
                    .try_into()
                    .ok()?,
            );
        }
        (diagnostic_values[0] != 0 && diagnostic_values[1] != 0).then_some(Self {
            sender_session_identifier: diagnostic_values[0],
            sender_packet_sequence_number: diagnostic_values[1],
            sender_monotonic_timestamp_microseconds: diagnostic_values[2],
            acknowledged_peer_packet_sequence_number: diagnostic_values[3],
            echoed_peer_monotonic_timestamp_microseconds: diagnostic_values[4],
            sender_received_packet_count: diagnostic_values[5],
            example_application_value: diagnostic_values[6],
        })
    }
}
