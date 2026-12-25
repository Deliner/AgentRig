# State

## Focus

RIG-207, VAC 6: repair what the fourth review and the fourth comparison of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: c1171e2449921d851fccbc371f8df11ad65194a2 (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- The map in `.agentrig/checks.yaml` leads AGENTS.md and CLAUDE.md to the test of I041; it still named the toolchain
  tests, which no longer read the instructions of the rig, so a returned section would have passed the gate.
- The test of I041 also refuses each line of the list, the test of I036 looks at the whole answer of the hook.

## Verification

- The script of the fourth review shows on c1171e2 that a changed AGENTS.md does not select the test of I041.
- `just config-check`, the 10 tests of the project skills and `just lint` pass.
- Not done: the same script on this commit, the fifth review and the fifth comparison.

## Blockers

- None. The user agreed on 2026-12-25 to `Check: manual` on AC4 of RIG-234; it is not written on its branch yet.

## Next action

Commit, run review 5 and comparison 5 with new agents, then write the results and deliver RIG-207; then RIG-234.
