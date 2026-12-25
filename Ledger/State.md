# State

## Focus

RIG-247, third VAC: repair of what the second review, of a3a0a4a, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: a3a0a4a57d5db59b82795409ec793a5c137a194c before this commit.

## Progress

- `init` leaves the files in `.tmp/` out when it reads the project, since its own line hides them; before, it wrote
  settings that `config-check` refused at once.
- `init` refuses `--service` and `--skills` inside `.tmp/` or `.cache/`, which Git does not store. For `.cache/` the
  error is older than the branch.
- The clone test hides `.cache/` through one personal ignore file, which also shuts out the rules of the machine.

## Verification

- The tests of both errors in `init` failed before the repair. After it 64 tests pass: init, clone, wizard, oracles.
- With the appended line switched off on purpose, the tests of I049 and I050 fail; the code is restored.
- The reviewer's trials repeated: `config-check` gives 0 after `init` in every order.
- `just lint` passes. The full suite did not run.

## Blockers

None.

## Next action

Third review of the branch and the comparison of the scenarios, then `results/`, `Invariant:` lines, Defect, archive.
