# State

## Focus

RIG-239, VAC 13: settle the six findings of the eleventh review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: c38903440ada4523085cc00a2f2b9a83f0191ff7 before this VAC

## Progress

- An error stored in the condition of an `if` or the subject of a `match` counts as kept.
- `unwrap_or_else(drop)`, `.and(…)` before a losing method, a match arm that names the whole result and drops it, and
  `return` without a semicolon are findings now.
- A `.rs` file that is not UTF-8 no longer stops `config-check` and the gate.
- `ExitCode::FAILURE` counts as a failure, as `process::exit` did.
- A log in `.inspect_err` or `.map_err` of a read stays a finding whatever the chain answers: written in the rule text
  and in the skill, held by a test.

## Verification

- 39 tests of the rules, the input check, the source parsers and the skills passed; `just lint` and candidate-lint
  clean; the samples of reviews 3, 4, 9, 10 and 11 give the expected lines, known bounds aside.

## Blockers

None.

## Next action

Twelfth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
