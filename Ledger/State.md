# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Thirty-sixth VAC: working code kept under `tests/` links own crates in
a circle, and the acceptance of the card is written. Last card of the set.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 879410795c3cf45257fb76e1db6801e8c83cf94a
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- A new agent read 8794107 above all in what changed after 4c56fcf. It proved two errors.
- A correct circle of three own crates was refused when a link lay in a file under `tests/` that working code opens;
  before the branch it passed. Repaired: only a mark in the code makes a mention of a crate a test one, not the folder.
- `use n::{self}` is counted on a function of the same name behind a foreign macro: draft RIG-301, by the word of the
  user that only errors of real code, of the card or worse than before the branch are repaired here.
- A skill read right after a compaction is forgotten by the hook: draft RIG-300.
- The card has its invariants and the section Defect; results/acceptance.md is written.
- Commits are made on wrx-lab and come here by `just run wrx-fetch`; the commands `wrx`, `wrx-copy` and `wrx-fetch` stay
  uncommitted in .agentrig/commands.yaml.
- Notes for a continuation: .tmp/RIG-252/HANDOFF.md and HANDOFF-summary.md.

## Verification

- All tests of the architecture pass on wrx-lab, 509; the new one fails without the repair.
- 300 circles of three crates checked by rustc: no wrong answer. The rig's own lint is clean.
- Cost: a ring of 20 crates closed by tests under `tests/` takes 33.5 s and 4.5 GB, before 8.5 s and 1.3 GB.

## Blockers

None.

## Next action

The same agent reads this repair, for the merge needs an answer on the last content. Then results/review.md, archive,
pin and merge.
