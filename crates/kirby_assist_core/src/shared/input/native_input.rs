//! Smash's raw controller buttons, before user-configured mapping.
//! Layout/accessor source: HDR a8f98eace1c6a7b45c88cb3f0ac1ef05426624dc,
//! dynamic/src/ext.rs (get_player_idx_from_boma and Controller).
//!
//! This is the final conversion layer: HID-named request bits become Smash's
//! internal button positions, then merge with a fresh physical ButtonTrace.
//! Game mapping remains responsible for turning physical buttons into actions.
//! To support another button, verify its native position, update the table, and
//! test held/pressed/released behavior plus preservation of unrelated inputs.

use crate::assistance::controller::action_owner::Owner;
use crate::shared::observations::gameplay::ControllerOutput;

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
pub const MAPPER_DPAD_UP: u32 = 1;
pub const MAPPER_DPAD_RIGHT: u32 = 1 << 1;
pub const MAPPER_DPAD_DOWN: u32 = 1 << 2;
pub const MAPPER_DPAD_LEFT: u32 = 1 << 3;
pub const MAPPER_DPAD_BUTTONS: u32 = MAPPER_DPAD_UP | MAPPER_DPAD_RIGHT | MAPPER_DPAD_DOWN | MAPPER_DPAD_LEFT;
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

// Save order, picker labels and HID conversion must agree. Menu-only buttons
// are deliberately excluded from the inputs a recipe may request.
macro_rules! recipe_buttons {
    ($($button:ident: $bit:literal, $hid:ident, $token:literal, $label:literal;)+) => {
        $(pub const $button: u32 = 1 << $bit;)+
        const RECIPE_BUTTONS: u32 = 0 $(| $button)+;
        pub(crate) const BUTTON_TOKENS: &[(u32, &str)] = &[$(($button, $token)),+];
        pub(crate) const INPUT_BUTTONS: &[(u32, &str)] = &[$(($button, $label)),+];

        pub fn mapper_buttons(hid: u64) -> u32 {
            0 $(| bits_if(hid & crate::live_input::$hid != 0, $button))+
        }
    };
}
recipe_buttons! {
    MAPPER_A: 5, HID_A, "a", "A";
    MAPPER_B: 6, HID_B, "b", "B";
    MAPPER_X: 4, HID_X, "x", "X";
    MAPPER_Y: 7, HID_Y, "y", "Y";
    MAPPER_L: 8, HID_L, "l", "L";
    MAPPER_R: 9, HID_R, "r", "R";
    MAPPER_ZL: 10, HID_ZL, "zl", "ZL";
    MAPPER_ZR: 11, HID_ZR, "zr", "ZR";
}
pub const MAPPER_PLUS: u32 = 1 << 18;
pub const MAPPER_MINUS: u32 = 1 << 19;
pub const MAPPER_MENU: u32 = MAPPER_PLUS | MAPPER_MINUS;
/// Physical gameplay buttons shared by authored sequences and live controls.
pub const SEQUENCE_JUMP_BUTTONS: u32 = MAPPER_X | MAPPER_ZL;
pub const SEQUENCE_GRAB_BUTTONS: u32 = MAPPER_R | MAPPER_Y;
pub const SEQUENCE_GUARD_BUTTONS: u32 = MAPPER_ZR;
/// Native Grab also produces Guard and Attack.
pub const SEQUENCE_GUARD_INPUTS: u32 = SEQUENCE_GUARD_BUTTONS | SEQUENCE_GRAB_BUTTONS;
// Native Controller channels outside the ordinary face/shoulder words.
pub const MAPPER_DIGITAL_L: u32 = 1 << 28;
pub const MAPPER_DIGITAL_R: u32 = 1 << 29;
pub const MAPPER_EXTRA_BUTTONS: u32 = MAPPER_EXTRA_BUTTON_CHANNELS | MAPPER_DIGITAL_L | MAPPER_DIGITAL_R;
/// Native buttons that an assist policy may replace, excluding the D-pad.
pub const ASSIST_BUTTONS: u32 = RECIPE_BUTTONS
    | MAPPER_STICK_CLICKS
    | MAPPER_RIGHT_STICK_DIRECTIONS
    | MAPPER_EXTRA_BUTTONS;
