//! Bounded input-free wait for a direct automatic Up-B startup.
use crate::policies::move_input::DeliveryBudget;
use crate::policies::move_input::UpBReceipt;
use crate::shared::observations::gameplay::GameplayContext;

/// Available `ReceiptAction` choices for the Smash assistance menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReceiptAction {
    /// `Continue` option in the `ReceiptAction` Smash policy state.
    Continue,
    /// `Confirm` option in the `ReceiptAction` Smash policy state.
    Confirm,
    /// `Wait` option in the `ReceiptAction` Smash policy state.
    Wait,
    /// `Cancel` option in the `ReceiptAction` Smash policy state.
    Cancel,
}

/// Checks whether a pending operation is stored.
pub(crate) fn pending(seen: bool, sent: bool) -> bool {
    !seen && sent
}

pub(crate) fn evaluate(
    seen: bool,
    native: bool,
    waiting: bool,
    from_dodge: bool,
    context: GameplayContext,
    receipt: &UpBReceipt,
    delivery: &DeliveryBudget,
) -> ReceiptAction {
    if native && !seen {
        return ReceiptAction::Confirm;
    }
    if !pending(seen, receipt.sent()) {
        return ReceiptAction::Continue;
    }

    if !crate::policies::reaction_rules::automatic_up_b_receipt_status(
        context.status,
        context.situation,
        from_dodge,
    ) || receipt.expired()
    {
        return ReceiptAction::Cancel;
    }
    if waiting || context.stopped || !context.can_act || delivery.exhausted() {
        ReceiptAction::Wait
    } else {
        ReceiptAction::Continue
    }
}

#[cfg(test)]
include!("../../../tests/unit/controller_up_b_receipt.rs");
