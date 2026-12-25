# State

## Focus

RIG-234, rebase stage 2 of 2: unopened-pub is on and the code of the rig follows it, on the master with RIG-207.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: a4231cad17a181190e6d9fab82c52a0c1fa44979

## Progress

- The commits ef07d19, 2df1fe0, 418cdde, 4757b1a and 3557784 of the head before the rebase are one commit here.
- Every file outside the memory equals the three-way merge of dd061e7, c62298e and 3557784, by `.tmp/RIG-234/stage2.py`.
  Resolved by hand: `events` in skill_requirements.rs, the `pub use` of settings_load/mod.rs; skill_refs.rs is master's.
- Records: D302 replaces the decision of stage 1; the invariants of the card are I042-I047.
- The card has `Check: manual` on AC4, to which the user agreed.

## Verification

- `just lint` is clean, so the code of RIG-207 follows the rule too; 733 tests of the touched modules pass.

## Blockers

None.

## Next action

A new review and a new comparison of the whole branch, since the rebase changed code by hand; then archive, pin, merge.
