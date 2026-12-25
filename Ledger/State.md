# State

## Focus

RIG-207, VAC 2: repair what the first review and the first comparison of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: 97344dee007bd4956775bffe499978f069e0234a (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- The routes of project skills live in the loaded context, no longer in the stored settings: `just sync` had written
  them into `hooks.yaml`, after which the configuration did not load.
- Every visible entry of `project-skills/` must be a real directory with a `SKILL.md`; others were skipped silently.
- A project without own skills loads although its directory of rig skills is missing.
- A name that differs from a skill of the rig only in case is a clash.
- Tests of I036, I038, I040 and of the Rust skill follow the scenarios more closely.
- Left as D288 decides: on Linux in slave, without `project-skills/`, `just write` finds `.agentrig` closed.

## Verification

- The four tests of the repairs fail on the code of 97344de and pass now.
- 215 affected tests and `just lint` pass; the scripts of findings 1 and 3 pass on the built program.
- Not done: the second review and the second comparison.

## Blockers

- AC6 needs the user to remove the section «Rust 1.100» from AGENTS.md and CLAUDE.md; delivery waits for it.
- RIG-234 waits on its own branch for the user's answer about `Check: manual` on AC4.

## Next action

Commit, then run review 2 and comparison 2 with new agents.
