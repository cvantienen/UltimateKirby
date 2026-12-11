//! Startup-only recognition of the FIM mapper, including Skyline entry patches.
//! No fixed game address, pointer dereference, or instruction modification here.

/// `MAPPING_NEEDLE` is a configuration value used by the Smash runtime.
pub const MAPPING_NEEDLE: &[u8] = &[
    0xff, 0x03, 0x02, 0xd1, 0xf7, 0x23, 0x00, 0xf9, 0xf6, 0x57, 0x05, 0xa9, 0xf4, 0x4f, 0x06, 0xa9,
    0xfd, 0x7b, 0x07, 0xa9, 0xfd, 0xc3, 0x01, 0x91, 0x3f, 0x04, 0x00, 0x31, 0xe0, 0x77, 0x00, 0x54,
];

/// `AARCH64_INSTRUCTION_BYTES` is a configuration value used by the Smash runtime.
const AARCH64_INSTRUCTION_BYTES: usize = 4;
/// `AARCH64_INSTRUCTION_WORD_BITS` is a configuration value used by the Smash runtime.
const AARCH64_INSTRUCTION_WORD_BITS: u32 = 32;
/// `PATCHED_ENTRY_PREFIX_BYTES` is a configuration value used by the Smash runtime.
const PATCHED_ENTRY_PREFIX_BYTES: usize = 5 * AARCH64_INSTRUCTION_BYTES;
/// `ENTRY_INSTRUCTION_0_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const ENTRY_INSTRUCTION_0_OFFSET_BYTES: usize = 0;
/// `ENTRY_INSTRUCTION_1_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const ENTRY_INSTRUCTION_1_OFFSET_BYTES: usize = AARCH64_INSTRUCTION_BYTES;
/// `ENTRY_INSTRUCTION_2_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const ENTRY_INSTRUCTION_2_OFFSET_BYTES: usize = 2 * AARCH64_INSTRUCTION_BYTES;
/// `ENTRY_INSTRUCTION_3_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const ENTRY_INSTRUCTION_3_OFFSET_BYTES: usize = 3 * AARCH64_INSTRUCTION_BYTES;
/// `ENTRY_INSTRUCTION_4_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const ENTRY_INSTRUCTION_4_OFFSET_BYTES: usize = 4 * AARCH64_INSTRUCTION_BYTES;
/// `BRANCH_OPCODE_MASK` is a configuration value used by the Smash runtime.
const BRANCH_OPCODE_MASK: u32 = 0xfc00_0000;
/// `BRANCH_OPCODE` is a configuration value used by the Smash runtime.
const BRANCH_OPCODE: u32 = 0x1400_0000;
/// `LOAD_X17_LITERAL_OPCODE` is a configuration value used by the Smash runtime.
const LOAD_X17_LITERAL_OPCODE: u32 = 0x5800_0051;
/// `BRANCH_X17_OPCODE` is a configuration value used by the Smash runtime.
const BRANCH_X17_OPCODE: u32 = 0xd61f_0220;
/// `NO_OPERATION_OPCODE` is a configuration value used by the Smash runtime.
const NO_OPERATION_OPCODE: u32 = 0xd503_201f;
/// Reads one little-endian AArch64 instruction at the supplied byte offset.
fn instruction(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + AARCH64_INSTRUCTION_BYTES]
            .try_into()
            .unwrap(),
    )
}

/// Accept only the original entry or Skyline's B / LDR+BR entry replacements.
/// The original bytes after the replaced region must still match. Reject two
/// candidates even if one is unpatched: silently choosing one is unsafe.
pub fn mapper_offset(text: &[u8]) -> Option<usize> {
    if text.len() < MAPPING_NEEDLE.len() {
        return None;
    }
    let mut found = None;
    for offset in (0..=text.len() - MAPPING_NEEDLE.len()).step_by(AARCH64_INSTRUCTION_BYTES) {
        let entry = &text[offset..offset + MAPPING_NEEDLE.len()];
        // Skyline overwrites at most five instructions. Filter by the intact
        // suffix first, then validate the exact layout and remaining prologue.
        if entry[PATCHED_ENTRY_PREFIX_BYTES..] != MAPPING_NEEDLE[PATCHED_ENTRY_PREFIX_BYTES..] {
            continue;
        }
        let original = entry == MAPPING_NEEDLE;
        let branch = instruction(entry, ENTRY_INSTRUCTION_0_OFFSET_BYTES) & BRANCH_OPCODE_MASK
            == BRANCH_OPCODE
            && entry[ENTRY_INSTRUCTION_1_OFFSET_BYTES..]
                == MAPPING_NEEDLE[ENTRY_INSTRUCTION_1_OFFSET_BYTES..];
        let absolute = instruction(entry, ENTRY_INSTRUCTION_0_OFFSET_BYTES)
            == LOAD_X17_LITERAL_OPCODE
            && instruction(entry, ENTRY_INSTRUCTION_1_OFFSET_BYTES) == BRANCH_X17_OPCODE
            && instruction(entry, ENTRY_INSTRUCTION_2_OFFSET_BYTES) as u64
                | ((instruction(entry, ENTRY_INSTRUCTION_3_OFFSET_BYTES) as u64)
                    << AARCH64_INSTRUCTION_WORD_BITS)
                != 0
            && entry[ENTRY_INSTRUCTION_4_OFFSET_BYTES..]
                == MAPPING_NEEDLE[ENTRY_INSTRUCTION_4_OFFSET_BYTES..];
        let aligned_absolute = instruction(entry, ENTRY_INSTRUCTION_0_OFFSET_BYTES)
            == NO_OPERATION_OPCODE
            && instruction(entry, ENTRY_INSTRUCTION_1_OFFSET_BYTES) == LOAD_X17_LITERAL_OPCODE
            && instruction(entry, ENTRY_INSTRUCTION_2_OFFSET_BYTES) == BRANCH_X17_OPCODE
            && instruction(entry, ENTRY_INSTRUCTION_3_OFFSET_BYTES) as u64
                | ((instruction(entry, ENTRY_INSTRUCTION_4_OFFSET_BYTES) as u64)
                    << AARCH64_INSTRUCTION_WORD_BITS)
                != 0;
        if original || branch || absolute || aligned_absolute {
            if found.is_some() {
                return None;
            }
            found = Some(offset);
        }
    }
    found
}

#[cfg(test)]
include!("../../../../tests/unit/live_input_mapper_hook.rs");
