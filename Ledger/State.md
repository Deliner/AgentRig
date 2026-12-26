# State

## Focus

RIG-254, only VAC: the instructions of a new project say who decides in mode master and where its skills lie.

## Workspace

Branch: `feature/RIG-254-name-master-choices-and-project-skills`
Revision: `3be66494566190c0887297b14f8216a3c23445bb`, the branch point; this commit is the first on the branch.

## Progress

- `instructions()` in `Project/project_setup/bundle/assets.rs` got one sentence for AC1 and one for AC2; the path of
  the project's skills comes from `Paths::project_skills()`.
- I064 with its test in `Project/project_setup/initialization/tests/agents.rs`, its row and its oracle.

## Verification

- `just test` of the new test, the test of D195 and the comparison of `init` with the rig: 4 passed.
- Programs before and after the change on four new projects (default, rust, python, `--service tools/rig`): AGENTS.md
  and CLAUDE.md differ from the old ones only in the two sentences. The longest has 54 nonblank lines of 70 allowed.
- `just lint` reports nothing.
- Not done yet: the review of the branch and the comparison of the scenarios with the test.

## Blockers

None. RIG-252 waits for the user's yes to its corrected text; this card does not depend on it.

## Next action

Have new agents review the branch and compare the scenarios, repair what they prove, then archive the card.
