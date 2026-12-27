# State

## Focus

RIG-252, thirteenth VAC: repair the two errors that the twelfth review proved and one that random crates showed.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`, point `77a3e03f77325d330a95e72a781b309ee8ee9cd6`.
Revision: `9de1550bf45062b1a83c043d681b3713019e42ba`, reviewed with two errors of the branch.

## Progress

- A name that several `*` bring is known in the round of the earliest of them, not of the first line.
- Another local crate never looks past a closed import: it sees only the finished crate.
- When two `*` bring different modules and a further file confirms one, the name belongs to the `*` that brings it
  first; a closed one that comes first keeps the name closed.
- Draft RIG-281 records the older error of the review.

## Verification

- The rule of the first `*` was asked of rustc in 60 forms, each in 20 orders of the modules.
- The three new tests fail without the repairs; each of 12 breaks of them and of 18 breaks before fails a test.
- `just test structural_lint`: 518 of 518 passed; `just lint` clean.
- Random crates: two lines of 2700 crates and one asked from another crate are wrong and were right before the
  branch; in all three the answer of rustc depends on the order of the modules (RIG-274).
- 517 real crates answer as before this change; two layers over 320 files take 5.7 s of processor, 5.4 s before.

## Blockers

None.

## Next action

Commit and have a new agent review the whole branch, then archive the card.
