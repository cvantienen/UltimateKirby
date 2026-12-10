//! Smash's raw controller buttons, before user-configured mapping.
//! Layout/accessor source: HDR a8f98eace1c6a7b45c88cb3f0ac1ef05426624dc,
//! dynamic/src/ext.rs (get_player_idx_from_boma and Controller).
//!
//! This is the final conversion layer: HID-named request bits become Smash's
//! internal button positions, then merge with a fresh physical ButtonTrace.
//! Game mapping remains responsible for turning physical buttons into actions.
//! To support another button, verify its native position, add a conversion, and
//! test held/pressed/released behavior plus preservation of unrelated inputs.
use crate::live_input::{HID_A, HID_B, HID_L, HID_R, HID_X, HID_Y, HID_ZL, HID_ZR};

// MappedInputs::buttons is a different word from ControlModule button IDs.
// Pinned HDR ext.rs a8f98eace1c6a7b45c88cb3f0ac1ef05426624dc, Buttons.
/// `MAPPED_SPECIAL` is a configuration value used by the Smash runtime.
pub const MAPPED_SPECIAL: u32 = 0x2;
/// `MAPPED_ATTACK` is a configuration value used by the Smash runtime.
pub const MAPPED_ATTACK: u32 = 0x1;
/// `MAPPED_GUARD` is a configuration value used by the Smash runtime.
pub const MAPPED_GUARD: u32 = 0x8;
/// `MAPPED_CATCH` is a configuration value used by the Smash runtime.
pub const MAPPED_CATCH: u32 = 0x10;
/// `MAPPED_JUMP` is a configuration value used by the Smash runtime.
pub const MAPPED_JUMP: u32 = 0x4;
/// `MAPPED_JUMP_MINI` is a configuration value used by the Smash runtime.
pub const MAPPED_JUMP_MINI: u32 = 0x40;
/// `MAPPED_GUARD_HOLD` is a configuration value used by the Smash runtime.
pub const MAPPED_GUARD_HOLD: u32 = 0x10000;
/// `MAPPED_TAUNT_UP` is a configuration value used by the Smash runtime.
pub const MAPPED_TAUNT_UP: u32 = 0x400;
/// `MAPPED_TAUNT_DOWN` is a configuration value used by the Smash runtime.
pub const MAPPED_TAUNT_DOWN: u32 = 0x1000;
/// `MAPPED_TAUNT_SIDES` is a configuration value used by the Smash runtime.
pub const MAPPED_TAUNT_SIDES: u32 = 0x6000;
/// `MAPPED_ATTACK_RAW` is a configuration value used by the Smash runtime.
pub const MAPPED_ATTACK_RAW: u32 = 0x200;
/// `MAPPED_ATTACK_HOLD_BITS` is a configuration value used by the Smash runtime.
pub const MAPPED_ATTACK_HOLD_BITS: u32 = MAPPED_ATTACK | MAPPED_ATTACK_RAW;
/// `MAPPED_CSTICK_BUTTON` is a configuration value used by the Smash runtime.
const MAPPED_CSTICK_BUTTON: u32 = 0x80;
/// `NPAD_ID_HANDHELD` from libnx's `hid.h`.
pub const HANDHELD_NPAD_ID: u32 = 0x20;

/// `MAPPER_SLOT_COUNT` is a configuration value used by the Smash runtime.
pub const MAPPER_SLOT_COUNT: i32 = 8;
/// `MAPPER_DPAD_UP` is a configuration value used by the Smash runtime.
pub const MAPPER_DPAD_UP: u32 = 1;
/// `MAPPER_DPAD_RIGHT` is a configuration value used by the Smash runtime.
pub const MAPPER_DPAD_RIGHT: u32 = 1 << 1;
/// `MAPPER_DPAD_DOWN` is a configuration value used by the Smash runtime.
pub const MAPPER_DPAD_DOWN: u32 = 1 << 2;
/// `MAPPER_DPAD_LEFT` is a configuration value used by the Smash runtime.
pub const MAPPER_DPAD_LEFT: u32 = 1 << 3;
/// `MAPPER_DPAD_BUTTONS` is a configuration value used by the Smash runtime.
pub const MAPPER_DPAD_BUTTONS: u32 =
    MAPPER_DPAD_UP | MAPPER_DPAD_RIGHT | MAPPER_DPAD_DOWN | MAPPER_DPAD_LEFT;