/// Physical gameplay controls, excluding pause/menu and left-stick DI directions.
pub const GAMEPLAY_BUTTONS: u32 = ASSIST_BUTTONS | MAPPER_DPAD_BUTTONS;

/// Every gameplay control belongs to the caller: a fully owned input tape.
pub const fn fully_owned(owned: u32) -> bool {
    owned & GAMEPLAY_BUTTONS == GAMEPLAY_BUTTONS
}

/// `bits` when `condition` holds, otherwise no bits.
pub const fn bits_if(condition: bool, bits: u32) -> u32 {
    if condition {
        bits
    } else {
        0
    }
}

const SHOULDERS: [(u32, u32); 2] = [
    (MAPPER_L | MAPPER_ZL, MAPPER_DIGITAL_L),
    (MAPPER_R | MAPPER_ZR, MAPPER_DIGITAL_R),
];

/// Consume the alternate native click channel of an owned physical shoulder.
/// This expands suppression only; generated buttons keep their normal meaning.
pub fn physical_button_aliases(mask: u32) -> u32 {
    SHOULDERS.into_iter().fold(mask, |out, (buttons, alias)| out | bits_if(mask & buttons != 0, alias))
}

/// The click bit is shared by the two physical shoulders on each side.
pub fn reserved_button_aliases(mask: u32, physical: u32) -> u32 {
    let mut reserved = physical_button_aliases(mask);
    for (buttons, alias) in SHOULDERS {
        if physical & buttons & !mask != 0 {
            reserved &= !(alias & !mask);
        }
    }
    reserved
}

pub fn report_trigger_axes(axes: [f32; 2], mut suppressed: u32, held: u32) -> [f32; 2] {
    for (buttons, alias) in SHOULDERS {
        if held & buttons & !suppressed != 0 && suppressed & alias == 0 {
            suppressed &= !(buttons | alias);
        }
    }
    owned_trigger_axes(axes, suppressed)
}

/// Native analog trigger axes are independent of the button-history words.
/// Filter only an owned/consumed side, restoring both original axes after mapping.
pub fn owned_trigger_axes(physical: [f32; 2], suppressed: u32) -> [f32; 2] {
    std::array::from_fn(|i| {
        let (buttons, alias) = SHOULDERS[i];
        if suppressed & (buttons | alias) != 0 { 0. } else { physical[i] }
    })
}

/// Every exclusive tape forwards the same analog packet, including neutral
/// release frames. Partial helpers and native safety keep their existing path.
pub fn exclusive_sequence_stick(owned: u32, stick: Option<[f32; 2]>) -> Option<[f32; 2]> {
    stick.filter(|_| fully_owned(owned)).filter(|s| s.iter().all(|v| v.is_finite()))
}

/// Walking suppresses a dash flick; explicit full-strength Drift/Run must not.
pub fn sequence_flick_consumption(owned: u32, walking: bool) -> u32 {
    bits_if(owned & MAPPER_LEFT_STICK_HORIZONTAL != 0 && walking, MAPPER_LEFT_STICK_HORIZONTAL)
}

/// A fully owned input tape supplies its own buttons exclusively. Native safety
/// must win owner selection, rather than being mixed into another owner's tape.
pub fn selected_requests(owned: u32, selected: u32, other: u32) -> u32 {
    if fully_owned(owned) {
        selected
    } else {
        selected | (other & !owned)
    }
}

