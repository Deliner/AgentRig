# State

## Focus

RIG-207, VAC 4: repair what the third review and the third comparison of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: e40c3e7b392df12a10a225bc836100892aa850d8 (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- `just skill repair` prints its text again while `paths.skills` is empty in `project.yaml`.
- `just skill NAME` prints under a project skill that the skill of the rig wins where they contradict: an agent that
  reads the skill before its first edit had never seen it.
- D299 and D300 are recorded: the Rust list is compared with the project skill, and the directory of the project skills
  may be missing. On Linux in slave this closes the service directory to `just write` until a project skill exists.
- Tests: I038 checks the printed texts of both skills, I039 checks that `approve` names the file of the skill.

## Verification

- The two tests of the repairs fail on the sources of e40c3e7 and pass now; 246 affected tests and `just lint` pass.
- The script of the third review shows findings 1 and 3 gone on the built program.
- Not done: the fourth review and the fourth comparison; nothing was run on Linux.

## Blockers

- AC6 needs the user to remove the section «Rust 1.100» from AGENTS.md and CLAUDE.md; delivery waits for it.
- RIG-234 waits on its own branch for the user's answer about `Check: manual` on AC4.

## Next action

Commit, then run review 4 and comparison 4 with new agents.