/// `MAPPER_STICK_CLICKS` is a configuration value used by the Smash runtime.
pub const MAPPER_STICK_CLICKS: u32 = 3 << 16;
// Controller::ButtonBitfield l_*/r_* digital stick aliases in the pinned HDR
// layout. A stick flick includes these as well as its analog axis.
/// `MAPPER_LEFT_STICK_UP` is a configuration value used by the Smash runtime.
pub const MAPPER_LEFT_STICK_UP: u32 = 1 << 20;
/// `MAPPER_LEFT_STICK_RIGHT` is a configuration value used by the Smash runtime.
pub const MAPPER_LEFT_STICK_RIGHT: u32 = 1 << 21;
/// `MAPPER_LEFT_STICK_DOWN` is a configuration value used by the Smash runtime.
pub const MAPPER_LEFT_STICK_DOWN: u32 = 1 << 22;
/// `MAPPER_LEFT_STICK_LEFT` is a configuration value used by the Smash runtime.
pub const MAPPER_LEFT_STICK_LEFT: u32 = 1 << 23;
/// `MAPPER_LEFT_STICK_HORIZONTAL` is a configuration value used by the Smash runtime.
pub const MAPPER_LEFT_STICK_HORIZONTAL: u32 = MAPPER_LEFT_STICK_RIGHT | MAPPER_LEFT_STICK_LEFT;
/// `MAPPER_LEFT_STICK_DIRECTIONS` is a configuration value used by the Smash runtime.
pub const MAPPER_LEFT_STICK_DIRECTIONS: u32 = 0xf << 20;
/// `MAPPER_RIGHT_STICK_UP` is a configuration value used by the Smash runtime.
pub const MAPPER_RIGHT_STICK_UP: u32 = 1 << 24;
/// `MAPPER_RIGHT_STICK_RIGHT` is a configuration value used by the Smash runtime.
pub const MAPPER_RIGHT_STICK_RIGHT: u32 = 1 << 25;
/// `MAPPER_RIGHT_STICK_DOWN` is a configuration value used by the Smash runtime.
pub const MAPPER_RIGHT_STICK_DOWN: u32 = 1 << 26;
/// `MAPPER_RIGHT_STICK_LEFT` is a configuration value used by the Smash runtime.
pub const MAPPER_RIGHT_STICK_LEFT: u32 = 1 << 27;
/// `MAPPER_RIGHT_STICK_DIRECTIONS` is a configuration value used by the Smash runtime.
pub const MAPPER_RIGHT_STICK_DIRECTIONS: u32 = 0xf << 24;
/// `MAPPER_EXTRA_BUTTON_CHANNELS` is a configuration value used by the Smash runtime.
const MAPPER_EXTRA_BUTTON_CHANNELS: u32 = 0xf << 12;
/// `MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const MODULE_ACCESSOR_CONTROL_MODULE_POINTER_OFFSET_BYTES: usize = 0x48;
/// `CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES: usize = 0x118;
/// `INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES: usize = 0x58;
/// `CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const CONTROLLER_RECORD_INDEX_POINTER_OFFSET_BYTES: usize = 8;
/// `INPUT_INDEX_FIELD_OFFSET_BYTES` is a configuration value used by the Smash runtime.
const INPUT_INDEX_FIELD_OFFSET_BYTES: usize = 8;
/// `MINIMUM_NATIVE_POINTER_ADDRESS` is a configuration value used by the Smash runtime.
const MINIMUM_NATIVE_POINTER_ADDRESS: usize = 0x1000;
/// `MAPPER_A` is a configuration value used by the Smash runtime.
pub const MAPPER_A: u32 = 1 << 5;
/// `MAPPER_B` is a configuration value used by the Smash runtime.
pub const MAPPER_B: u32 = 1 << 6;
/// `MAPPER_X` is a configuration value used by the Smash runtime.
pub const MAPPER_X: u32 = 1 << 4;
/// `MAPPER_Y` is a configuration value used by the Smash runtime.
pub const MAPPER_Y: u32 = 1 << 7;
/// `MAPPER_L` is a configuration value used by the Smash runtime.
pub const MAPPER_L: u32 = 1 << 8;
/// `MAPPER_R` is a configuration value used by the Smash runtime.
pub const MAPPER_R: u32 = 1 << 9;
/// `MAPPER_ZL` is a configuration value used by the Smash runtime.
pub const MAPPER_ZL: u32 = 1 << 10;
/// `MAPPER_ZR` is a configuration value used by the Smash runtime.
pub const MAPPER_ZR: u32 = 1 << 11;
/// `MAPPER_PLUS` is a configuration value used by the Smash runtime.
pub const MAPPER_PLUS: u32 = 1 << 18;
/// `MAPPER_MINUS` is a configuration value used by the Smash runtime.
pub const MAPPER_MINUS: u32 = 1 << 19;
/// `MAPPER_MENU` is a configuration value used by the Smash runtime.
pub const MAPPER_MENU: u32 = MAPPER_PLUS | MAPPER_MINUS;
// Established recipe layout, BEFORE physical custom-button bindings. Brother
// translates these canonical inputs only at the existing physical overlay.
/// `SEQUENCE_JUMP_BUTTONS` is a configuration value used by the Smash runtime.
pub const SEQUENCE_JUMP_BUTTONS: u32 = MAPPER_X | MAPPER_Y | MAPPER_ZL;
/// `SEQUENCE_GUARD_BUTTONS` is a configuration value used by the Smash runtime.
pub const SEQUENCE_GUARD_BUTTONS: u32 = MAPPER_ZR;
/// Native Grab also expands to Guard/Attack; it is a guard-producing alias,
/// while canonical X/Y/ZL remain jump inputs.
pub const SEQUENCE_GUARD_INPUTS: u32 = SEQUENCE_GUARD_BUTTONS | MAPPER_R;
// Native Controller channels outside the ordinary face/shoulder words.
/// `MAPPER_DIGITAL_L` is a configuration value used by the Smash runtime.
pub const MAPPER_DIGITAL_L: u32 = 1 << 28;
/// `MAPPER_DIGITAL_R` is a configuration value used by the Smash runtime.
pub const MAPPER_DIGITAL_R: u32 = 1 << 29;
/// `MAPPER_EXTRA_BUTTONS` is a configuration value used by the Smash runtime.
pub const MAPPER_EXTRA_BUTTONS: u32 =
    MAPPER_EXTRA_BUTTON_CHANNELS | MAPPER_DIGITAL_L | MAPPER_DIGITAL_R;
