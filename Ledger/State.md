# State

## Focus

RIG-239, VAC 11: repair the two findings of the ninth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: b83ca1dd1b712a18bf504406bd433639c1840789 before this VAC

## Progress

- The body of `while let Err(error)` is read like the body of `if let`: a retry loop that returns the error is clean.
- A file result iterated by `.iter()`, `.into_iter()`, `for` or `flat_map` with a closure is a finding.
- A result flattened after `.map(…)` stays unseen; the skill names it.

## Verification

- 28 tests of the rules, the source parsers and the skills passed; `just lint` and candidate-lint clean; the samples of
  reviews 3, 4, 8 and 9 give the expected lines, known bounds aside.

## Blockers

None.

## Next action

Tenth review of the whole branch by a new agent; then results, archive, pin and merge. After that RIG-234, RIG-207.
