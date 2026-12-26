# State

## Focus

RIG-252, fourth VAC: repair the errors that the third review proved, and simplify how `use` lines are followed.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`
Revision: `a98ed76950e6f1c2725467a9b7a5b28703320c3f`, reviewed with four findings; this commit repairs them.

## Progress

- `use_following.rs` asks waiting lines in rounds; a stuck round gives up all lines that learned something, else all.
- `entry_openings.rs` follows an import once: `pub use quote::quote;` ended the program with a stack overflow.
- A line met again behind a wildcard while it is followed hides the wildcards of its module, as in `rustc`.
- The doubt of a closed import stays inside its module; after two external `*` a prelude name is the standard one.
- `macros.rs` keeps the leading `::` of a path in macro text, except after eight tokens that a path goes on from.
- I068 replaces the invariant of the second criterion with an exact scope; I066 says what its test checks.
- Refusals of real crates that are older than the branch are the draft RIG-273.

## Verification

- `just test structural_lint::architecture structural_lint::tests::architecture`: 173 of 173 passed.
- `just lint` reports nothing.
- Random crates against `rustc`, 989 of three kinds: no place is worse than with the form before the simplification.
- 517 crates of the local registry: every one is answered, and the refusals that are new against the base stay 172.
- A ring of 60 modules in one entry: 0.2 s, 6.8 s on the revision above. 320 files in one entry: 4.7 s, 0.2 s before
  the branch.
- Not done yet: a fourth review of the whole branch and a new comparison of the scenarios with the tests.

## Blockers

None.

## Next action

Have new agents review the whole branch and compare the scenarios, then archive the card, pin and merge.
