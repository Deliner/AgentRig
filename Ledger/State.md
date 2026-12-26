# State

## Focus

RIG-252, third VAC: repair the eight errors that the second review proved, by following each `use` line once.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`
Revision: `9343f4df2d4433da6a2ea19101bce8cd855122c5`, reviewed with eight findings; this commit repairs them.

## Progress

- `resolution/rust/use_following.rs` follows every `use` and `*` line in rounds before any name is looked up; each
  line keeps an answer for a module and one for a function: found, waiting, unresolved or absent, and a guess.
- A path in a macro body is looked up from its module first, then as if it saw closed names.
- A local variable of the name is no use of the function. The crate's own name means its root module.
- Tests cover each repaired error, and `on_old.py` showed that they fail on the revision above.
- The Oracle sections of I066 and I067 say what their tests check now.
- Older errors met on the way are the drafts RIG-271 and RIG-272.

## Verification

- `just test structural_lint::architecture structural_lint::tests::architecture`: 163 of 163 passed.
- 49 breaks of the new code on purpose: each fails a test.
- Random crates compared with `rustc`: the base branch is wrong on 395 of 1101, this one on none. With an external `*`
  17 of 312 stay wrong, 191 before; none is new.
- The scripts of both reviewers: no finding is left. A copy of tiny-wings: no difference in findings and edges.
- `just lint` reports nothing.
- Not done yet: a third review of the whole branch and a new comparison of the scenarios with the tests.

## Blockers

None.

## Next action

Have new agents review the whole branch and compare the scenarios, then archive the card, pin and merge.
