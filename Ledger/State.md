# State

## Focus

RIG-252, twelfth VAC: repair the two errors that the eleventh review proved.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`, point `77a3e03f77325d330a95e72a781b309ee8ee9cd6`.
Revision: `79c3c540df7d834016fadf1cfe419f66111115dc`, reviewed with two errors of the branch.

## Progress

- Each found name knows the round of `use` lines in which rustc learns it. An import by name takes what a `*` brings
  past a closed import only when it comes in an earlier round than the closed one.
- A closed import of an external name hides a module, or a function when its file calls the name. As its kind is not
  known, what it hides stays a guess, used when nothing is proven.
- `use_aliases.rs`: a route builds the question about its next name in one place instead of two.

## Verification

- The rule of rounds was asked of rustc in 36 forms of an import by name and 36 through a `*`; all agree.
- The two new tests fail without the repair; each of 18 breaks of it fails a test.
- `just test structural_lint`: 515 of 515 passed; `just lint` clean.
- 1917 random crates that give names on: 11 wrong at the revision above, 3 now, none of them right before the branch.
- 517 real crates answer as at the revision above; the processor time is the same.

## Blockers

None.

## Next action

Commit and have a new agent review the whole branch, then archive the card.
