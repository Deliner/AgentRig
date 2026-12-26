# State

## Focus

RIG-249: the architecture analysis knows every standard Rust attribute, bare and inside `cfg_attr`.
VAC: one reader of an attribute, a table of the standard names, tests of the three criteria.

## Workspace

Branch: feature/RIG-249-know-standard-attributes
Revision: cb8cda67f14806fc8457c489d3f773751ba66836, the branch point, before this commit.
Scratch files: `.tmp/RIG-249/` (trial.py, probe.py, break_code.py, `before/agentrig` of the base).

## Progress

- `attributes.rs` reads an attribute from its tokens, in its own brackets and inside `cfg_attr`.
- `standard_attributes.rs` holds the names of the Rust Reference 1.100.0 and the three tool prefixes.
- A module `path` under a condition is refused with its cause; I054 and I055 record the rules.

## Verification

- `just test rust_resolution::attributes unopened_pub`: 22 passed; `just lint` prints nothing.
- 13 deliberate breaks of the analysis each fail the test of I054 or I055.
- trial.py on the candidate: every standard attribute that rustc accepts leaves no finding.
- Not run: Linux; a proc-macro crate that rustc accepts.

## Blockers

None.

## Next action

Commit, copy the candidate to `.tmp/RIG-249/after/agentrig`, then the branch review and the scenario comparison.
