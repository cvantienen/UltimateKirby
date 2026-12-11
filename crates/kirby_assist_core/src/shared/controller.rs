//! Controller-facing contracts: logical input, action ownership and Up-B receipts.

#[path = "controller/action_owner.rs"]
pub mod action_owner;
#[path = "controller/fighter_capabilities.rs"]
pub mod fighter_capabilities;
#[path = "controller/input.rs"]
pub mod input;
#[path = "controller/mode_rules.rs"]
pub mod mode_rules;
#[path = "controller/up_b_receipt.rs"]
pub(crate) mod up_b_receipt;
