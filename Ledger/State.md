# State

## Focus

RIG-234: repair what the ninth review and the eighth comparison of scenarios with tests proved.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 381d59cce5c7cf4417022aaa65aa2247cb1b0556
Base: master at c62298e.

## Progress

- move-into-lib-rs no longer repeats when to open an item: it names the entry of the item's own directory and leaves
  the rest to narrow-visibility. Its own condition led a program outside that directory into a new refusal.
- narrow-visibility keeps `pub mod` when both outside code and a crate inside the directory use the item.
- The README of cli_dispatch names the two compiler messages that D302 drops.
- I048 replaces the invariant that promised a finding for a `pub(crate)` in a module visible outside the crate, where
  Clippy gives none; it states both cases, with the same test extended and renamed.

## Verification

- The tests of the skill texts failed on the texts of 381d59c.
- 356 tests of project_setup, structural_lint, project_memory and skills pass; lint is clean.

## Blockers

None.

## Next action

A tenth review of the whole branch and a ninth comparison; then results, archive, pin, merge.
