# State

## Focus

Maintenance in the branch of RIG-235: the pin that puts the hook with the allowed `Workflow` tool to work. In parallel
the audit of the rig's code by many agents. Both are the user's requests.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: 2525fdd38f9f9294512df6a321d786a5281e8a67
Uncommitted: `tooling/distribution/stable.txt`, moved from `1749b80` to that revision.

## Progress

- `2525fdd` lets `Workflow` and `StructuredOutput` through; `just propose-pin HEAD` installed and pinned it.
- Audit: brief, 106 tasks, results and `status.py` are in `.cache/audit`, ignored by Git. 16 agents were started: 10
  results are written, not yet verified by others, and 5 agents still run. The other tasks go through `Workflow`.
- `sandbox-a` was stopped by the safeguards of the model and has no result. `t-bypass-shell`, `t-bypass-edit` and
  `t-bypass-gate` are held back for the same reason. The user is told; these gaps go in the report.

## Verification

- The branch gate of `propose-pin`: every check passed.
- A trial workflow after the pin: its agent returned a structured result, and the hook refused its direct shell command.

## Blockers

None.

## Next action

Wait for the audit agents, merge the findings, have other agents verify them and report. The user has not yet answered
whether AC5 of RIG-235 also closes the `Path` methods that reach the disk, and whether RIG-237 becomes a card.
