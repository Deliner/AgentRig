# State

## Focus

RIG-235, trial of a new reader: its outcome is recorded and waits for the user's reading.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: 870c8af0dd997597a3b689d27718b3bf8dfe3bf0
Uncommitted: this State and the two new sections of the card's `results/meaning.md`.

## Progress

- The gate conversion is committed as 870c8af.
- A new agent read `git diff ef6b2d4 870c8af -- Project`: no error came with the change, seven are older. The table, the
  cost, the assignment and the places where the standard is unclear are in `results/meaning.md`.
- None of the seven is repaired. Its scripts and a trial patch for the first two lie in `.cache/review/scripts`, outside
  Git, with the runtimes `.cache/agentrig-before` and `.cache/agentrig-after`.

## Verification

- Commit gate of 870c8af: all checks passed, 738 Rust tests.
- All seven errors repeated on both runtimes when their scripts were run again; the trial patch refuses the broken code
  of the first two.

## Blockers

None.

## Next action

Show the user the converted gate and the outcome, and ask whether to repair the errors before the `lint` rules of the
card. RIG-237 and the gap of AC5, methods of `Path`, need the user's word too. No `lint` rule is written before it.
