# State

## Focus

RIG-209 (Ledger/Plan/RIG-209/RIG-209.md), VAC: a refused `init` creates nothing (AC1). Acceptance verification found
that `init --root MISSING` without `--key` or with `--key rig-1` created MISSING before it refused. The root is now
created only by `install`, after the options, the scaffold and the collision checks pass, as `init --interactive`
already did.

## Workspace

Branch: feature/RIG-209-one-card-per-task
Revision: 8f9eb8f1d712be7e10a1a07ec8325dd3e37f00bf
Changed: `project_root` in Project/cli_dispatch/main.rs resolves the root of `init` without creating it; `install` in
Project/project_setup/initialization/no_overwrite_init.rs creates it before writing; wizard.rs drops its own creation;
tests/layout.rs adds the command line test.

## Progress

- Earlier commits of this branch implement AC1–AC9 and move the rig memory to one card per task with the pin of
  15ec766 (8f9eb8f).
- This VAC: the fix and `init_creates_a_missing_root_only_when_it_accepts_the_key`, which runs the worker with
  `init --root BASE/missing/consumer` without a key and with `rig-1`, expects exit 2, the reason and no `missing`, then
  succeeds with `--key RIG`.

## Verification

- `just run test -- project_setup::initialization::tests:: cli_dispatch::`: 37 passed, the new test among them.
- The groups of the RIG-209 criteria (cards, plan, resume, pin, session memory, init, defaults, settings): 77 passed.
- `just run rustfmt` and `just run lint` pass.
- `just candidate init --root` into a missing scratch directory refuses without a key and with `rig-1` (exit 2) and
  leaves no directory; with `--key RIG`, also through the `/tmp` link, it creates the project with `key: RIG` and
  `Ledger/Backlog`, `Ledger/Plan` and `Ledger/Archive`.

## Blockers

- The pin: this VAC changes Project, and the consent record names P203, P205 and P206, which no longer lie in Plan/, so
  `just propose-pin HEAD` only prepares a proposal; the user's `! just approve` installs and pins it.
- RIG-140 waits for the user's AC2 decision (Ledger/Plan/RIG-140/results/delivery.md).

## Next action

Commit this VAC through the gate, run `just propose-pin HEAD`, record the acceptance of RIG-209 in its `results/`,
archive the card and merge once the pin is approved and committed.
