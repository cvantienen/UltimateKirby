//! Physical controller reports, HID conversion and native mapper identification.
// These bit positions name Nintendo HID buttons, not Smash's mapper bitfield.
// Example: A is bit 0 here but bit 5 in native_input.rs. Keep the conversion
// explicit rather than copying a u64 mask directly into native Controller memory.
pub const HID_A: u64 = 1;
pub const HID_B: u64 = 1 << 1;
pub const HID_X: u64 = 1 << 2;
pub const HID_Y: u64 = 1 << 3;
pub const HID_L: u64 = 1 << 6;
pub const HID_R: u64 = 1 << 7;
pub const HID_ZL: u64 = 1 << 8;
pub const HID_ZR: u64 = 1 << 9;
pub const HID_PLUS: u64 = 1 << 10;
pub const HID_MINUS: u64 = 1 << 11;

// MappedInputs::buttons is a different word from ControlModule button IDs.
// Pinned HDR ext.rs a8f98eace1c6a7b45c88cb3f0ac1ef05426624dc, Buttons.
pub const MAPPED_SPECIAL: u32 = 0x2;
pub const MAPPED_ATTACK: u32 = 0x1;
pub const MAPPED_GUARD: u32 = 0x8;
pub const MAPPED_CATCH: u32 = 0x10;
pub const MAPPED_JUMP: u32 = 0x4;
pub const MAPPED_JUMP_MINI: u32 = 0x40;
pub const MAPPED_GUARD_HOLD: u32 = 0x10000;
pub const MAPPED_TAUNT_UP: u32 = 0x400;
pub const MAPPED_TAUNT_DOWN: u32 = 0x1000;
pub const MAPPED_TAUNT_SIDES: u32 = 0x6000;
pub const MAPPED_ATTACK_RAW: u32 = 0x200;
pub const MAPPED_ATTACK_HOLD_BITS: u32 = MAPPED_ATTACK | MAPPED_ATTACK_RAW;
/// `NPAD_ID_HANDHELD` from libnx's `hid.h`.
pub const HANDHELD_NPAD_ID: u32 = 0x20;

pub const MAPPER_SLOT_COUNT: i32 = 8;

/// Optional exchange operation. Submit once inside the corresponding mapper
/// callback using `codec::encode`; a successful response decodes as `()`.
/// This reports observations only. It never changes the native mapper input.
pub const REPORT_ASSISTED: u32 = 10;

/// Physical mapper units, before the game's button remapping and quantization.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AssistedState {
    pub buttons: u32,
    pub sticks: [f32; 4],
    pub triggers: [f32; 2],
}

/// Flags are opaque to the reader. `None` is different from a reported zero.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AssistedInput {
    pub index: i32,
    pub state: Option<AssistedState>,
    pub flags: Option<u64>,
}

impl AssistedInput {
    pub fn valid_for(self, index: i32) -> bool {
        self.index == index
            && (0..MAPPER_SLOT_COUNT).contains(&index)
            && (self.state.is_some() || self.flags.is_some())
            && self
                .state
                .is_none_or(|s| s.sticks.into_iter().chain(s.triggers).all(f32::is_finite))
    }
}

pub const MAPPER_DPAD_UP: u32 = 1;
pub const MAPPER_DPAD_RIGHT: u32 = 1 << 1;
pub const MAPPER_DPAD_DOWN: u32 = 1 << 2;
pub const MAPPER_DPAD_LEFT: u32 = 1 << 3;
pub const MAPPER_DPAD_BUTTONS: u32 =
    MAPPER_DPAD_UP | MAPPER_DPAD_RIGHT | MAPPER_DPAD_DOWN | MAPPER_DPAD_LEFT;
pub const MAPPER_L3: u32 = 1 << 16;
pub const MAPPER_R3: u32 = 1 << 17;
pub const MAPPER_STICK_CLICKS: u32 = MAPPER_L3 | MAPPER_R3;
// Controller::ButtonBitfield l_*/r_* digital stick aliases in the pinned HDR
// layout. A stick flick includes these as well as its analog axis.
pub const MAPPER_LEFT_STICK_UP: u32 = 1 << 20;
pub const MAPPER_LEFT_STICK_RIGHT: u32 = 1 << 21;
pub const MAPPER_LEFT_STICK_DOWN: u32 = 1 << 22;
pub const MAPPER_LEFT_STICK_LEFT: u32 = 1 << 23;
pub const MAPPER_LEFT_STICK_HORIZONTAL: u32 = MAPPER_LEFT_STICK_RIGHT | MAPPER_LEFT_STICK_LEFT;
pub const MAPPER_LEFT_STICK_DIRECTIONS: u32 = 0xf << 20;
pub const MAPPER_RIGHT_STICK_UP: u32 = 1 << 24;
pub const MAPPER_RIGHT_STICK_RIGHT: u32 = 1 << 25;
pub const MAPPER_RIGHT_STICK_DOWN: u32 = 1 << 26;
pub const MAPPER_RIGHT_STICK_LEFT: u32 = 1 << 27;
pub const MAPPER_RIGHT_STICK_DIRECTIONS: u32 = 0xf << 24;
const MAPPER_EXTRA_BUTTON_CHANNELS: u32 = 0xf << 12;

