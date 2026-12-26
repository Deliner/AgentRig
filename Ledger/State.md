# State

## Focus

RIG-249: archive the delivered card with its acceptance and the answer of the review.

## Workspace

Branch: feature/RIG-249-know-standard-attributes
Revision: eb3af706b42b5cc73e1c27cfd06ab4d97ad28e8f

## Progress

- The card lies in Ledger/Archive/RIG-249/ with results/acceptance.md and results/review.md; its criteria name I057 and
  I058, its section Defect is written.
- Draft RIG-265 names two more places where an attribute stops the analysis and the repair that D291 chose.
- Remaining set: RIG-250, 251, 254; RIG-252 waits for the user, its card states an outcome the analysis never records.

## Verification

- Seventh review of the whole branch at the revision above: no error in the code or the tests.
- Sixth comparison of the scenarios with the tests: nine of nine checked, no mismatch.
- 561 published crates on the program of the revision above: no lost cycle or entry bypass, 90 read whole, 33 before.

## Blockers

None.

## Next action

Commit, run `just propose-pin HEAD`, commit the pin, run `just feature-merge`, report, then start RIG-250.