/// Native buttons that an assist policy may replace, excluding the D-pad.
pub const ASSIST_BUTTONS: u32 = MAPPER_A
    | MAPPER_B
    | MAPPER_X
    | MAPPER_Y
    | MAPPER_L
    | MAPPER_R
    | MAPPER_ZL
    | MAPPER_ZR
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
pub(crate) const fn bits_if(condition: bool, bits: u32) -> u32 {
    if condition {
        bits
    } else {
        0
    }
}

/// Consume the alternate native click channel of an owned physical shoulder.
/// This expands suppression only; generated buttons keep their normal meaning.
pub fn physical_button_aliases(mask: u32) -> u32 {
    mask | bits_if(mask & (MAPPER_L | MAPPER_ZL) != 0, MAPPER_DIGITAL_L)
        | bits_if(mask & (MAPPER_R | MAPPER_ZR) != 0, MAPPER_DIGITAL_R)
}

/// Native analog trigger axes are independent of the button-history words.
/// Filter only an owned/consumed side, restoring both original axes after mapping.
pub fn owned_trigger_axes(physical: [f32; 2], suppressed: u32) -> [f32; 2] {
    [
        if suppressed & (MAPPER_L | MAPPER_ZL | MAPPER_DIGITAL_L) != 0 {
            0.
        } else {
            physical[0]
        },
        if suppressed & (MAPPER_R | MAPPER_ZR | MAPPER_DIGITAL_R) != 0 {
            0.
        } else {
            physical[1]
        },
    ]
}

