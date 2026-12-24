// DECISION: D035
mod approval;
mod approved_changes;
mod compaction;
mod feature_delivery;
mod git_hook_calls;
mod integration;
mod mode;
mod pin;
mod proposal;
mod push;
mod removal;
mod state;
mod sweep;
#[cfg(test)]
mod tests;

pub use approval::{Guarded, approve, record as record_approval};
pub use compaction::{due as compaction_due, lift as lift_compaction};
pub use feature_delivery::{merge, propose_pin, push, start};
pub use git_hook_calls::{guard_commit, guard_reference, reset_state};
pub use mode::switch as switch_mode;
pub use proposal::track as track_proposals;
