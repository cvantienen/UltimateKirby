//! Startup-frozen file menu: labels and references to validated input timelines.
//! No compiled fighter choices, response functions or move timing defaults.

/// Menu slot that selects a ledge response or binds a physical controller button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetSlot {
    /// Neutral get-up response slot.
    Neutral,
    /// Ledge-jump response slot.
    Jump,
    /// Ledge-roll response slot.
    Roll,
    /// Ledge-attack response slot.
    Attack,
    /// Ledge-drop response slot.
    Drop,
    /// Sequence bound to the X button.
    X,
    /// Sequence bound to the Y button.
    Y,
    /// Sequence bound to D-pad up.
    DpadUp,
    /// Sequence bound to D-pad down.
    DpadDown,
    /// Sequence bound to D-pad left.
    DpadLeft,
    /// Sequence bound to D-pad right.
    DpadRight,
    /// Sequence bound to the left-stick click.
    L3,
    /// Sequence bound to the right-stick click.
    R3,
}
impl PresetSlot {
    /// Number of ledge-response and controller-binding preset slots.
    pub const COUNT: usize = 13;
    /// Every preset slot in stable menu order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Neutral,
        Self::Jump,
        Self::Roll,
        Self::Attack,
        Self::Drop,
        Self::X,
        Self::Y,
        Self::DpadUp,
        Self::DpadDown,
        Self::DpadLeft,
        Self::DpadRight,
        Self::L3,
        Self::R3,
    ];
    /// Preset slots backed by physical controller buttons.
    pub const BUTTONS: [Self; 8] = [
        Self::X,
        Self::Y,
        Self::DpadUp,
        Self::DpadDown,
        Self::DpadLeft,
        Self::DpadRight,
        Self::L3,
        Self::R3,
    ];
    /// Returns the button associated with the binding.
    pub fn button(self) -> u32 {
        use crate::manual_controls::*;
        use crate::shared::native_input::*;
        match self {
            Self::X => MAPPER_X,
            Self::Y => MAPPER_Y,
            Self::DpadUp => DPAD_UP,
            Self::DpadDown => crate::policies::ledge_trap::DPAD_DOWN,
            Self::DpadLeft => DPAD_LEFT,
            Self::DpadRight => DPAD_RIGHT,
            Self::L3 => 1 << 16,
            Self::R3 => 1 << 17,
            _ => 0,
        }
    }
    /// Whether this slot is bound to a physical controller button.
    pub fn is_button(self) -> bool {
        self as usize >= Self::X as usize
    }
    /// Builds the default the index.
    pub fn default_index(self, saved: usize) -> usize {
        saved
            + if self.is_button() {
                crate::config::button_bindings::Builtin::default_for(self)
                    .visible_template_offset()
                    .unwrap()
            } else {
                Self::CUSTOM_OFFSET
            }
    }
    /// Custom recipe offset within a button slot's template choices.
    pub const BUTTON_CUSTOM_OFFSET: usize = 1;
    /// Universal B-reverse offset within a button slot's template choices.
    pub const B_REVERSE_OFFSET: usize = Self::BUTTON_CUSTOM_OFFSET + 1;
    /// Custom recipe offset within a ledge slot's template choices.
    pub const CUSTOM_OFFSET: usize = 0;
    /// Returns the maximum number of choices supported by the slot.
    pub fn max_choices(self) -> usize {
        32
    }
    /// Returns the stored recipe templates.
    pub fn templates(self) -> usize {
        if self.is_button() {
            crate::config::button_bindings::Builtin::MENU.len() + 2
        } else {
            1
        }
    }
}
/// A file-authored menu choice. There are no executable fighter handlers here.
#[derive(Clone, Copy, Debug)]
pub struct SavedChoice {
    /// Stable file identifier for the menu choice.
    pub id: &'static str,
    /// Player-facing name of the sequence choice.
    pub name: &'static str,
    /// Validated controller-input sequence selected by this choice.
    pub sequence: &'static crate::sequence_config::Sequence,
}
impl SavedChoice {
    /// Returns the file-authored value for the requested entry.
    pub(crate) fn file(
        id: &'static str,
        name: &'static str,
        sequence: &'static crate::sequence_config::Sequence,
    ) -> Self {
        Self { id, name, sequence }
    }
}
/// Saved selection and available choices for one preset slot.
#[derive(Clone, Copy, Debug)]
pub struct SavedList {
    /// Saved index of the currently selected choice.
    pub selected: usize,
    /// File-authored choices available in this menu slot.
    pub options: &'static [SavedChoice],
}
impl SavedList {
    /// Creates a saved list using the supplied file-authored choices.
    pub const fn new(options: &'static [SavedChoice]) -> Self {
        Self {
            selected: 0,
            options,
        }
    }
}
/// All ledge-response and controller-binding choices loaded for the menu.
#[derive(Clone, Copy, Debug)]
pub struct MenuPresets {
    /// One saved choice list for every preset slot.
    pub lists: [SavedList; PresetSlot::COUNT],
    /// Validated reusable input templates loaded with the sequences.
    pub templates: &'static [crate::sequence_config::Template],
}
// Empty until startup loads the sole text catalog.
impl Default for MenuPresets {
    /// Uses no file-authored sequences until the startup catalog is loaded.
    fn default() -> Self {
        Self::EMPTY
    }
}
impl MenuPresets {
    /// Preset collection used when no file-authored choices are available.
    pub const EMPTY: Self = Self {
        lists: [SavedList::new(&[]); PresetSlot::COUNT],
        templates: &[],
    };
    /// Returns the available entries in the requested list.
    pub fn list(&self, slot: PresetSlot) -> &SavedList {
        &self.lists[slot as usize]
    }
}
