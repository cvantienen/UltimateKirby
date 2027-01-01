//! Fighter identities and read-only reference facts. Ledge options and input
//! schedules exist only in the startup-loaded fighter catalog.
pub mod presets {
    //! Startup-frozen file menu: labels and references to validated input timelines.
    //! No compiled fighter choices, response functions or move timing defaults.

    named_enum! {
        /// Stable catalog order: manual ledge and button slots, then event-driven recipes.
        pub enum PresetSlot {
            Neutral => "neutral" => "Neutral",
            Jump => "jump" => "Jump",
            Roll => "roll" => "Roll",
            Attack => "attack" => "Attack",
            Drop => "drop" => "Drop",
            X => "x" => "X button",
            Y => "y" => "Y button",
            DpadUp => "dpad_up" => "D-pad Up",
            DpadDown => "dpad_down" => "D-pad Down",
            DpadLeft => "dpad_left" => "D-pad Left",
            DpadRight => "dpad_right" => "D-pad Right",
            L3 => "l3" => "L3 button",
            R3 => "r3" => "R3 button",
            AutoReact => "auto_react" => "Auto React",
        }
    }
    impl PresetSlot {
        pub const COUNT: usize = Self::ALL.len();
        /// Only manual recipes have quick-menu rows or physical bindings.
        pub const MANUAL: [Self; Self::AutoReact as usize] = *Self::ALL.first_chunk().unwrap();
        pub const BUTTONS: [Self; Self::MANUAL.len() - Self::X as usize] = *Self::MANUAL.last_chunk().unwrap();

        /// Returns the button associated with the binding.
        pub fn button(self) -> u32 {
            use crate::shared::native_input::*;
            match self {
                Self::X => MAPPER_X,
                Self::Y => MAPPER_Y,
                Self::DpadUp => MAPPER_DPAD_UP,
                Self::DpadDown => MAPPER_DPAD_DOWN,
                Self::DpadLeft => MAPPER_DPAD_LEFT,
                Self::DpadRight => MAPPER_DPAD_RIGHT,
                Self::L3 => MAPPER_L3,
                Self::R3 => MAPPER_R3,
                _ => 0,
            }
        }
        /// Whether this slot is bound to a physical controller button.
        pub fn is_button(self) -> bool {
            self as usize >= Self::X as usize && self != Self::AutoReact
        }
        /// Default choice after any saved recipes.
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
        /// Saving a shortcut does not assign it. Ledge lists still start on their first recipe.
        pub fn selected_index(self, saved: usize, selected: Option<usize>, first: Option<usize>) -> usize {
            selected.or(first.filter(|_| !self.is_button())).unwrap_or_else(|| self.default_index(saved))
        }
        /// Custom recipe offset within a button slot's template choices.
        pub const BUTTON_CUSTOM_OFFSET: usize = 1;
        /// Universal B-reverse offset within a button slot's template choices.
        pub const B_REVERSE_OFFSET: usize = Self::BUTTON_CUSTOM_OFFSET + 1;
        /// Custom recipe offset within a ledge slot's template choices.
        pub const CUSTOM_OFFSET: usize = 0;
        pub(crate) fn custom_offset(self) -> usize {
            if self.is_button() { Self::BUTTON_CUSTOM_OFFSET } else { Self::CUSTOM_OFFSET }
        }
        /// Returns the maximum number of choices supported by the slot.
        pub fn max_choices(self) -> usize {
            32
        }
        /// Returns the stored recipe templates.
        pub fn templates(self) -> usize {
            if self == Self::AutoReact {
                0
            } else if self.is_button() {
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
            Self { selected: 0, options }
        }
    }
    /// Manual recipes and event-driven Auto React rules loaded for the menu.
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
        pub const EMPTY: Self = Self { lists: [SavedList::new(&[]); PresetSlot::COUNT], templates: &[] };
        /// Returns the available entries in the requested list.
        pub fn list(&self, slot: PresetSlot) -> &SavedList {
            &self.lists[slot as usize]
        }
    }
}

