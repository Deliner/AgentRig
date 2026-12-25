# State

## Focus

RIG-239, VAC 6: repair the findings of the fourth review and of the fourth comparison of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00b727321bb4c2c662b1d751bdb7b44d9f.
- Revision before this commit: 22ab88382c1a2b470845126fbbe952351d84522f. The pin is 7841d61d.

## Progress

- Four findings are repaired: an arm `Err(error)` before `_` takes every error; `continue` and `break` with a label or a
  value end the turn of their loop; each write needs its own sync, not only the last one; the rule descriptions name
  `write`, `flush` and the turn of a loop.
- `file_calls/route.rs` tells whether one node can lead to a later one; `unsynced-rename` uses it for writes and syncs.
- A name bound by `for` or a closure hides an outer file; a read checked by `is_none()` that returns an error is clean.
- The tests of I030 and I034 check a bare statement and the line of every finding. The skills name the rare forms.

## Verification

- Tests of the three rules, `just lint` and candidate-lint pass; the samples of three reviews give what is expected.
- Not run yet: the gate of this commit.

## Blockers

None.

## Next action

A fifth review and a fifth comparison by new agents, then results, archive, pin and `just feature-merge`.
