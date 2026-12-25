# State

## Focus

RIG-239, VAC 5: repair the findings of the third review and of the third comparison of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00b727321bb4c2c662b1d751bdb7b44d9f.
- Revision before this commit: 90506aa08c864a93451e894505816d349d920774. The pin is 7841d61d.

## Progress

- Seven findings are repaired: a guard with a second condition, an error logged under an `if`, a result matched by
  reference, a file opened by `let else`, `if let` or `match`, `write` and `flush`, a read checked by `is_err()` that
  returns an error, and `continue` or `break` before a rename.
- `file_calls/handle_binding.rs` finds the value of a name by scope instead of comparing text in the whole function.
- The tests of I030, I031 and I034 check the line, more ways to lose a result and an exception in a wrong place.
- The skills of the three rules name what is not seen. Draft RIG-248 records an older gap in the test of I023.

## Verification

- Tests of the three rules, `just lint` and candidate-lint pass; the samples of the reviews give the expected findings.
- Not run yet: the gate of this commit.

## Blockers

None.

## Next action

A fourth review and a fourth comparison by new agents, then results, archive, pin and `just feature-merge`.