// Keep the historical per-fighter module paths while sharing their construction.
macro_rules! fighter_profiles {
    ($( $module:ident: $kind:ident, $name:literal ; )*) => {
        $(
            pub mod $module {
                pub const FIGHTER_KIND: i32 = crate::fighters::fighter_kinds::$kind;

                /// Returns the profile associated with the fighter identity.
                pub fn profile() -> super::FighterProfile {
                    let kind = FIGHTER_KIND;
                    super::FighterProfile {
                        name: $name,
                        fighter_kind: kind,
                        grab: super::FighterGrabData::from_kind(kind),
                        menu_options: super::presets::MenuPresets::EMPTY,
                    }
                }
            }
        )*
        /// Save paths only need the registered key, not a fully built roster.
        pub const fn profile_name(kind: i32) -> Option<&'static str> {
            match kind {
                $(crate::fighters::fighter_kinds::$kind => Some($name),)*
                _ => None,
            }
        }
        pub const PROFILE_NAMES: &[&str] = &[$($name),*];

        pub(crate) fn profile_kind(name: &str) -> Option<i32> {
            match name {
                $($name => Some(crate::fighters::fighter_kinds::$kind),)*
                _ => None,
            }
        }
        /// Roster profile builders indexed by native fighter identity.
        const BUILDERS: &[fn() -> FighterProfile] = &[$($module::profile),*];
    };
}

include!(concat!(env!("OUT_DIR"), "/fighter_profiles.rs"));

use crate::config::settings::AssistSettings;
use crate::fighters::fighter_data;
use std::collections::BTreeMap;

/// Startup and active-frame reference data for standing, dash, and pivot grabs.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GrabTiming {
    /// Zero means the canonical source has no simple numeric reach.
    pub standing_range: f32,
    /// Standing-grab startup in frames.
    pub standing_startup: u8,
    /// Dash-grab startup in frames.
    pub dash_startup: u8,
    /// Pivot-grab startup in frames.
    pub pivot_startup: u8,
    /// Total startup for a grab immediately after shieldstun.
    pub shield_startup: u8,
    /// Number of active frames for the standing grab.
    pub standing_active_frames: u8,
}

/// Grab timing and reach values derived from a fighter's canonical data.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FighterGrabData {
    /// Frame timing shared by this fighter's grab observations.
    pub grab: GrabTiming,
}
impl FighterGrabData {
    /// A held shield without a block uses ordinary standing startup.
    /// The post-shieldstun stat already includes the extra startup frames.
    pub fn grab_startup(self, after_block: bool) -> Option<f32> {
        let frames = if after_block { self.grab.shield_startup } else { self.grab.standing_startup };
        (1..=120).contains(&frames).then_some(f32::from(frames))
    }

    /// Resolve simple grab facts from this fighter's canonical data row.
    pub fn from_kind(kind: i32) -> Self {
        let grab = |status| fighter_data::ordinary_grab(kind, status);
        let standing = grab(crate::fighters::native_states::CATCH);
        let shield = fighter_data::fighter(kind)
            .and_then(|fighter| fighter.stat("outofshield.grabpostshieldstun"))
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|frame| (1..=120).contains(frame));
        Self {
            grab: GrabTiming {
                standing_range: standing.and_then(|facts| facts.reach).unwrap_or(0.0),
                standing_startup: standing.map_or(0, |facts| facts.first),
                dash_startup: grab(crate::fighters::native_states::CATCH_DASH).map_or(0, |facts| facts.first),
                pivot_startup: grab(crate::fighters::native_states::CATCH_TURN)
                    .map_or(0, |facts| facts.first),
                shield_startup: shield.unwrap_or(0),
                standing_active_frames: standing.map_or(0, |facts| facts.last - facts.first + 1),
            },
        }
    }
}
/// Read-only identity, grab data, and menu choices for one fighter.
#[derive(Clone, Debug)]
pub struct FighterProfile {
    /// Roster display name.
    pub name: &'static str,
    /// Native fighter-kind ID.
    pub fighter_kind: i32,
    /// Validated grab timing and reach data.
    pub grab: FighterGrabData,
    /// Startup-loaded menu sequences for this fighter.
    pub menu_options: presets::MenuPresets,
}
impl FighterProfile {
    /// Full-roster facts are available regardless of this fighter's match role.
    pub fn fighter_data(&self) -> Option<&'static fighter_data::FighterData> {
        fighter_data::fighter(self.fighter_kind)
    }
    /// Applies this fighter's identity and read-only grab data.
    pub fn apply(&self, mut settings: AssistSettings) -> AssistSettings {
        settings.fighter_kind = self.fighter_kind;
        // Identity/reference facts do not supply a ledge option fallback.
        // A startup-empty list may acquire a live menu recipe later. Keep the
        // tool available for known fighters; missing selected timelines still
        // produce no response and never fall back to compiled moves.
        settings.enabled &= profile_name(self.fighter_kind).is_some();
        settings.fighter = self.grab;
        // A fighter profile never enables a globally disabled ledge tool.
        settings
    }
}

