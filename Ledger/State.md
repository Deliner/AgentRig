# State

## Focus

RIG-207, VAC 9: repair what the seventh review of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: 5b4e43895e7e7bdc53ad16b6b518b3d30b7f16f4 (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- A directory without SKILL.md among the project skills is an error only when it holds Markdown at some depth; a cache,
  a hidden file or an empty directory that Git leaves of a removed skill no longer stops `git switch`.

## Verification

- The new test fails on the source of 5b4e438 and passes now; 49 tests of skills and `just lint` pass.
- The script of the seventh review shows the broken switch on 5b4e438.
- Not done: the eighth review.

## Blockers

- None. The user agreed on 2026-12-25 to `Check: manual` on AC4 of RIG-234; it is not written on its branch yet.

## Next action

Commit, run review 8 with a new agent, then write the results and deliver RIG-207; then RIG-234.
