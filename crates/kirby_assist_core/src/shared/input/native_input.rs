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

pub use game_reader_api::input::*;

// Save order and picker labels must agree.
macro_rules! recipe_buttons {
    ($($button:ident: $token:literal, $label:literal;)+) => {
        const RECIPE_BUTTONS: u32 = 0 $(| $button)+;
        pub(crate) const BUTTON_TOKENS: &[(u32, &str)] = &[$(($button, $token)),+];
        pub(crate) const INPUT_BUTTONS: &[(u32, &str)] = &[$(($button, $label)),+];
    };
}
recipe_buttons! {
    MAPPER_A: "a", "A";
    MAPPER_B: "b", "B";
    MAPPER_X: "x", "X";
    MAPPER_Y: "y", "Y";
    MAPPER_L: "l", "L";
    MAPPER_R: "r", "R";
    MAPPER_ZL: "zl", "ZL";
    MAPPER_ZR: "zr", "ZR";
}
/// Physical gameplay buttons shared by authored sequences and live controls.
pub const SEQUENCE_JUMP_BUTTONS: u32 = MAPPER_X | MAPPER_ZL;
pub const SEQUENCE_GRAB_BUTTONS: u32 = MAPPER_R | MAPPER_Y;
pub const SEQUENCE_GUARD_BUTTONS: u32 = MAPPER_ZR;
/// Native Grab also produces Guard and Attack.
pub const SEQUENCE_GUARD_INPUTS: u32 = SEQUENCE_GUARD_BUTTONS | SEQUENCE_GRAB_BUTTONS;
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

// Compiled only by cargo test on the host; these assertions are not live
// Switch logging or gameplay callbacks. Add regressions here for new behavior.
#[cfg(test)]
#[path = "../../../tests/unit/native_input.rs"]
mod tests;
