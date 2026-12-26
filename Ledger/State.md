# State

## Focus

RIG-249: the architecture analysis knows every standard Rust attribute, bare and inside `cfg_attr`.
VAC: repairs after the second branch review and scenario comparison: what macro tokens hide, exact records.

## Workspace

Branch: feature/RIG-249-know-standard-attributes
Revision: 3ff27df0e0372ab321efcf9cda0a03765cfcb81f, before this commit.
Scratch files: `.tmp/RIG-249/` (break_code.py, `before/agentrig` of the base, `review/`, `review-2/`).
Findings on the next card that need the user: `.tmp/RIG-252/findings.md`.

## Progress

- In macro tokens a standard attribute hides only its own name; brackets are hidden only where they name lints or
  instruction sets, so `#[test(crate::b::value)]` of a foreign macro keeps its dependency.
- I057 and I058 record the rules with their limits; the README names both exceptions of `cfg_attr`.
- The tests cover more places of attributes, the test build of rustc and nested conditions.

## Verification

- `just test structural_lint`: 446 passed; `just lint` prints nothing.
- The new test failed on the code before the repair: the dependency in the brackets was lost.
- `break_code.py`: each deliberate break of the analysis fails the test it names.
- Not run: Linux; places of Windows and ARM attributes are not confirmed by the compiler here.

## Blockers

None.

## Next action

Commit, build the candidate into `.tmp/RIG-249/after/agentrig`, then a new branch review and a new comparison.
