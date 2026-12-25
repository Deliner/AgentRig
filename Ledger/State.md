# State

## Focus

RIG-239, VAC 12: repair the three findings of the tenth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: f811e249c791ea630c7c9ebbb8e069f7a5d923ec before this VAC

## Progress

- A `return` in a closure or an `async` block no longer counts as giving up a result named outside it; the scope of
  a `return` has one owner, `returned_scope` in `file_calls`.
- A read error only logged through a `match`, or after an early `return None`, is a finding like the logging `if`.
- A `.map_err(…)` closure that stores the error by an assignment, `push`, `push_back`, `extend`, `insert` or `send`
  keeps it.

## Verification

- 29 tests of the rules, the source parsers and the skills passed; `just lint` and candidate-lint clean; the samples of
  reviews 3, 4, 9 and 10 give the expected lines, known bounds aside.

## Blockers

None.

## Next action

Eleventh review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
