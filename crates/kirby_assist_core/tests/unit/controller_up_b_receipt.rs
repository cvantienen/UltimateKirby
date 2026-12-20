mod tests {
    use super::*;
    use crate::fighters::native_states::situation;
    use crate::fighters::native_states::status;

    #[test]
    fn phase_change_cannot_count_the_same_mapper_poll_twice() {
        let mut budget = DeliveryBudget::new();
        assert!(budget.record_poll(4));
        budget.restart_phase();
        assert!(!budget.record_poll(4));
        assert!(!budget.started());
        assert!(budget.record_poll(19));
        assert!(!budget.reached(2), "a skipped interval is still a single poll");
        assert!(budget.record_poll(20));
        assert!(budget.reached(2));
    }

    #[test]
    fn receipt_counts_unique_polls_only_after_delivery() {
        let mut receipt = UpBReceipt::new();
        for tick in 0..30 {
            receipt.tick(tick);
        }
        assert!(!receipt.sent());
        assert!(!receipt.expired());
        receipt.mapped(30);
        for _ in 0..30 {
            receipt.mapped(30);
            receipt.tick(30);
        }
        assert!(receipt.sent());
        assert!(!receipt.expired());
        for tick in 31..53 {
            receipt.tick(tick);
        }
        assert!(!receipt.expired());
        receipt.tick(53);
        assert!(receipt.expired());
    }

    /// Regression test for `receipt_preserves_startup_wait_and_cancellation_gates`.
    #[test]
    fn receipt_preserves_startup_wait_and_cancellation_gates() {
        let context = GameplayContext {
            status: status::WAIT,
            situation: situation::GROUND,
            can_act: true,
            ..Default::default()
        };
        let mut receipt = UpBReceipt::new();
        let mut delivery = DeliveryBudget::new();
        assert_eq!(
            evaluate(false, false, false, false, context, &receipt, &delivery),
            ReceiptAction::Continue
        );
        receipt.mapped(0);
        assert_eq!(
            evaluate(false, false, false, false, context, &receipt, &delivery),
            ReceiptAction::Continue
        );
        assert_eq!(
            evaluate(false, false, true, false, context, &receipt, &delivery),
            ReceiptAction::Wait
        );
        assert_eq!(
            evaluate(false, true, true, false, context, &receipt, &delivery),
            ReceiptAction::Confirm
        );
        assert_eq!(
            evaluate(false, true, false, false, context, &receipt, &delivery),
            ReceiptAction::Confirm
        );
        assert_eq!(
            evaluate(true, false, true, false, context, &receipt, &delivery),
            ReceiptAction::Continue
        );
        let stopped = GameplayContext {
            stopped: true,
            ..context
        };
        assert_eq!(
            evaluate(false, false, false, false, stopped, &receipt, &delivery),
            ReceiptAction::Wait
        );
        let airborne = GameplayContext {
            situation: situation::AIR,
            ..context
        };
        assert_eq!(
            evaluate(false, false, false, false, airborne, &receipt, &delivery),
            ReceiptAction::Cancel
        );
        for tick in 0..24 {
            delivery.record_poll(tick);
        }
        assert_eq!(
            evaluate(false, false, false, false, context, &receipt, &delivery),
            ReceiptAction::Wait
        );
        for tick in 1..24 {
            receipt.tick(tick);
        }
        assert_eq!(
            evaluate(false, false, false, false, context, &receipt, &delivery),
            ReceiptAction::Cancel
        );
    }
}
