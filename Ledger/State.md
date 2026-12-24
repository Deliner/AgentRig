# State

## Focus

RIG-235, structure of a Rust project. VAC: every directory entry of the rig is only a table of contents (AC3).

## Workspace

Branch: feature/RIG-235-structure-rules
Revision: e49eae26f18785a8f000088605526de310ddf53e
Outside the commit: the rewritten card RIG-235.md and new results/roles.md, results/questions-8.md.

## Progress

- Done before: the kinds entry-code, program-root and tests-in-product with skills and tests, not yet cataloged.
- This VAC moves the code of 34 entries into files named by meaning and updates their architecture.yaml contracts.
- New groups: agent_hooks/client_protocol, command_runner/jobs/stored_jobs, languages/rust/justified_sites.
- The compaction text for a merge now lies in shared/mods/self-compact/merge-instruction.txt.
- The path in the D279 test and the exception links of D092, D106, D109 and D156 follow the moved code.
- The user approved the four moved lint exceptions with `just approve`.

## Verification

- All 861 library tests ran in four parts: one failed on that stale path and passed after the repair.
- The three new rules report nothing on the rig (.cache/rig235/probe.yaml).
- Candidate lint reports only the size of Ledger/Plan/RIG-235/results, which counts the uncommitted files.
- Not compiled here: Project/command_runner/sandbox/linux.rs, since this machine runs macOS.

## Blockers

- The card commit: results/ holds 17 files of 15 allowed; the user has to move blind-*.md into results/readings.

## Next action

1. Pin the runtime with `just propose-pin HEAD` and commit the pin.
2. Enable the three rules in .agentrig/lint.yaml and in `cataloged`.
3. Dissolve Project/shared (AC2, AC12), then skills (AC1, AC10), decisions, instructions and glossary (AC13).
