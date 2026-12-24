# State

## Focus

RIG-235, structure of a Rust project. VAC: enable entry-code, program-root and tests-in-product in the rig and in init.

## Workspace

Branch: feature/RIG-235-structure-rules
Revision: 32d8398

## Progress

- The three rules stand in .agentrig/lint.yaml at level error and are cataloged for new projects.
- The Clippy scaffold test expects entry-code for the function it writes into lib.rs.

## Verification

- Candidate lint of the rig reports nothing; lint-config-check passes with the installed runtime 0bbe00c.
- Tests passed: project_setup (95); structural_lint, cli_dispatch, project_config and project_memory (466).

## Blockers

None.

## Next action

1. Dissolve Project/shared (AC2, AC12): every part gets a place named by its meaning, `shared` joins the refused
   names, test helpers go to Project/tests. The exceptions of D106 and D109 move too and need `! just approve`.
2. Skills (AC1, AC10), then decisions, instructions, READMEs and glossary (AC13; the user approves glossary texts).
