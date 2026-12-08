# State

## Focus

RIG-214: third VAC converts the rig registry to the new format and pins the runtime that checks it.

## Workspace

Branch: feature/RIG-214-live-decisions
Revision: ca0b3c75442773e3b6fe755420bba9aaf6e58b07

## Progress

Records, indexes, invariants (two reissued as I024 and I025), code marks, oracles, examples and standards files are
converted.

## Verification

Staged checks passed for ledger, rustfmt, rust-test, typos, ruff-format, ruff, mypy and vulture. Lint fails only on
the length of AGENTS.md; its shorter text is proposed and not yet approved.

## Blockers

The proposal of AGENTS.md and CLAUDE.md in .cache/runtime/proposal waits for the user's `! just approve`.

## Next action

After the approval, stage both files, commit, run `just run propose-pin -- HEAD` and commit the pin with State.
