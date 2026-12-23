mod gate;
mod git;
pub use gate::{arguments as check_arguments, checks_select, selected as check_selected};
pub use git::{
    Guarded, approve, compaction_due, guard_commit, guard_reference, lift_compaction,
    merge as feature_merge, propose_pin, push as feature_push, record_approval, reset_state,
    start as feature_start, switch_mode, track_proposals,
};
