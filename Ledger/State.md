# State

## Focus

RIG-239, VAC 2: the rig and every new project run unsynced-rename, and invariants I029-I032 bind the criteria.

## Workspace

Branch: feature/RIG-239-inputs-errors-sync
Revision: 7841d61d45e259f79d34f699b6edd6187d92a89b

## Progress

- VAC 1 holds the code and the tests of AC1, AC2 and AC3; its revision is pinned.
- unsynced-rename stands in .agentrig/lint.yaml and in the init catalog.
- I029 binds AC1, I030 and I031 bind AC2, I032 binds AC3; D297 records how test inputs are found.

## Verification

- The full suite passed on the code of this VAC, before the marks of invariants and of D297 were added.
- just lint passed with the pinned program and the new rule.

## Blockers

None.

## Next action

Commit; a new agent reviews the branch, another compares the scenarios with the tests; then archive, pin and merge.
