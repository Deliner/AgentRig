# State

## Focus

P205 (B209, D242, D244), R2b: `init` requires `--key KEY` and refuses without it before writing, and `key` is a
required field of `.agentrig/project.yaml` without a default, which the card check reads directly (AC1). D244 records
that the oracle tests of I020 and I022 pass `--key RIG`; their predicates do not change.

## Workspace

Branch: feature/RIG-209-one-card-per-task. Revision: bfc117b90c060ea29d1f02ce832b21d27cb3170d plus the R2b diff and the
new `Ledger/Decisions/244.md`. The installed runtime is c60786d; the candidate is built from this branch.

## Progress

- config.rs holds `key: Key` without a serde default and no longer has `queue_key()`; cards.rs reads
  `context.config.key`.
- template.rs refuses a missing `--key` in `config()` before writing; its usage, the help in main.rs and a wizard
  question name the key.
- The init calls of the tests and fixtures pass `--key RIG`, and the agent_hooks helper adds it; the layout test also
  refuses an init without a key, settings.rs refuses a `project.yaml` without `key`, and the cards test of a missing
  key is deleted, since a configuration without the key no longer loads.
- README.md, project_setup/README.md and the examples (with `--key DEMO`) name the key; `Invariants/022.md` names the
  init with the key, and D244 links the two marked tests, I020, I022 and D242.

## Verification

- `just run rustfmt`, `just run lint` and `just check --only memory` pass.
- The focused tests of project_setup, project_config, project_memory, agent_hooks, shared::testing and cli_dispatch
  pass, 175 tests; the rustflags init test passed only after it got `--key RIG` as well.

## Blockers

- P201 waits for the user's decision on its AC2; P206 waits for P205.

## Next action

Commit R2b through the gate; then `just propose-pin HEAD` under the user's consent and the migration (AC8) in the
commit of the pin.
