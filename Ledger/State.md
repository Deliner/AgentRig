# State

## Focus

RIG-216 VAC: AC2, AC3 and AC7. A catalog command declares its writes (`writes`, or a path program's operands), the hook
names only their shell routes' skills, and a run the agent requests cannot write other shell route paths unless the
command is read-only, marked `own_sandboxes` or the program has its own `access` (D254).

## Workspace

Branch: feature/RIG-216-skill-read
Revision: da310a8b0a02da5742ea034d6b1176b92e575f51

Untracked Backlog cards RIG-218, 219, 220, 221, 226 and 227 are unrelated and stay unstaged.

## Progress

Runner, sandbox, hook, settings fields, guide, decision D254 and tests are written. The repository commands.yaml is
unchanged: the installed runtime refuses the new fields.

## Verification

`just test` passed for command_runner:: (37, last run), agent_hooks:: (60), project_ (133) and change_delivery:: (59);
candidate lint, rustfmt and the memory check pass. Linux bwrap arguments are not run here.

## Blockers

None.

## Next action

Commit through the gate; then record all acceptance in the card, propose the pin and ask the user for `! just master`.
After the pin mark `test`, `candidate` and the commands that start sandboxes `own_sandboxes` in commands.yaml.
