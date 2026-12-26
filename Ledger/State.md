# State

## Focus

RIG-248: the test of I023 compares every setup file byte for byte, except the settings modules `.agentrig/*.yaml`.

## Workspace

Branch: feature/RIG-248-compare-setup-byte-for-byte
Revision: 87b2f729e6d854d182da4464412c9c293a1db0a0 is its base; this commit is its first.

## Progress

- `tests/rig.rs` reads every file as lines or bytes, compares the order of lines, looks at the root path `just`, and
  normalizes only YAML files directly under `.agentrig`.
- `rig_differences.yaml` got two entries: the DECISION marks of the rig's hooks, and the final newline that `init`
  leaves out of `.claude/settings.json` and `.codex/hooks.json`.
- I051 is new: the comparison names every changed file and path that the list does not allow.

## Verification

- Both tests of `tests/rig.rs` pass; `just lint` is silent.
- Eight weakened comparisons (binary, comments, indentation, blank lines, root `just`, order, modules, list) each make
  the test of I051 fail: `.tmp/RIG-248/mutate.py`.

## Blockers

None.

## Next action

Have a new agent review the branch, compare the scenarios with the tests, deliver the card, pin and merge. The report
asks the user about the missing final newline. Then RIG-249.
