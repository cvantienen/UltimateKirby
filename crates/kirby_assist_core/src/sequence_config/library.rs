//! Compact dormant recipe definitions. Only the selected fighter is expanded
//! into owned live menus; no per-fighter static timeline allocations are leaked.
use super::{Action, Catalog, Entry, Sequence, Template};
use crate::config::button_bindings::Builtin;
use crate::config::button_bindings::ModeBinding;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::fighters::fighter_tuning::Tuning;
use crate::policies::reaction_rules::Rule;
use std::collections::BTreeMap;

/// Runtime Smash data carried by `PackedSequence`.
#[derive(Debug)]
struct PackedSequence {
    actions: Box<[Action]>,
    start_delay: u16,
    timeout: u16,
    spatial_timeout: u16,
    mode: Option<ModeBinding>,
    builtin: Option<Builtin>,
    while_held: bool,
    ground_only: bool,
    auto_tilt: Option<crate::policies::posture::TiltSettings>,
    reaction: Rule,
}
impl PackedSequence {
    /// Encodes the value into its compact packed representation.
    fn pack(sequence: Sequence) -> Self {
        Self {
            actions: sequence.actions().into(),
            start_delay: sequence.start_delay,
            timeout: sequence.timeout,
            spatial_timeout: sequence.spatial_timeout,
            mode: sequence.mode,
            builtin: sequence.builtin,
            while_held: sequence.while_held,
            ground_only: sequence.ground_only,
            auto_tilt: sequence.auto_tilt,
            reaction: sequence.reaction,
        }
    }
    /// Expands the compact representation into its component values.
    fn expand(&self) -> Sequence {
        let mut sequence = Sequence {
            len: self.actions.len() as u8,
            start_delay: self.start_delay,
            timeout: self.timeout,
            spatial_timeout: self.spatial_timeout,
            mode: self.mode,
            builtin: self.builtin,
            while_held: self.while_held,
            ground_only: self.ground_only,
            auto_tilt: self.auto_tilt,
            reaction: self.reaction,
            ..Sequence::default()
        };
        sequence.actions[..self.actions.len()].copy_from_slice(&self.actions);
        sequence
    }
}
/// Runtime Smash data carried by `PackedEntry`.
#[derive(Debug)]
struct PackedEntry {
    slot: PresetSlot,
    choice: String,
    /// player-facing move/fighter name.
    name: Option<String>,
    default: bool,
    explicit_start: bool,
    sequence: PackedSequence,
}
/// Runtime Smash data carried by `Fighter`.
#[derive(Debug, Default)]
struct Fighter {
    /// player-facing move/fighter name.
    name: String,
    entries: Vec<PackedEntry>,
}
/// Parsed once at startup/on the explicit save worker. Dormant fighters retain
/// only their actual action payloads, not MAX_ACTIONS-sized live tapes/menus.
/// Lookup is indexed by native fighter identity; it never falls back to Kirby.
#[derive(Debug, Default)]
pub struct SequenceLibrary {
    fighters: BTreeMap<i32, Fighter>,
    entries: usize,
    pub tuning: BTreeMap<i32, Tuning>,
    pub templates: Vec<Template>,
}
impl SequenceLibrary {
    /// Constructs a value from the catalog.
    pub fn from_catalog(catalog: Catalog) -> Self {
        let mut library = Self {
            entries: catalog.entries.len(),
            tuning: catalog.tuning,
            templates: catalog.templates,
            ..Self::default()
        };
        for entry in catalog.entries {
            let fighter = library.fighters.entry(entry.fighter_kind).or_default();
            if fighter.name.is_empty() {
                fighter.name = entry.fighter;
            }
            fighter.entries.push(PackedEntry {
                slot: entry.slot,
                choice: entry.choice,
                name: entry.name,
                default: entry.default,
                explicit_start: entry.explicit_start,
                sequence: PackedSequence::pack(entry.sequence),
            });
        }
        // Do not retain geometric spare capacity from grouping the startup Vec.
        for fighter in library.fighters.values_mut() {
            fighter.entries.shrink_to_fit();
        }
        library
    }
    /// Replace only the saved fighter, retaining every other packed fighter and shared template.
    pub fn replace_fighter(&mut self, kind: i32, catalog: Catalog) {
        let replacement = Self::from_catalog(catalog);
        if let Some(old) = self.fighters.remove(&kind) {
            self.entries -= old.entries.len();
        }
        self.tuning.remove(&kind);
        for (fighter_kind, fighter) in replacement.fighters {
            debug_assert_eq!(fighter_kind, kind);
            self.entries += fighter.entries.len();
            self.fighters.insert(fighter_kind, fighter);
        }
        self.tuning.extend(replacement.tuning);
    }
    /// Returns the number of stored elements.
    pub fn len(&self) -> usize {
        self.entries
    }
    /// Checks whether empty.
    pub fn is_empty(&self) -> bool {
        self.entries == 0
    }
    pub fn fighter_entries(&self, kind: i32) -> usize {
        self.fighters.get(&kind).map_or(0, |f| f.entries.len())
    }
    /// Creation/change-of-fighter only. Generic templates are shared separately
    /// by the identity registry; no other fighter is expanded or scanned here.
    pub fn for_fighter(&self, kind: i32) -> Catalog {
        let entries = self.fighters.get(&kind).map_or_else(Vec::new, |fighter| {
            fighter
                .entries
                .iter()
                .map(|entry| Entry {
                    fighter_kind: kind,
                    fighter: fighter.name.clone(),
                    slot: entry.slot,
                    choice: entry.choice.clone(),
                    name: entry.name.clone(),
                    default: entry.default,
                    explicit_start: entry.explicit_start,
                    sequence: entry.sequence.expand(),
                })
                .collect()
        });
        let mut tuning = BTreeMap::new();
        if let Some(value) = self.tuning.get(&kind) {
            tuning.insert(kind, *value);
        }
        Catalog {
            entries,
            tuning,
            ..Catalog::default()
        }
    }
    /// Useful for startup diagnostics/host checks, never needed by frame policy.
    pub fn action_slots(&self) -> usize {
        self.fighters
            .values()
            .flat_map(|f| &f.entries)
            .map(|e| e.sequence.actions.len())
            .sum()
    }
}
