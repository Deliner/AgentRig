# State

## Focus

RIG-207, VAC 8: repair what the sixth review of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: 6b212720d85bfdf638da74b3d5bbd9132c66c838 (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- With `paths.service: ./svc` a broken project skill is repaired by the agent in master and named as closed in slave;
  before, its path kept the leading `./` and matched neither the edited file nor the closed directory.

## Verification

- The new test fails on the sources of 6b21272 and passes now; 44 affected tests and `just lint` pass.
- The script of the sixth review shows the refusal on 6b21272 and none of it on the repaired program.
- Not done: the seventh review.

## Blockers

- None. The user agreed on 2026-12-25 to `Check: manual` on AC4 of RIG-234; it is not written on its branch yet.

## Next action

Commit, run review 7 with a new agent, then write the results and deliver RIG-207; then RIG-234.
