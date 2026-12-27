# State

## Focus

RIG-252, sixth VAC: repair the errors that the fifth review proved and close the gaps that the comparison found.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`
Revision: `2d42bfecf7b43ec0ae8870a171e31f2f9aa5ff62`, reviewed with three findings of the branch and one older.

## Progress

- `name_answer.rs`, `name_bindings.rs`: a thing that a closed and an open wildcard line both bring is open, whatever
  the order of the lines.
- `name_bindings.rs`: a closed import of an external name, whose kind is unknown, does not hide an open name behind a
  wildcard; behind such an import only what is proven counts, no guess.
- `calls.rs`, `macro_attributes.rs`: a word with a bracket inside an attribute is no call, in macro text too.
- `namesakes.rs`, `wildcards.rs`: rows for the inside call, a module in a file of its own and a name that only a
  closed module or function has; the oracles of I066 and I068 say what the tests check.
- RIG-275 is the draft of the older error and of three more places like it.

## Verification

- `just test structural_lint::architecture structural_lint::tests::architecture`: 181 of 181 passed.
- `just lint` reports nothing. Each repair was broken in a copy, and each break failed a test.
- 517 crates of the local registry: the answers are those of the revision above, none ends the program.
- Random crates with external names against `rustc`: of 466 dense ones 36 are wrong, 249 before the branch; of 329
  without external names none is wrong.
- Not done yet: a sixth review of the whole branch and a new comparison of the scenarios with the tests.

## Blockers

None.

## Next action

Have new agents review the whole branch and compare the scenarios, then archive the card, pin and merge.
