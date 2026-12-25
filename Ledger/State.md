# State

## Focus

RIG-207, VAC 3: repair what the second review and the second comparison of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: 758879e1702e01f590e8511165a9c66d26767839 (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- A directory of a project skill left with hidden files alone is no skill: it had made the configuration invalid after
  the deletion of the skill and had stopped `git switch` halfway.
- `just skill` looks the name up among the skills of the rig first, so `repair` is printed while `project-skills/`
  cannot be read.
- `just sync` refuses before it writes when a skill of the rig has the name of a project skill; the rule stands once,
  on the route.
- Tests: I037 also reads the skill and edits again, «does not come» looks at the whole answer, I040 changes only the
  version, the Rust skill is tried on `Project/**` too. README says again that only session starts get output.
- Left as D288 decides: on Linux in slave, without `project-skills/`, `just write` finds `.agentrig` closed.

## Verification

- The three tests of the repairs fail on the code of 758879e and pass now; 217 affected tests and `just lint` pass.
- The script of the second review shows findings 1 and 3 gone on the built program.
- Not done: the third review and the third comparison.

## Blockers

- AC6 needs the user to remove the section «Rust 1.100» from AGENTS.md and CLAUDE.md; delivery waits for it.
- RIG-234 waits on its own branch for the user's answer about `Check: manual` on AC4.

## Next action

Commit, then run review 3 and comparison 3 with new agents.
