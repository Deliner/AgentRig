# State

## Focus

RIG-252, tenth VAC: repair the errors that the ninth review proved.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`, point `77a3e03f77325d330a95e72a781b309ee8ee9cd6`.
Revision: `559c649197f64d6c04f70a54e72478c0e076947b`, reviewed with three findings of the branch and two beside it.

## Progress

- `calls.rs`: a tuple or unit struct is a name of its scope; a parameter lives to the end of the item, signature or
  function type that holds its list; `use path::{self}` in a block gives no function.
- `use_following.rs`: when all lines wait, those that found a module settle first, then those that found a function.
- `name_bindings.rs`: a supposed name behind a `*` keeps the entry it was reached through.
- RIG-279 drafts the older errors that the review named.

## Verification

- The four tests of the errors failed before the repair; `just test structural_lint`: 508 of 508 passed; `just lint`
  clean.
- Each of nine breaks of the new rules fails a test, the choice of the more open of two ways included.
- The probes of the review answer right. Its random crates: 3000, none wrong that was right before the branch.
- Earlier random crates: 2 of 220 and 5 of 1081 wrong, 102 and 333 before the branch; all are circles of RIG-274.
- 517 real crates answer as at the revision above.
- 320 files opened by `*` in one entry take 3.0 s, 0.2 s before the branch.

## Blockers

None.

## Next action

Commit and have a new agent review the whole branch, then archive the card.
