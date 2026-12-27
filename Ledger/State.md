# State

## Focus

RIG-252, fifth VAC: repair the errors that the fourth review proved.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`
Revision: `52eec1e4d0fffc97fc28e07433f5ca1d47f64132`, reviewed with six findings; this commit repairs them.

## Progress

- `name_answer.rs`: what is found keeps the module inside which alone it is seen; an open line does not open it.
- `name_bindings.rs`: a closed wildcard line that brings another thing hides an open name from outside, as in `rustc`;
  an entered module keeps its answer, so a rejected route does not cut another.
- `use_aliases.rs`: an imported item named as its crate does not hide the crate before `::`, so a ban holds; what an
  external module holds is open also behind a closed import of that module.
- `calls.rs`: a name of `if let` ends with its branch; a function passed to a call inside macro text is a use of it.
- `macros.rs`: `>` goes on with a path only when `::` touches it.
- The key of a name is built once for a module: two layers of wildcards over 400 files take 3.7 s, 6.9 s before.
- The oracles of I066 and I068 name the cases added to their tests. RIG-274 is the draft of an older error.

## Verification

- `just test structural_lint::architecture structural_lint::tests::architecture`: 177 of 177 passed.
- `just lint` reports nothing. Each new rule was broken in a copy, and each break failed a test.
- Random crates against `rustc`: 334 and 218 of two kinds without a wrong answer; of 816 dense circles 4 are wrong,
  6 on the revision above.
- 517 crates of the local registry: every one is answered, none ends the program.
- Not done yet: a fifth review of the whole branch and a new comparison of the scenarios with the tests.

## Blockers

None.

## Next action

Have new agents review the whole branch and compare the scenarios, then archive the card, pin and merge.