/// Check unreserved physical inputs for a manual override.
pub fn automatic_escape(
    layout: ControlLayout,
    held: u32,
    pressed: u32,
    reacting: bool,
    grounded: bool,
    requested: u32,
) -> bool {
    let jumps = layout.physical_jump_buttons();
    let starting_grounded_special = grounded && requested & MAPPER_B != 0;
    held & (jumps | SEQUENCE_GRAB_BUTTONS) != 0
        || reacting && !starting_grounded_special && pressed & SEQUENCE_GUARD_BUTTONS != 0
}

/// Arm a passive Up-B receipt only after final native Special + Up delivery.
/// Failed mapper attempts still spend their separate bounded pulse budget.
pub fn mapped_up_special_delivered(buttons: u32, left_y: i8) -> bool {
    buttons & MAPPED_SPECIAL != 0 && left_y > 63
}

/// A spot-dodge receipt needs Guard and a full Down request, without roll,
/// jump or grab input competing in the final native packet.
pub fn mapped_spot_dodge_delivered(buttons: u32, left_x: i8, left_y: i8) -> bool {
    buttons & (MAPPED_GUARD | MAPPED_GUARD_HOLD) != 0
        && buttons & (MAPPED_CATCH | MAPPED_JUMP | MAPPED_JUMP_MINI) == 0
        && (-63..=63).contains(&left_x)
        && left_y < -63
}

/// Serialize a normalized simulated stick axis into the native mapped-input packet.
/// Matches the controller packet's signed-byte scale; native deadzones still apply.
pub fn mapped_stick_axis(axis: f32) -> i8 {
    if axis.is_finite() {
        (axis.clamp(-1.0, 1.0) * i8::MAX as f32) as i8
    } else {
        0
    }
}

/// Select the largest signed-byte stick value strictly below native dash entry.
/// Unknown thresholds must not be replaced by an assumed walking strength.
pub fn fastest_walk_stick(walk_threshold: f32, dash_threshold: f32) -> Option<f32> {
    if !walk_threshold.is_finite()
        || !dash_threshold.is_finite()
        || !(0.0..dash_threshold).contains(&walk_threshold)
        || dash_threshold > 1.0
    {
        return None;
    }
    // Packets use 127, but native movement normalizes their bytes by 120.
    // Comparing the pre-map float with dash_stick_x permits dash-sized packets.
    (1..=120)
        .rev()
        .find(|&byte| {
            let native = byte as f32 / 120.0;
            native < dash_threshold && native >= walk_threshold
        })
        .map(|byte| byte as f32 / 127.0)
}

/// Fixed physical profile. L is reserved for assists and menu navigation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ControlLayout {
    #[default]
    Default,
}
impl ControlLayout {
    pub fn physical_jump_buttons(self) -> u32 { SEQUENCE_JUMP_BUTTONS }

    /// Collapse the two Grab sources only for gameplay decisions.
    pub fn policy_buttons(self, physical: u32) -> u32 {
        (physical & !MAPPER_Y) | bits_if(physical & MAPPER_Y != 0, MAPPER_R)
    }

    pub fn unreserved_buttons(self, physical: u32, reserved: u32) -> u32 {
        physical & !reserved_button_aliases(reserved, physical)
    }
}

/// Menu ownership is independent of whether a fighter policy can send a report.
pub fn menu_button_reservation(battle: bool, consumed: u32, builtin: u32) -> u32 {
    if battle {
        consumed | builtin
    } else {
        consumed & !builtin
    }
}

/// Only a standalone Minus press and release can claim another pad.
#[derive(Default)]
pub struct ControllerSelector {
    blocked: u8,
    armed: u8,
}

