# State

## Focus

RIG-216 AC10: any program runs through `just read` and `just write`; the sandbox refuses what the agent may not change
(D252, D253). Mode master.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: 92accd0bb9f71b52ab29bad14fdf1f8286bdb45b
Untracked Backlog cards RIG-218, 219, 220, 221, 226 and 227 are not part of this VAC and stay unstaged.

## Progress

Done in this VAC: `init` writes read and write without a program list; write runs refuse the closed files and `.git`,
foreground and background; the runtime records moved to `records/`, whose writers create it; texts, tests, D252 and
D253.

## Verification

The first commit gate failed one atomic_files test (301 passed) because `save_json` created parents; that function is
restored and `save_json_creating_parent` added. After it: candidate lint passed; the commit gate reruns the groups.
Linux bwrap arguments are not run here (B112).

## Blockers

None. The repository `.agentrig/commands.yaml` keeps its program lists until the pin, since the pinned runtime refuses
a command without them.

## Next action

Commit AC10. Then AC2 and AC3 (`writes` field, skill-route refusals), AC7, acceptance of all criteria, pin, trim
`.agentrig/commands.yaml` and the temporary entry of rig_differences.yaml, archive, `just feature-merge`. After the pin
mode reads slave until the user runs `! just master`.
