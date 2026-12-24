# State

## Focus

RIG-235, structure of a Rust project. VAC: the card is limited to the structure, as the user confirmed in chat.

## Workspace

Branch: feature/RIG-235-structure-rules
Revision: 408bbff

## Progress

- Committed: the kinds entry-code, program-root and tests-in-product; the entries of the rig as tables of contents.
- This VAC holds the rewritten card, results/roles.md with the material on module roles, results/questions-8.md, and
  the blind readings, which the user moved into results/readings/.

## Verification

- 408bbff passed the commit gate.
- No product code changes in this VAC.
- Not compiled here: Project/command_runner/sandbox/linux.rs, since this machine runs macOS.

## Blockers

None. The roles of modules stay undecided by the user and outside this card.

## Next action

1. Pin the runtime with `just propose-pin HEAD` and commit the pin; the first attempt only met an unclean tree.
2. Enable the three rules in .agentrig/lint.yaml and in `cataloged` of Project/project_setup/bundle/lint.rs.
3. Dissolve Project/shared (AC2, AC12), then skills (AC1, AC10), decisions, instructions and glossary (AC13).
   The exceptions of D106 and D109 lie in Project/shared, so moving them needs `! just approve` again.