impl ControllerSelector {
    pub fn sample(&mut self, pads: &[Option<u64>; 8], active: usize) -> (u8, Option<u8>) {
        let mut connected = 0;
        let mut pressed = 0;
        let mut blocked = 0;
        let mut released = 0u8;
        for (index, buttons) in pads.iter().enumerate() {
            let Some(buttons) = buttons else { continue };
            let bit = 1 << index;
            connected |= bit;
            if index == active || self.blocked & bit != 0 || *buttons & crate::live_input::HID_PLUS != 0 {
                if *buttons != 0 { blocked |= bit; }
            } else if *buttons == crate::live_input::HID_MINUS {
                pressed |= bit;
            } else if *buttons == 0 {
                released |= self.armed & bit;
            } else {
                blocked |= bit;
            }
        }
        self.blocked = blocked;
        self.armed = pressed;
        (connected, (released.count_ones() == 1).then(|| released.trailing_zeros() as u8))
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
    let local_player = if controller_npad == HANDHELD_NPAD_ID { 0 } else { controller_npad };
    (selected_player < 8 && local_player == selected_player && (0..8).contains(&mapper_index))
        .then_some(mapper_index)
}

/// Converts read-only HID menu samples without expanding gameplay tape ownership.
pub fn menu_mapper_buttons(hid: u64) -> u32 {
    mapper_buttons(hid)
        | bits_if(hid & (1 << 4) != 0, MAPPER_L3)
        | bits_if(hid & (1 << 5) != 0, MAPPER_R3)
        | bits_if(hid & crate::live_input::HID_PLUS != 0, MAPPER_PLUS)
        | bits_if(hid & crate::live_input::HID_MINUS != 0, MAPPER_MINUS)
        | bits_if(hid & (1 << 12) != 0, MAPPER_DPAD_LEFT)
        | bits_if(hid & (1 << 13) != 0, MAPPER_DPAD_UP)
        | bits_if(hid & (1 << 14) != 0, MAPPER_DPAD_RIGHT)
        | bits_if(hid & (1 << 15) != 0, MAPPER_DPAD_DOWN)
}

/// Receipt requirements resolved only for the winning proposal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReceiptRequirements {
    pub reflect: bool,
    pub counter: bool,
    pub spacing: bool,
    pub grab_target: Option<u32>,
    pub dodge_punish_target: Option<u32>,
    pub dodge_target: Option<u32>,
    pub up_special: Option<(u32, Owner)>,
}

impl ReceiptRequirements {
    /// Raw delivery only stages receipts; mapped output still confirms native input.
    pub fn with_raw_delivery(self, grab: bool, special: bool) -> Self {
        Self {
            reflect: false,
            counter: false,
            grab_target: self.grab_target.filter(|_| grab),
            dodge_punish_target: self.dodge_punish_target.filter(|_| grab),
            up_special: self.up_special.filter(|_| special),
            ..self
        }
    }
}

/// Copied delivery metadata for the selected owner, before native mapping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProposalMetadata {
    pub right_stick: Option<[f32; 2]>,
    pub right_stick_active: bool,
    pub walking: bool,
}

/// Grounded grabs need a neutral C-stick to avoid a native smash input.
pub fn grounded_grab_requested(requested: u32, situation: i32) -> bool {
    situation == crate::fighters::native_states::situation::GROUND && requested & SEQUENCE_GRAB_BUTTONS != 0
}

impl ProposalMetadata {
    pub fn cancel_right_stick(
        self,
        owner: Option<Owner>,
        output: ControllerOutput,
        situation: i32,
        fresh: bool,
    ) -> Option<[f32; 2]> {
        if owner == Some(Owner::Spacing) && output.owned & MAPPER_A == 0
            && output.requested & SEQUENCE_GRAB_BUTTONS == 0
        {
            return None;
        }
        if grounded_grab_requested(output.requested, situation) {
            return Some([0.; 2]);
        }
        let current = fresh
            && match owner {
                Some(Owner::AutoReact | Owner::OptionRead) => output.owned != 0,
                Some(Owner::OutOfShield) => self.right_stick_active,
                Some(Owner::Ledge | Owner::Spacing | Owner::Defense) => true,
                _ => false,
            };
        if current {
            self.right_stick
        } else {
            None
        }
    }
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

/// Changes only assist-owned bits and their edge history. The caller supplies
/// a fresh physical trace each mapping call and restores it after mapping.
#[derive(Default)]
pub struct MapperButtonOverlay {
    last_output: Option<u32>,
    last_affected: u32,
}
impl MapperButtonOverlay {
    pub(crate) fn from_previous_buttons(previous: u32) -> Self {
        Self { last_output: Some(previous), last_affected: 0 }
    }