/// Roster-wide lookup table of validated fighter profiles.
#[derive(Clone, Debug)]
pub struct FighterProfiles {
    /// Profiles keyed by native fighter-kind ID.
    profiles: BTreeMap<i32, FighterProfile>,
}
impl Default for FighterProfiles {
    /// Builds the validated roster profile lookup by native fighter kind.
    fn default() -> Self {
        // Keep the constructor table in read-only storage and build one profile
        // at a time. A [FighterProfile; 77] temporary exceeded the native 64 KiB
        // loader stack once per-fighter menu lists grew to include D-pad slots.
        let mut profiles = BTreeMap::new();
        for build in BUILDERS {
            let profile = build();
            profiles.insert(profile.fighter_kind, profile);
        }
        Self { profiles }
    }
}

impl FighterProfiles {
    /// Share inert Training templates without expanding fighter-specific menus.
    /// Runtime uses owned selected-fighter records instead of leaking all tapes.
    pub fn add_sequence_templates(&mut self, templates: &[crate::sequence_config::Template]) {
        if templates.is_empty() {
            return;
        }
        let templates: &'static [crate::sequence_config::Template] =
            Box::leak(templates.to_vec().into_boxed_slice());
        for profile in self.profiles.values_mut() {
            profile.menu_options.templates = templates;
        }
    }
    /// Startup only. Freeze the file-authored menus into process-lifetime
    /// storage so all existing borrowed catalog consumers stay allocation-free.
    /// The file/section/list caps bound this retained memory. Never call per frame.
    pub fn add_sequence_choices(&mut self, catalog: &crate::sequence_config::Catalog) -> Result<(), String> {
        catalog.validate(self)?;
        // One shared startup allocation, never duplicated per fighter or frame.
        let templates: &'static [crate::sequence_config::Template] =
            Box::leak(catalog.templates.clone().into_boxed_slice());
        for profile in self.profiles.values_mut() {
            profile.menu_options.templates = templates;
            for slot in presets::PresetSlot::ALL {
                let entries = catalog.entries().iter().filter(|e| {
                    e.fighter_kind == profile.fighter_kind && e.slot == slot && e.sequence.mode.is_none()
                });
                let list = &mut profile.menu_options.lists[slot as usize];
                let mut options = Vec::new();
                let mut selected = None;
                let mut first_regular = None;
                for entry in entries {
                    let id = Box::leak(entry.choice.clone().into_boxed_str());
                    let name = Box::leak(
                        entry.name.clone().unwrap_or_else(|| entry.choice.replace('_', " ")).into_boxed_str(),
                    );
                    if slot != presets::PresetSlot::AutoReact {
                        first_regular.get_or_insert(options.len());
                        if entry.default {
                            selected = Some(options.len());
                        }
                    }
                    let sequence = Box::leak(Box::new(entry.sequence));
                    options.push(presets::SavedChoice::file(id, name, sequence));
                }
                list.selected = slot.selected_index(options.len(), selected, first_regular);
                list.options = Box::leak(options.into_boxed_slice());
            }
        }
        self.validate()
    }
    /// Check programmer-supplied catalog edits once before installing hooks.
    pub fn validate(&self) -> Result<(), String> {
        if self.profiles.len() != BUILDERS.len() {
            return Err(format!("expected {} fighter profiles, found {}", BUILDERS.len(), self.profiles.len()));
        }
        for (&kind, profile) in &self.profiles {
            if profile.fighter_kind != kind || profile_name(kind) != Some(profile.name)
                || profile.fighter_data().is_none_or(|data| data.kind != kind)
            {
                return Err(format!("missing/mismatched fighter reference {}", profile.name));
            }
            let data = profile.grab;
            if data.grab.standing_range != 0.0
                && (!data.grab.standing_range.is_finite()
                    || !(1.0..=60.0).contains(&data.grab.standing_range))
                || [
                    data.grab.standing_startup,
                    data.grab.dash_startup,
                    data.grab.pivot_startup,
                    data.grab.shield_startup,
                    data.grab.standing_active_frames,
                ]
                .iter()
                .any(|frame| *frame != 0 && !(1..=120).contains(frame))
            {
                return Err(format!("invalid fighter grab data {}", profile.name));
            }
            for slot in presets::PresetSlot::ALL {
                let list = profile.menu_options.list(slot);
                // Button lists append the supported templates after file entries.
                // Without an explicit default, the first regular recipe wins.
                let selected_is_valid = list.selected < list.options.len()
                    || slot.is_button() && list.selected < list.options.len() + slot.templates()
                    || list.selected == list.options.len()
                        && (slot.is_button() || slot == presets::PresetSlot::AutoReact || list.options.is_empty());
                if list.options.len() > slot.max_choices()
                    || list.options.iter().any(|c| c.sequence.reaction.active() != (slot == presets::PresetSlot::AutoReact))
                    || !selected_is_valid
                {
                    return Err(format!("invalid file response list {} / {slot:?}", profile.name));
                }
                let mut ids = std::collections::BTreeSet::new();
                for choice in list.options {
                    if choice.id.is_empty()
                        || choice.name.is_empty()
                        || choice.name.contains('\0')
                        || !ids.insert(choice.id)
                    {
                        return Err(format!("invalid file response entry {} / {}", profile.name, choice.id));
                    }
                }
            }
        }
        Ok(())
    }

