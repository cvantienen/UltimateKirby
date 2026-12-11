//! Fighter-specific status IDs verified against the pinned native constant table.
//! The fighter prefix matters because the same number can mean different states.

mod final_smash;
mod special;
pub use final_smash::*;
pub use special::*;
