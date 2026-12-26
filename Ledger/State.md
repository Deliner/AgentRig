# State

## Focus

RIG-252, only VAC: the architecture analysis takes the Rust name that the asking code can see.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`
Revision: `77a3e03f77325d330a95e72a781b309ee8ee9cd6`, the branch point; this commit is the first on the branch.

## Progress

- Extraction records the access of each item and import and whether a path ends with a name or goes on through it.
- `resolution/rust/name_query.rs` holds one search with its asker, `name_bindings.rs` the order in which a name is
  sought, `use_aliases.rs` the walk along a path. A closed item is skipped outside its module; a module ends a path
  only if nothing else has the name.
- I066 for AC1 and I067 for AC2 with their tests in `tests/architecture/rust_resolution/namesakes.rs`; a third test
  there keeps files that reexport each other in a circle.
- The architecture README says what a name means; two of its sentences were shortened to stay within 70 lines.

## Verification

- `just test structural_lint::architecture structural_lint::tests::architecture`: 136 of 136 passed.
- Five breaks of the rule in the code on purpose: each fails a test of `namesakes.rs`.
- Random crates compared with `rustc`: the program of the base branch is wrong on 75 of 318, this one on none.
- A copy of the rig with an earlier build and a copy of tiny-wings with this code: findings of the architecture rules
  and edges are the same as before; `lint` of tiny-wings takes 2.1 s, before 2.3 s.
- `just lint` reports nothing.
- Not done yet: the review of the branch and the comparison of the scenarios with the tests.

## Blockers

None.

## Next action

Have new agents review the branch and compare the scenarios, repair what they prove, then archive the card.