    /// Returns the profile associated with the fighter identity.
    pub fn all_profiles(&self) -> impl Iterator<Item = &FighterProfile> {
        self.profiles.values()
    }

    pub fn profile(&self, fighter_kind: i32) -> Option<&FighterProfile> {
        // Native playable kinds are 0..FIGHTER_KIND_TERM (0x5e), exclusive.
        // Missing/invalid identities are inert; never substitute another fighter's
        // option catalog.
        if !(0..crate::fighters::fighter_kinds::PLAYABLE_KIND_COUNT).contains(&fighter_kind) {
            return None;
        }
        self.profiles.get(&fighter_kind)
    }

    /// Use only the requested fighter identity and its loaded file catalog.
    /// None still covers startup before a valid fighter is observed.
    pub fn settings_for_fighter(
        &self,
        fighter_kind: Option<i32>,
        mut base: AssistSettings,
    ) -> AssistSettings {
        // A fallback may receive a previously resolved live snapshot. Selected
        // tapes belong to that identity, never the incoming one.
        if fighter_kind != Some(base.fighter_kind) {
            base.sequence_overrides.fill(None);
        }
        match fighter_kind.and_then(|kind| self.profile(kind)) {
            Some(profile) => profile.apply(base),
            None => AssistSettings {
                enabled: false,
                sequence_overrides: [None; crate::fighters::fighter_profiles::presets::PresetSlot::COUNT],
                ..base
            },
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/fighter_profiles.rs"]
mod tests;
