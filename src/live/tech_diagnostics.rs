use super::*;

impl State {
    /// Returns changed copied evidence only; collection never allocates or reads a clock.
    pub(crate) fn collect_tech_lifecycle(
        &mut self,
        session: u64,
        enabled: bool,
    ) -> Option<(u64, u32, kirby_assist_core::tech_input::TechDiagnostic)> {
        if session == 0 || !enabled {
            self.last_tech_lifecycle = None;
            self.pending_tech_lifecycle = None;
            return None;
        }
        let object = self.observed_object?;
        let diagnostic = self
            .tech_input
            .as_ref()
            .map(TechInput::diagnostic)
            .or_else(|| {
                self.last_tech_lifecycle
                    .filter(|(old_session, old_object, _)| {
                        *old_session == session && *old_object == object
                    })
                    .map(|_| kirby_assist_core::tech_input::TechDiagnostic {
                        reason: kirby_assist_core::tech_input::TechReason::Cancelled,
                        output: Default::default(),
                        waiting_for_mapper: false,
                        waiting_for_native: false,
                        native_guard: None,
                    })
            })?;
        let key = (session, object, diagnostic);
        if self.last_tech_lifecycle == Some(key) {
            return None;
        }
        self.last_tech_lifecycle = Some(key);
        Some(key)
    }
}

pub(super) fn tech_lifecycle_text(
    (_, object, evidence): (u64, u32, kirby_assist_core::tech_input::TechDiagnostic),
) -> String {
    format!(
        "tech lifecycle: object={object:#x}, reason={:?}, press={}, owns_guard={}, awaiting_mapper={}, awaiting_native={}, native_guard={:?}; mapper receipt is not native tech success",
        evidence.reason, evidence.output.press, evidence.output.owns_guard,
        evidence.waiting_for_mapper, evidence.waiting_for_native, evidence.native_guard,
    )
}

/// Records mapped tech inputs for the given state, handling guard and tech application scenarios.
pub(super) fn record_mapped_tech(
    state: &mut State,
    guard: bool,
    tech_applied: bool,
    diagnostic_session: u64,
    messages: &mut Vec<String>,
) {
    if guard && !state.last_mapped_guard {
        if let Some(tech) = state.tech_input.as_mut() {
            if tech_applied {
                tech.mapped_press();
            } else {
                tech.mapped_human_guard();
            }
        }
        if diagnostic_session != 0 && diagnostic_session == crate::logging::session() {
            if let Some(event) = state.collect_tech_lifecycle(
                diagnostic_session,
                CONFIG
                    .get()
                    .is_some_and(|config| config.controls.tech_debug),
            ) {
                messages.push(tech_lifecycle_text(event));
            }
        }
    }
}