macro_rules! mapper_bits {
    ($($button:ident: $bit:literal, $hid:ident;)+) => {
        $(pub const $button: u32 = 1 << $bit;)+
        pub fn mapper_buttons(hid: u64) -> u32 {
            0 $(| bits_if(hid & $hid != 0, $button))+
        }
    };
}
mapper_bits! {
    MAPPER_A: 5, HID_A;
    MAPPER_B: 6, HID_B;
    MAPPER_X: 4, HID_X;
    MAPPER_Y: 7, HID_Y;
    MAPPER_L: 8, HID_L;
    MAPPER_R: 9, HID_R;
    MAPPER_ZL: 10, HID_ZL;
    MAPPER_ZR: 11, HID_ZR;
}
pub const MAPPER_PLUS: u32 = 1 << 18;
pub const MAPPER_MINUS: u32 = 1 << 19;
pub const MAPPER_MENU: u32 = MAPPER_PLUS | MAPPER_MINUS;
// Native Controller channels outside the ordinary face/shoulder words.
pub const MAPPER_DIGITAL_L: u32 = 1 << 28;
pub const MAPPER_DIGITAL_R: u32 = 1 << 29;
pub const MAPPER_EXTRA_BUTTONS: u32 =
    MAPPER_EXTRA_BUTTON_CHANNELS | MAPPER_DIGITAL_L | MAPPER_DIGITAL_R;
/// `bits` when `condition` holds, otherwise no bits.
pub const fn bits_if(condition: bool, bits: u32) -> u32 {
    if condition {
        bits
    } else {
        0
    }
}

/// Bind the configured physical controller to its current game mapper slot.
/// Controller identity and mapper slot are separate namespaces: controller 0
/// can occupy another mapper slot after entering a different battle lobby.
pub fn selected_controller_mapper(
    selected_player: u32,
    controller_npad: u32,
    mapper_index: i32,
) -> Option<i32> {
    // libnx hid.h: No1..No8 = 0..7; Handheld has its own ID. It is the
    // console's local Player 1 input, rather than an additional battle slot.
    let local_player = if controller_npad == HANDHELD_NPAD_ID {
        0
    } else {
        controller_npad
    };
    (selected_player < 8 && local_player == selected_player && (0..8).contains(&mapper_index))
        .then_some(mapper_index)
}

