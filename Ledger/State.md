# State

## Focus

RIG-239, VAC 7: repair the findings of the fifth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00b727321bb4c2c662b1d751bdb7b44d9f.
- Revision before this commit: a2d8169969985a087a397d3d737dcc429070bbd3. The pin is 7841d61d.

## Progress

- Nine findings are repaired. The gate refuses a file whose groups select none of the tests its source runs.
- One search of `handle_binding.rs` tells whose name a handle is, for opened files, parameters and buffered writers.
- A guard of `match` binds no name; `error!` and a field `error` do not read the error; `else if let` meets its `Err`.
- Writes of a nested function are its own; a block leaves when every branch of its last `if` or `match` leaves;
  `break` leaves a labelled block.
- Requiring every test of the source was tried and dropped: it overrides the map a project declares on purpose.

## Verification

- Tests of the three rules and of the gate, `just lint` and candidate-lint pass; the samples of the fifth review give
  the expected verdicts; the settings of a copy of the rig stay valid.
- Not run yet: the gate of this commit.

## Blockers

None.

## Next action

A sixth review and a sixth comparison by new agents, then results, archive, pin and `just feature-merge`.
