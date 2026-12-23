# State

## Focus

RIG-235, repair of the gate errors 1-6 before the `lint` rules of the card. This VAC: the pin that puts the repaired
gate to work in this repository.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: 1749b80c0979a5cbf3f309e299e97f2546f89cf0
Uncommitted: `tooling/distribution/stable.txt`, moved from `f55dd78` to that revision.

## Progress

- Errors 1-6 are repaired: 1 and 2 in `9781b6a`, 3 and 6 in `34af169`, 4 in `a34ae55` with D283, 5 in `1749b80`. Error 7
  stays by the user's word.
- `just propose-pin HEAD` installed that revision and pinned it. This commit is the first one the repaired gate judges.

## Verification

- The branch gate of `propose-pin`: every check passed, `tools` too, with 746 Rust tests.
- The candidate's `check --staged` on this repository: every check passed, 20 s with all builds anew.

## Blockers

None.

## Next action

Report to the user with one question that decides the next VAC: whether AC5 also closes the `Path` methods that reach
the disk without naming `std::fs`, such as `exists` and `is_file`, about 30 calls in the rig. After the answer, the
`lint` rules of the card. Whether RIG-237 becomes a card is a later question.