/// Converts read-only HID menu samples without expanding gameplay tape ownership.
pub fn menu_mapper_buttons(hid: u64) -> u32 {
    mapper_buttons(hid)
        | bits_if(hid & (1 << 4) != 0, MAPPER_L3)
        | bits_if(hid & (1 << 5) != 0, MAPPER_R3)
        | bits_if(hid & HID_PLUS != 0, MAPPER_PLUS)
        | bits_if(hid & HID_MINUS != 0, MAPPER_MINUS)
        | bits_if(hid & (1 << 12) != 0, MAPPER_DPAD_LEFT)
        | bits_if(hid & (1 << 13) != 0, MAPPER_DPAD_UP)
        | bits_if(hid & (1 << 14) != 0, MAPPER_DPAD_RIGHT)
        | bits_if(hid & (1 << 15) != 0, MAPPER_DPAD_DOWN)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
// All four words describe one view of the same input. `pressed` is an edge
// (off -> on), whereas `held` stays on for as long as a button remains pressed.
pub struct ButtonTrace {
    pub held: u32,
    pub previous: u32,
    pub pressed: u32,
    pub released: u32,
}

impl ButtonTrace {
    /// Remove a physical control and both of its edges from this poll.
    pub fn without(self, mask: u32) -> Self {
        Self {
            held: self.held & !mask,
            previous: self.previous & !mask,
            pressed: self.pressed & !mask,
            released: self.released & !mask,
        }
    }
}

pub mod controller_route {
    //! Pinned controller ownership-chain reads, shared with host-tested input helpers.
    use super::MAPPER_SLOT_COUNT;
    pub const MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES: usize = 0x48;
    pub const CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES: usize = 0x118;
    pub const INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES: usize = 0x58;
    pub const CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES: usize = 8;
    pub const INPUT_INDEX_FIELD_OFFSET_BYTES: usize = 8;
    pub const MINIMUM_NATIVE_POINTER_ADDRESS: usize = 0x1000;

    /// Resolve the input-mapper index through the game's controller ownership chain.
    /// A ControlModule's +8 field is NOT its controller index.
    /// # Safety
    /// `accessor` and every non-null pointer in this game-version-specific chain
    /// must point to live, sufficiently large, aligned native allocations.
    pub unsafe fn controller_index(accessor: *const u8) -> Option<i32> {
        if !native_pointer_address(accessor) {
            return None;
        }
        // Each step loads the pointer stored at an offset in the previous object.
        // add(offset) alone moves an address; read() follows the stored pointer.
        // A non-null pointer is still not proof of validity: native lifetime/version
        // checks remain the caller's responsibility, as documented in Safety above.
        let control = read_native_pointer(
            accessor,
            MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES,
        )?;
        let first =
            read_native_pointer(control, CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES)?;
        let second =
            read_native_pointer(first, INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES)?;
        let input = read_native_pointer(second, CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES)?;
        let index = input
            .add(INPUT_INDEX_FIELD_OFFSET_BYTES)
            .cast::<i32>()
            .read();
        (0..MAPPER_SLOT_COUNT).contains(&index).then_some(index)
    }

    /// Follow the pointer stored `offset` bytes into `object`; same safety contract
    /// as `controller_index`.
    unsafe fn read_native_pointer(object: *const u8, offset: usize) -> Option<*const u8> {
        let pointer = object.add(offset).cast::<*const u8>().read();
        native_pointer_address(pointer).then_some(pointer)
    }

    // These checks reject null, small sentinel and misaligned addresses. They do
    // NOT prove mapped memory or object lifetime; callers must validate the live
    // native callback identity/readiness before entering this chain.
    /// Checks whether native pointer address.
    fn native_pointer_address(pointer: *const u8) -> bool {
        let address = pointer as usize;
        address >= MINIMUM_NATIVE_POINTER_ADDRESS
            && address.is_multiple_of(std::mem::align_of::<usize>())
    }
}
pub use controller_route::controller_index;

const AARCH64_INSTRUCTION_BYTES: usize = 4;

/// Reject ambiguous matches rather than choosing an arbitrary aligned address.
fn unique_aligned_offset(
    text: &[u8],
    width: usize,
    matches: impl Fn(&[u8]) -> bool,
) -> Option<usize> {
    if width == 0 {
        return None;
    }
    let mut offsets = (0..=text.len().checked_sub(width)?)
        .step_by(AARCH64_INSTRUCTION_BYTES)
        .filter(|&offset| matches(&text[offset..offset + width]));
    let first = offsets.next()?;
    offsets.next().is_none().then_some(first)
}

pub fn unique_instruction_offset(text: &[u8], needle: &[u8]) -> Option<usize> {
    unique_aligned_offset(text, needle.len(), |entry| entry == needle)
}

pub mod mapper_hook {
    //! Startup-only recognition of the FIM mapper, including Skyline entry patches.
    //! No fixed game address, pointer dereference, or instruction modification here.

    pub const MAPPING_NEEDLE: &[u8] = &[
        0xff, 0x03, 0x02, 0xd1, 0xf7, 0x23, 0x00, 0xf9, 0xf6, 0x57, 0x05, 0xa9, 0xf4, 0x4f, 0x06,
        0xa9, 0xfd, 0x7b, 0x07, 0xa9, 0xfd, 0xc3, 0x01, 0x91, 0x3f, 0x04, 0x00, 0x31, 0xe0, 0x77,
        0x00, 0x54,
    ];

    use super::AARCH64_INSTRUCTION_BYTES;
    const AARCH64_INSTRUCTION_WORD_BITS: u32 = 32;
    const PATCHED_ENTRY_PREFIX_BYTES: usize = 5 * AARCH64_INSTRUCTION_BYTES;
    const ENTRY_INSTRUCTION_0_OFFSET_BYTES: usize = 0;
    const ENTRY_INSTRUCTION_1_OFFSET_BYTES: usize = AARCH64_INSTRUCTION_BYTES;
    const ENTRY_INSTRUCTION_2_OFFSET_BYTES: usize = 2 * AARCH64_INSTRUCTION_BYTES;
    const ENTRY_INSTRUCTION_3_OFFSET_BYTES: usize = 3 * AARCH64_INSTRUCTION_BYTES;
    const ENTRY_INSTRUCTION_4_OFFSET_BYTES: usize = 4 * AARCH64_INSTRUCTION_BYTES;
    const BRANCH_OPCODE_MASK: u32 = 0xfc00_0000;
    const BRANCH_OPCODE: u32 = 0x1400_0000;
    pub const LOAD_X17_LITERAL_OPCODE: u32 = 0x5800_0051;
    pub const BRANCH_X17_OPCODE: u32 = 0xd61f_0220;
    pub const NO_OPERATION_OPCODE: u32 = 0xd503_201f;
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
        super::unique_aligned_offset(text, MAPPING_NEEDLE.len(), |entry| {
            // Skyline overwrites at most five instructions. Filter by the intact
            // suffix first, then validate the exact layout and remaining prologue.
            if entry[PATCHED_ENTRY_PREFIX_BYTES..] != MAPPING_NEEDLE[PATCHED_ENTRY_PREFIX_BYTES..] {
                return false;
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
            original || branch || absolute || aligned_absolute
        })
    }
}
pub use mapper_hook::mapper_offset;
