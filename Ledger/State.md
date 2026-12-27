# State

## Focus

RIG-252, seventh VAC: repair the six errors that the sixth review proved and check two more cases of the invariants.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`
Revision: `05dfef5a7eba901e39f7d35d0d3b47371a0cceb3`, reviewed with six findings of the branch.

## Progress

- `calls.rs`, `prelude.rs`, `path_syntax.rs`, `recorder.rs`: a call belongs to the import that its scope takes the
  name from; paths in patterns bind no name; closures and `let` in macro text do; `parse::<u8>()` there is a call.
- `macros.rs`: `::<<` opens types in macro text as `::<` does.
- `name_bindings.rs`: a name is settled only when no wildcard line that could change the answer waits; a name that two
  lines dispute is taken when a second line of the asking file brings the same thing.
- `called_names.rs` holds the tests of calls, moved out of `namesakes.rs`; the tests of I066 and I068 check a call
  inside the reexporting file beside a closed module and an outside path through the entry to an open module.

## Verification

- `just test structural_lint::architecture structural_lint::tests::architecture`: 183 of 183 passed.
- `just lint` reports nothing. Each repair was broken in a copy, and each break failed a test.
- The scripts of the review give right answers in every order of the modules.
- 517 crates of the local registry: the answers are those of the revision above, none ends the program.
- Random crates against `rustc`: of 754 by the generator of the reviewer 2 are wrong, both wrong before the branch; of
  307 dense ones with external names 25 are wrong, 163 before the branch; of 257 without external names none.
- Not done yet: a seventh review of the whole branch and a new comparison of the scenarios with the tests.

## Blockers

None.

## Next action

Have new agents review the whole branch and compare the scenarios, then archive the card, pin and merge.
