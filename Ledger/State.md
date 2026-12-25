# State

## Focus

RIG-212: repair of the one finding of the fourth review, `check --revision` on a commit of the base.

## Workspace

Branch: feature/RIG-212-criteria-as-invariants, after 1df634c. After it come RIG-239, RIG-234 and RIG-207.

## Progress

The archive is compared with the base, local and fetched, or with the checked commit when no base is known.
The fourth comparison of scenarios with tests named nothing to repair.

## Verification

The eight criteria tests and lint passed; two of them failed without the repair. The full suite was not run.

## Blockers

None. The same exception in AGENTS.md and CLAUDE.md waits for the user; it does not stop the merge.

## Next action

Fifth review by a new agent, then results, Defect, archive, pin and merge.
