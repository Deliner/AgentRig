# State

## Focus

RIG-207, project skills. VAC 1: a project keeps its own skills in `.agentrig/project-skills/`, each with its paths.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: dd061e71be579493ea5f9fa4598c74203ca9acff

## Progress

- Loading turns the frontmatter `paths` of each project skill into a blocking edit route (D298).
- AC1 to AC5 are covered by I036 to I040; the section «Rust 1.100» is the project skill `rust-1-100`.
- RIG-234 stands finished on its own branch and waits for the user's answer on its AC4.

## Verification

- `just lint` is clean; the 217 tests of the changed directories passed before the invariant marks were added.
- The commit gate has not run yet.

## Blockers

- AC6 wants the section «Rust 1.100» out of AGENTS.md and CLAUDE.md, which agents may not change in mode master. The
  card stays undelivered until the user changes both files; the test of AC6 then also checks that the section is gone.

## Next action

Commit, then have a new agent review the branch and another compare the scenarios of AC1 to AC5 with their tests.
