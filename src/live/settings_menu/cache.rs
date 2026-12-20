//! Derived settings and reaction caches, refreshed only on selection changes.
use super::{
    AssistSettings, FighterProfile, MenuPresets, MenuSelection, PresetSlot,
};

/// Settings last resolved for the active fighter. They are rebuilt only when
/// the choices, recipe revision or preview slot that produced them change.
#[derive(Default)]
pub(super) struct ResolvedSettings {
    /// Last settings value materialized from menu choices.
    pub(super) settings: Option<AssistSettings>,
    /// Choice array used to produce `settings`.
    pub(super) choices: Option<[usize; PresetSlot::COUNT]>,
    /// Recipe revision used to produce `settings`.
    pub(super) recipe_revision: Option<u64>,
    /// Active preview slot used to produce `settings`.
    pub(super) preview: Option<PresetSlot>,
    pub(super) testing_sequence: bool,
    pub(super) uses_drafts: bool,
}
impl ResolvedSettings {
    pub(super) fn invalidate(&mut self) {
        self.recipe_revision = None;
    }

    /// Checks all cache-key components against the current selection.
    fn is_current(&self, selection: &MenuSelection) -> bool {
        self.choices == Some(selection.choices)
            && self.recipe_revision == Some(selection.recipe_revision)
            && self.preview == selection.preview_slot
            && self.testing_sequence == selection.testing_sequence()
            && self.uses_drafts == selection.uses_recipe_drafts()
    }
    /// Recomputes effective settings only when the selection cache key changes.
    pub(super) fn refresh(
        &mut self,
        selection: &MenuSelection,
        profile: &FighterProfile,
        base: AssistSettings,
    ) {
        if self.is_current(selection) {
            return;
        }
        self.settings = Some(selection.settings(&profile.menu_options, profile.apply(base)));
        self.choices = Some(selection.choices);
        self.recipe_revision = Some(selection.recipe_revision);
        self.preview = selection.preview_slot;
        self.testing_sequence = selection.testing_sequence();
        self.uses_drafts = selection.uses_recipe_drafts();
    }
}

/// Automatic reaction rules resolved for one fighter's recipe revision.
#[derive(Default)]
pub(super) struct RuleCache {
    /// Fighter kind and recipe revision used for the cached rule set.
    pub(super) stamp: Option<(i32, u64)>,
    /// Owned resolved rules for the current cache stamp.
    pub(super) rules: Option<Box<kirby_assist_core::policies::reaction_rules::Resolved>>,
    pub(super) uses_drafts: bool,
}
impl RuleCache {
    pub(super) fn invalidate(&mut self) {
        self.stamp = None;
    }

    /// Returns rules only when both fighter and revision match the cache stamp.
    pub(super) fn get(
        &self,
        kind: i32,
        revision: u64,
    ) -> Option<&kirby_assist_core::policies::reaction_rules::Resolved> {
        (self.stamp == Some((kind, revision))).then_some(())?;
        self.rules.as_deref()
    }
    /// Drops the cache and stamp together.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
    /// Resolves reaction recipes on cache misses and applies enabled controls.
    pub(super) fn refresh(
        &mut self,
        kind: i32,
        selection: &mut MenuSelection,
        options: &MenuPresets,
    ) {
        if self.stamp != Some((kind, selection.recipe_revision))
            || self.uses_drafts != selection.uses_recipe_drafts()
        {
            self.stamp = Some((kind, selection.recipe_revision));
            self.uses_drafts = selection.uses_recipe_drafts();
            self.rules = match selection.resolve_reactions(options) {
                Ok(r) if r.len > 0 => Some(Box::new(r)),
                Ok(_) => None,
                Err(e) => {
                    selection.save_status = Some(e);
                    selection.view_changed();
                    None
                }
            };
        }
    }
}
