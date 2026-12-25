# State

## Focus

RIG-234, VAC: no false refusal of `unopened-pub` when a name in a `pub use` path is both an item and a module.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 240a5d795840f8fd326a58593be2177e2bfe0e39

## Progress

- Review 12 proved: `pub use lexer::parse` opened nothing when the lookup took `lexer` for a function of that name
  before the module behind another `*`, so the rule reported the opened `parse`.
- The rule now treats such a path as one it cannot resolve and stays silent for the directory; README says so.
- Draft RIG-252 names this limit.

## Verification

- The new test failed before the repair; 445 tests of the lint and of visibility pass, lint is clean.
- The script of review 12 gives no `unopened-pub` on the repaired program.
- No marked test of an invariant changed since comparison 10.

## Blockers

None.

## Next action

Review 13 of the new commit; then results, archive, pin and merge.