/// Every exclusive tape forwards the same analog packet, including neutral
/// release frames. Partial helpers and native safety keep their existing path.
pub fn exclusive_sequence_stick(owned: u32, stick: Option<[f32; 2]>) -> Option<[f32; 2]> {
    stick
        .filter(|_| fully_owned(owned))
        .filter(|s| s.iter().all(|v| v.is_finite()))
}

/// Walking suppresses a dash flick; explicit full-strength Drift/Run must not.
pub fn sequence_flick_consumption(owned: u32, walking: bool) -> u32 {
    bits_if(owned & MAPPER_LEFT_STICK_HORIZONTAL != 0 && walking, MAPPER_LEFT_STICK_HORIZONTAL)
}

/// Raw source buttons/axes were already masked before native mapping. Preserve
/// its action result: e.g. Grab can contain Guard/Attack flags and ZL is Jump in
/// the canonical recipe layout. Only suppress an unrequested physical C-stick.
pub fn mapped_sequence_cstick(buttons: u32, right: [f32; 2]) -> u32 {
    if right == [0.; 2] {
        buttons & !MAPPED_CSTICK_BUTTON
    } else {
        buttons
    }
}

/// Fixed automatic and authored sequence tapes own all raw sources. Remove
/// unrequested jump/shield output that can turn a dash/Up-B into a jump/roll.
/// An explicit sequence jump request must also survive native mapper history as
/// a mapped jump edge; otherwise a one-frame recipe pulse can be lost entirely.
pub fn mapped_automatic_actions(buttons: u32, requested: u32) -> u32 {
    let mut result = buttons;
    if requested & SEQUENCE_JUMP_BUTTONS != 0 {
        // The selected tape's short-hop metadata is applied separately. Native
        // paired-button/history flags must not shorten an explicit full hop.
        result = (result & !MAPPED_JUMP_MINI) | MAPPED_JUMP;
    } else {
        result &= !(MAPPED_JUMP | MAPPED_JUMP_MINI);
    }
    if requested & SEQUENCE_GUARD_INPUTS == 0 {
        result &= !(MAPPED_GUARD | MAPPED_GUARD_HOLD);
    }
    result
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

/// Fixed native jump triggers are never custom-binding sources. Manual escape
/// suspends automatic modes rather than mixing human input into their tapes.
pub fn automatic_escape(
    layout: ControlLayout,
    held: u32,
    pressed: u32,
    reacting: bool,
    grounded: bool,
    requested: u32,
) -> bool {
    let jumps = match layout {
        ControlLayout::Default => MAPPER_ZL,
        ControlLayout::Brother => MAPPER_R | MAPPER_ZR,
    };
    let starting_grounded_special = grounded && requested & MAPPER_B != 0;
    held & (jumps | layout.physical_buttons(MAPPER_R)) != 0
        || reacting
            && !starting_grounded_special
            && pressed & layout.physical_buttons(SEQUENCE_GUARD_BUTTONS) != 0
}

/// Arm a passive Up-B receipt only after final native Special + Up delivery.
/// Failed mapper attempts still spend their separate bounded pulse budget.
pub fn mapped_up_special_delivered(buttons: u32, left_y: i8) -> bool {
    buttons & MAPPED_SPECIAL != 0 && left_y > 63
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

/// Reject stale automation without erasing the player's physical movement.
/// Action buttons remain suppressed because the native mapper saw stale input.
pub fn stale_overlay_sticks(left: [f32; 2], right: [f32; 2]) -> ([i8; 2], [i8; 2]) {
    (left.map(mapped_stick_axis), right.map(mapped_stick_axis))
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
    (1..=120).rev()
        .find(|&byte| {
            let native = byte as f32 / 120.0;
            native < dash_threshold && native >= walk_threshold
        })
        .map(|byte| byte as f32 / 127.0)
}

/// Drop every `sources` bit, then add each pair's destination when any of its
/// source bits is held. Bits outside `sources` pass through unchanged.
fn remap_buttons(buttons: u32, sources: u32, pairs: &[(u32, u32)]) -> u32 {
    pairs
        .iter()
        .fold(buttons & !sources, |mapped, &(from, to)| {
            mapped | bits_if(buttons & from != 0, to)
        })
}

/// Available `ControlLayout` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlLayout {
    #[default]
    /// `Default` option in the `ControlLayout` Smash policy state.
    Default,
    /// A=Attack, L=Special, R/ZR=Jump, ZL=Shield, X=Grab.
    /// Turbo t-bag remains an independent, configurable button role.
    Brother,
}
impl ControlLayout {
    /// Convert physical assist triggers into the canonical controls consumed by
    /// policies. Native R/ZR jumps are deliberately hidden from the old X
    /// shortcut while still passing untouched to the game's mapper.
    pub fn policy_buttons(self, physical: u32) -> u32 {
        if self == Self::Default {
            return physical;
        }
        remap_buttons(
            physical,
            MAPPER_B | MAPPER_X | MAPPER_L | MAPPER_R | MAPPER_ZL | MAPPER_ZR,
            &[
                (MAPPER_B | MAPPER_L, MAPPER_B),
                (MAPPER_X, MAPPER_R),
                (MAPPER_ZL, MAPPER_ZR),
            ],
        )
    }

    /// One-to-one ownership conversion for physical custom binding sources.
    /// Unlike policy_buttons this retains jump buttons hidden from old helpers.
    pub fn binding_ownership(self, physical: u32) -> u32 {
        if self == Self::Default {
            return physical;
        }
        remap_buttons(
            physical,
            MAPPER_X | MAPPER_R | MAPPER_L | MAPPER_ZL | MAPPER_ZR,
            &[
                (MAPPER_X, MAPPER_R),
                (MAPPER_R, MAPPER_X),
                (MAPPER_L, MAPPER_B),
                (MAPPER_ZL, MAPPER_ZR),
                (MAPPER_ZR, MAPPER_ZL),
            ],
        )
    }

    /// Manual intent includes jump buttons hidden from shortcut policy.
    pub fn takeover_buttons(self, physical: u32) -> u32 {
        let buttons = self.policy_buttons(physical);
        if self == Self::Default {
            return buttons;
        }
        buttons
            | bits_if(physical & MAPPER_R != 0, MAPPER_X)
            | bits_if(physical & MAPPER_ZR != 0, MAPPER_Y)
    }

    /// Full takeovers suppress every raw gameplay button, including buttons
    /// unused by the simulated layout that may still map to shield/jump in-game.
    pub fn physical_owned_buttons(self, canonical: u32) -> u32 {
        self.physical_buttons(canonical) | bits_if(fully_owned(canonical), GAMEPLAY_BUTTONS)
    }

    /// Convert canonical assist buttons back to this layout's physical buttons.
    pub fn physical_buttons(self, canonical: u32) -> u32 {
        if self == Self::Default {
            return canonical;
        }
        remap_buttons(
            canonical,
            MAPPER_B | MAPPER_X | MAPPER_R | MAPPER_ZL | MAPPER_ZR,
            &[
                (MAPPER_B, MAPPER_L),
                (MAPPER_X, MAPPER_R),
                (MAPPER_ZL, MAPPER_ZR),
                (MAPPER_R, MAPPER_X),
                (MAPPER_ZR, MAPPER_ZL),
            ],
        )
    }
}

/// Mapped action bits, distinct from the physical MAPPER_* button positions.
/// Pinned HDR dynamic/src/ext.rs Buttons: Jump=0x4, JumpMini=0x40.
/// Annotate an existing mapped jump only when its owner requested a short hop;
/// never manufacture a jump, attack, or shield input.
pub fn mapped_short_hop(buttons: u32, requested: bool) -> u32 {
    if requested && buttons & MAPPED_JUMP != 0 {
        buttons | MAPPED_JUMP_MINI
    } else {
        buttons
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

// Conversion is per button, not a cast: the two bitfields use different orders.
// Unsupported request bits naturally produce no native bits.
/// Returns the `mapper_buttons` result.
/// Gets the mapper buttons result.
pub fn mapper_buttons(hid: u64) -> u32 {
    (u32::from(hid & HID_A != 0) * MAPPER_A)
        | (u32::from(hid & HID_B != 0) * MAPPER_B)
        | (u32::from(hid & HID_X != 0) * MAPPER_X)
        | (u32::from(hid & HID_Y != 0) * MAPPER_Y)
        | (u32::from(hid & HID_L != 0) * MAPPER_L)
        | (u32::from(hid & HID_R != 0) * MAPPER_R)
        | (u32::from(hid & HID_ZL != 0) * MAPPER_ZL)
        | (u32::from(hid & HID_ZR != 0) * MAPPER_ZR)
}

/// Converts read-only HID menu samples without expanding gameplay tape ownership.
pub fn menu_mapper_buttons(hid: u64) -> u32 {
    mapper_buttons(hid)
        | bits_if(hid & (1 << 4) != 0, 1 << 16)
        | bits_if(hid & (1 << 5) != 0, 1 << 17)
        | bits_if(hid & crate::live_input::HID_PLUS != 0, MAPPER_PLUS)
        | bits_if(hid & crate::live_input::HID_MINUS != 0, MAPPER_MINUS)
        | bits_if(hid & (1 << 12) != 0, MAPPER_DPAD_LEFT)
        | bits_if(hid & (1 << 13) != 0, MAPPER_DPAD_UP)
        | bits_if(hid & (1 << 14) != 0, MAPPER_DPAD_RIGHT)
        | bits_if(hid & (1 << 15) != 0, MAPPER_DPAD_DOWN)
}

/// Preserve an explicitly requested A input after native mapper/history
/// filtering. Pinned HDR dynamic/src/ext.rs Buttons: Attack=1, AttackRaw=0x200.
/// This is a held input word, not command flags or repeated trigger edges.
/// No ownership/input request means the original mapper output is untouched.
pub fn mapped_attack_hold(buttons: u32, requested: bool) -> u32 {
    if requested {
        buttons | MAPPED_ATTACK_HOLD_BITS
    } else {
        buttons
    }
}

/// Spacing owns attacks but deliberately preserves the player's mapped jump.
/// C-stick attacks retain their direction source independently of retreat drift.
pub fn mapped_spacing_attack(buttons: u32, attack: bool, cstick: bool) -> u32 {
    let clean = buttons & !(MAPPED_ATTACK_HOLD_BITS | MAPPED_CSTICK_BUTTON
        | MAPPED_SPECIAL | MAPPED_GUARD | MAPPED_GUARD_HOLD | MAPPED_CATCH);
    mapped_attack_hold(clean, attack) | bits_if(attack && cstick, MAPPED_CSTICK_BUTTON)
}

/// Final spacing packet, applied after movement caps and native mapping.
/// Preserve the selected C-stick independently of walking and native flick filtering.
/// `left` and `right` must be the selected spacing packet, not physical axes.
pub fn mapped_spacing_input(
    buttons: u32,
    attack: bool,
    left: [f32; 2],
    right: [f32; 2],
) -> (u32, [f32; 2], [f32; 2]) {
    // Do not turn a physical jump into the engine's jump+attack short-hop macro.
    let attack = attack && buttons & MAPPED_JUMP == 0;
    let cstick = attack && right.iter().all(|v| v.is_finite())
        && right.iter().any(|v| v.abs() > 0.5);
    (mapped_spacing_attack(buttons, attack, cstick), left,
        if cstick { right } else { [0.; 2] })
}

/// Clear stale shield history only after the caller verifies no guard request remains.
pub fn mapped_guard_release(buttons: u32) -> u32 {
    buttons & !(MAPPED_GUARD | MAPPED_GUARD_HOLD)
}

/// Final literal controller actions, after raw-source/history filtering. The
/// caller supplies only selected, owned buttons still present in its raw packet.
/// These are held input bits; no command flags, move/state writes or new edges.
pub fn mapped_literal_buttons(buttons: u32, requested: u32) -> u32 {
    let mut mapped = buttons;
    // A fully owned packet must not inherit unrelated native mapped actions
    // from a held physical button or the mapper's preceding history.
    if requested & MAPPER_A == 0 {
        mapped &= !MAPPED_ATTACK_HOLD_BITS;
    }
    if requested & MAPPER_B == 0 {
        mapped &= !MAPPED_SPECIAL;
    }
    // Fully owned neutral/attack frames release the preceding shield too.
    // Otherwise mapper hold history can outlive the raw ZR release and prevent
    // the next authored move from leaving shield.
    if requested & SEQUENCE_GUARD_INPUTS == 0 {
        mapped &= !(MAPPED_GUARD | MAPPED_GUARD_HOLD);
    }
    // A grounded sequence Grab needs the native Catch+Guard combination. Catch
    // alone can be left as a post-map bit and the game will continue into jab;
    // shield-grab sequences already carry Guard through their ZR request.
    let catch =
        requested & MAPPER_R != 0 || requested & (MAPPER_A | MAPPER_ZR) == (MAPPER_A | MAPPER_ZR);
    if !catch {
        mapped &= !MAPPED_CATCH;
    }
    mapped_attack_hold(mapped, requested & MAPPER_A != 0)
        | bits_if(requested & MAPPER_B != 0, MAPPED_SPECIAL)
        | bits_if(requested & MAPPER_R != 0, MAPPED_CATCH | MAPPED_GUARD)
        | bits_if(requested & MAPPER_ZR != 0, MAPPED_GUARD)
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
    pub up_special: Option<(u32, crate::shared::controller::action_owner::Owner)>,
}

impl ReceiptRequirements {
    /// Raw delivery only stages receipts; mapped output still confirms native input.
    pub fn with_raw_delivery(self, grab: bool, special: bool) -> Self {
        Self {
            reflect: self.reflect && special,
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

impl ProposalMetadata {
    pub fn cancel_right_stick(
        self,
        owner: Option<crate::shared::controller::action_owner::Owner>,
        output: crate::shared::observations::gameplay::ControllerOutput,
        situation: i32,
        fresh: bool,
    ) -> Option<[f32; 2]> {
        use crate::shared::controller::action_owner::Owner;
        if owner == Some(Owner::Spacing) && output.owned & MAPPER_A == 0 {
            return None;
        }
        if situation == crate::fighters::native_states::situation::GROUND
            && output.requested & MAPPER_R != 0
            || fresh && owner == Some(Owner::Counter)
        {
            return Some([0.; 2]);
        }
        let current = fresh
            && match owner {
                Some(Owner::RollRead | Owner::OptionRead) => output.owned != 0,
                Some(Owner::OutOfShield) => self.right_stick_active,
                Some(Owner::Ledge | Owner::Spacing | Owner::Defense) => true,
                _ => false,
            };
        if current { self.right_stick } else { None }
    }
}

#[derive(Clone, Copy, Default)]
pub struct MapperOutputAdjustments {
    pub left_stick: Option<[f32; 2]>,
    pub right_stick: Option<[f32; 2]>,
    pub automatic_request: Option<u32>,
    pub short_hop: bool,
    pub attack_hold: bool,
    pub literal_request: Option<u32>,
    pub spacing_attack: Option<(bool, [f32; 2], [f32; 2])>,
    pub release_guard: bool,
    pub tech_output: Option<crate::shared::survival::tech_input::TechOutput>,
}

impl MapperOutputAdjustments {
    /// Composes corrections to already-mapped controller input. Order matters:
    /// literal ownership filters history before tech/spacing, and guard release is last.
    pub fn apply(
        &self,
        mut buttons: u32,
        mut left: [i8; 2],
        mut right: [i8; 2],
    ) -> (u32, [i8; 2], [i8; 2]) {
        if let Some(stick) = self.left_stick {
            left = stick.map(mapped_stick_axis);
        }
        if let Some(stick) = self.right_stick {
            buttons = mapped_sequence_cstick(buttons, stick);
            right = stick.map(mapped_stick_axis);
        }
        if let Some(requested) = self.automatic_request {
            buttons = mapped_automatic_actions(buttons, requested);
        }
        buttons = mapped_short_hop(buttons, self.short_hop);
        buttons = mapped_attack_hold(buttons, self.attack_hold);
        if let Some(requested) = self.literal_request {
            buttons = mapped_literal_buttons(buttons, requested);
        }
        if let Some(tech) = self.tech_output {
            buttons = crate::shared::survival::tech_input::mapped_guard(buttons, tech);
        }
        if let Some((attack, selected_left, selected_right)) = self.spacing_attack {
            let packet = mapped_spacing_input(buttons, attack, selected_left, selected_right);
            buttons = packet.0;
            left = packet.1.map(mapped_stick_axis);
            right = packet.2.map(mapped_stick_axis);
        }
        if self.release_guard {
            buttons = mapped_guard_release(buttons);
        }
        (buttons, left, right)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
// All four words describe one view of the same input. `pressed` is an edge
// (off -> on), whereas `held` stays on for as long as a button remains pressed.
/// Runtime Smash data carried by `ButtonTrace`.
pub struct ButtonTrace {
    /// Runtime held value used by ButtonTrace..
    pub held: u32,
    /// Runtime previous value used by ButtonTrace..
    pub previous: u32,
    /// Runtime pressed value used by ButtonTrace..
    pub pressed: u32,
    /// Runtime released value used by ButtonTrace..
    pub released: u32,
}

/// Changes only assist-owned bits and their edge history. The caller supplies
/// a fresh physical trace each mapping call and restores it after mapping.
#[derive(Default)]
pub struct MapperButtonOverlay {
    /// Runtime last output value used by MapperButtonOverlay..
    last_output: Option<u32>,
    /// Runtime last affected value used by MapperButtonOverlay..
    last_affected: u32,
}
impl MapperButtonOverlay {
    /// A newly started reaction owns its first horizontal flick independently
    /// of the human's earlier held direction. Re-arm only those requested bits;
    /// preserve the remaining history, including guard release and safety.
    pub fn rearm_requested(&mut self, mask: u32, previous: u32) {
        if mask != 0 {
            self.last_output = Some(self.last_output.unwrap_or(previous) & !mask);
        }
    }
    /// Restores the state to its initial configuration.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    // `human` must come from the freshly read physical structure, not our last
    // returned trace. The native hook saves/restores that structure around the
    // original mapping call; this helper only returns an ordinary Rust value.
    /// Applies the supplied configuration or action.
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
        let previous =
            (human.previous & !affected) | (self.last_output.unwrap_or(human.previous) & affected);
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
    let first = read_native_pointer(control, CONTROL_MODULE_INPUT_CONTEXT_POINTER_OFFSET_BYTES)?;
    let second = read_native_pointer(first, INPUT_CONTEXT_CONTROLLER_RECORD_POINTER_OFFSET_BYTES)?;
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
/// Determines whether the `native_pointer_address` condition holds.
/// Checks whether native pointer address.
fn native_pointer_address(pointer: *const u8) -> bool {
    let address = pointer as usize;
    address >= MINIMUM_NATIVE_POINTER_ADDRESS
        && address.is_multiple_of(std::mem::align_of::<usize>())
}

// Compiled only by cargo test on the host; these assertions are not live
// Switch logging or gameplay callbacks. Add regressions here for new behavior.
#[cfg(test)]
#[path = "../../../tests/unit/native_input.rs"]
mod tests;
