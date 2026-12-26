# State

## Focus

RIG-249: the architecture analysis knows every standard Rust attribute, bare and inside `cfg_attr`.
VAC: repairs after the third branch review and scenario comparison: repetitions in an attribute of a macro.

## Workspace

Branch: feature/RIG-249-know-standard-attributes
Revision: 4109b49a56e320809e21868c6dfda329bb4d193d, before this commit.
Scratch files: `.tmp/RIG-249/` (break_code.py, acceptance.md as a draft of the results, `review-3/`).
Findings on the next cards: `.tmp/RIG-250/plan.md`, `.tmp/RIG-252/findings.md` (the second needs the user).

## Progress

- `content` in `extraction/rust/attributes.rs` reads the brackets of an attribute with each repetition unrolled once.
- The tests hold every lint attribute in a macro body, repetitions and a supported `cfg` under a condition.
- RIG-264 drafts the older error of the review: code in the brackets of an attribute outside macros is not seen.

## Verification

- `just test structural_lint`: 447 passed; `just lint` prints nothing.
- The new tests failed on the code before the repair.
- `break_code.py`: each deliberate break of the analysis fails the test it names.
- The scripts of the third review: the lost cycle is found again, every standard attribute in a repetition is clean.
- Not run: Linux; places of Windows and ARM attributes are not confirmed by the compiler here.

## Blockers

None.

## Next action

Commit, then a new branch review (`review-4/`) and a new comparison by new agents on the new head.
