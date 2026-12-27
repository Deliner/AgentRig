# State

## Focus

RIG-252, eighth VAC: repair the four errors that the seventh review proved and check more cases of the invariants.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`, point `77a3e03f77325d330a95e72a781b309ee8ee9cd6`.
Revision: `27f626191db1bcb31abea45d09bf6fb4ed9fb47b`, reviewed with four findings of the branch.

## Progress

- `calls.rs`, `path_syntax.rs`, `prelude.rs`: the names that each module and block gives are collected once on the walk;
  a call belongs to the nearest one, and to none behind a `*` that may bring the name from elsewhere.
- In macro text a call counts only when the name has no other role in that text; a name passed to a call there counts
  as before the branch, which RIG-276 records.
- `use_lines.rs`: open wildcard lines are asked before closed ones, so a circle means the same in any order of them.
- RIG-276 drafts the older errors in macro text that the review proved.
- Tests of I066 and I068 check every call form beside every closed item, and a call through the entry.

## Verification

- `just test structural_lint::tests::architecture`: 136 of 136 passed; `just lint` clean.
- Each break of the new rules fails a test.
- Random crates against `rustc`: of 692 one is wrong, wrong before the branch too, which erred on 215.
- 517 real crates: only `cranelift-codegen` changed, by 213 false findings less.
- A file of 8000 calls takes 0.2 s, 7 to 11 s before this change.

## Blockers

None.

## Next action

Commit, review the whole branch by a new agent and compare the scenarios with the tests, then archive the card.
