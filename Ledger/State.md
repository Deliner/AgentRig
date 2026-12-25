# State

## Focus

RIG-207, VAC 5: the section «Rust 1.100» left the instructions of the rig, and a test holds AC6.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: a17465b2653a79094e1c3db7039a24d149de082f (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- The user removed the section from AGENTS.md and CLAUDE.md; both files stay the same text.
- I041 with its test: the project skill for Rust holds the whole list, comes with Rust files and not with a card, and
  neither file of the instructions holds the section.

## Verification

- 40 affected tests and `just lint` pass; the files of a17465b hold the section, which the new check refuses.
- Not done: the fourth review and the fourth comparison.

## Blockers

- The commit of AGENTS.md and CLAUDE.md needs `! just approve` of the user.
- RIG-234 waits on its own branch: the user agreed on 2026-12-25 to `Check: manual` on AC4, it is not written yet.

## Next action

After the approval commit, then run review 4 and comparison 4 with new agents, write the results and deliver.
