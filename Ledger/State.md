# State

## Focus

RIG-235, repair of the gate errors 1-6 before the `lint` rules of the card. This VAC: error 4.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: 34af169d496b3c0795fd330737ec221f98cf127a
Uncommitted: the repair of error 4 with its tests, the decision D283 and the gate README.

## Progress

- The errors are numbered in the card's `results/meaning.md`. The user agreed to repair 1-6 in separate commits of this
  branch and to leave 7. Errors 1 and 2 are committed in 9781b6a, errors 3 and 6 in 34af169.
- Error 4: the record of a staged run also holds the links and `.gitattributes` files of its tree. Recorded times apply
  only when these and the tree path are the recorded ones; otherwise every file gets the current time.
- D283 restricts D160 the way D161 does and is marked in `gate/staged.rs` and in its two tests.
- An older runtime cannot read the nested record and the reverse, so after a switch the next staged run builds anew.

## Verification

- `change_delivery::gate::`: 25 tests passed. The two new ones failed on the earlier code: the old build was accepted
  after a moved link and after staged attributes.
- `f2_symlink.sh` and `f8_exports.sh` of `.cache/review/scripts` on the candidate: both forms of error 4 are judged
  right; the runtime from before the card still accepts the old build.
- Candidate lint, rustfmt and the ledger check: no findings.

## Blockers

None.

## Next action

Error 5: skipped `tools` as selective evidence, the README sentence about checks that run in full, and a note of the
repairs in `results/meaning.md`. Then the whole matrices of `.cache/review/scripts`, then the report to the user; no
`lint` rule of the card is written before that.
