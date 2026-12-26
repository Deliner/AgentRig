# State

## Focus

RIG-252, second VAC: repair the five errors that the first review of the branch proved, and follow each `*` line once.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`
Revision: `f905e72c6e951c23927c6bc3cc7be9239b42a0b3`, reviewed with five findings; this commit repairs them.

## Progress

- A search asks for one kind of name at a time: before `::` a module or type, at the end of a path a function first,
  in a `use` a module first unless the file calls the name or passes it to a call.
- `resolution/rust/glob_targets.rs` finds what each `*` line names once, before any name is looked up and before macros
  are checked; the search itself no longer repeats that work inside each lookup.
- A closed module or type hides what `*` brings only in a path that goes on through it, as in Rust.
- The tests of I066 and I067 cover more forms, their Oracle sections say so; `wildcards.rs` holds five tests of `*`.
- Older errors that the review proved are drafts RIG-267, RIG-268, RIG-269 and RIG-270.

## Verification

- `just test structural_lint::architecture structural_lint::tests::architecture`: 144 of 144 passed.
- 18 breaks of the new code on purpose: each fails a test. A 19th place held code that no case needed; it is removed.
- Random crates compared with `rustc`: the program of the base branch is wrong on 80 of 407, this one on none.
- The reviewer's scripts for the five findings: gone. A copy of tiny-wings: no difference in findings and edges.
- `just lint` reports nothing.
- Not done yet: a new review of the whole branch and a new comparison of the scenarios with the tests.

## Blockers

None.

## Next action

Have new agents review the whole branch and compare the scenarios, then archive the card, pin and merge.