    /// Buttons held by the player on the last report visible to the game.
    pub(crate) fn previous_manual_buttons(&self) -> u32 {
        self.last_output.unwrap_or(0) & !self.last_affected
    }

    /// Restores the state to its initial configuration.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    // `human` must come from the freshly read physical structure, not our last
    // returned trace. The native hook saves/restores that structure around the
    // original mapping call; this helper only returns an ordinary Rust value.
    pub fn apply(&mut self, human: ButtonTrace, requested: u64, owned: u64) -> ButtonTrace {
        let requested = mapper_buttons(requested);
        let owned = mapper_buttons(owned);
        // Include the previous update's affected bits for one final release or
        // hand-back to human input when the scenario ends. Otherwise a synthetic
        // press could disappear without the corresponding release edge.
        self.apply_raw(human, requested, owned)
    }

    /// Already-converted native masks for manual D-pad/stick ownership. Callers
    /// must limit masks to their own controls; use apply() for HID-named requests.
    pub fn apply_raw(&mut self, human: ButtonTrace, requested: u32, owned: u32) -> ButtonTrace {
        // requested = bits to turn ON; owned = bits automation may replace,
        // including turning them OFF. Request=0 with owned=ZR releases ZR even
        // when the human holds it; request=0/owned=0 hands it back to the human.
        let affected = requested | owned | self.last_affected;
        // & !mask clears only owned bits, then | adds requested presses.
        // Buttons outside the mask are copied unchanged from the human trace.
        let held = (human.held & !owned) | requested;
        let previous = (human.previous & !affected) | (self.last_output.unwrap_or(human.previous) & affected);
        // Rebuild edges only for affected buttons; unrelated native edge words
        // remain untouched. last_output supplies the previous GAME-visible state.
        // For an affected bit: pressed = held now AND not held previously;
        // released = held previously AND not held now. A continuous held bit
        // has neither edge, which is why repeatedly writing "held" isn't turbo.
        let result = ButtonTrace {
            held,
            previous,
            pressed: (human.pressed & !affected) | (held & !previous & affected),
            released: (human.released & !affected) | (previous & !held & affected),
        };
        self.last_output = Some(held);
        self.last_affected = requested | owned;
        result
    }
}

mod controller_route {
    //! Pinned controller ownership-chain reads, shared with host-tested input helpers.
    use super::MAPPER_SLOT_COUNT;
    pub(super) const MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES: usize = 0x48;
    pub(super) const CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES: usize = 0x118;
    pub(super) const INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES: usize = 0x58;
    pub(super) const CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES: usize = 8;
    pub(super) const INPUT_INDEX_FIELD_OFFSET_BYTES: usize = 8;
    pub(super) const MINIMUM_NATIVE_POINTER_ADDRESS: usize = 0x1000;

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
        let control = read_native_pointer(accessor, MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES)?;
        let first = read_native_pointer(control, CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES)?;
        let second = read_native_pointer(first, INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES)?;
        let input = read_native_pointer(second, CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES)?;
        let index = input.add(INPUT_INDEX_FIELD_OFFSET_BYTES).cast::<i32>().read();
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
        address >= MINIMUM_NATIVE_POINTER_ADDRESS && address.is_multiple_of(std::mem::align_of::<usize>())
    }
}
pub use controller_route::controller_index;

// Compiled only by cargo test on the host; these assertions are not live
// Switch logging or gameplay callbacks. Add regressions here for new behavior.
#[cfg(test)]
use crate::live_input::{HID_A, HID_B, HID_ZR};
#[cfg(test)]
#[path = "../../../tests/unit/native_input.rs"]
mod tests;
