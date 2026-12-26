# State

## Focus

RIG-248: deliver the card after its last review.

## Workspace

Branch: feature/RIG-248-compare-setup-byte-for-byte
Revision: 731d8c51a5604a54eb8c09b52abab9dfce44d751 is the third commit; the base is 87b2f729.

## Progress

- The card lies in the archive with its acceptance, the answer of the review and the section Defect.
- The draft RIG-262 no longer says that the gate accepts a root path `just`, nor that its second way never needs an
  approval.
- The draft RIG-263 records that `init` and `sync` leave out the final newline of two settings files of the agents.

## Verification

- The third review of the whole branch found no error in code or tests of 731d8c51; only cards changed since.
- The third comparison of scenarios with tests: each row of AC1 and AC2 has a check with the same values.
- Both tests of `tests/rig.rs` pass at 731d8c51.

## Blockers

None.

## Next action

Pin the accepted head with `just propose-pin HEAD`, commit the pin and run `just feature-merge`. The report asks the
user about the final newline and names the open questions of RIG-262. Then RIG-249, whose trial, draft code and tests
lie in `.tmp/RIG-249/`; findings for RIG-250 lie in `.tmp/RIG-250/findings.md`.
