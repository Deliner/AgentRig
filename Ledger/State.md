# State

## Focus

RIG-249: the architecture analysis knows every standard Rust attribute, bare and inside `cfg_attr`.
VAC: repairs after the first branch review and scenario comparison: attributes in macro tokens, stronger tests.

## Workspace

Branch: feature/RIG-249-know-standard-attributes
Revision: 9d413ee18602b70bb74f27c387ad257b799c1a37, before this commit.
Scratch files: `.tmp/RIG-249/` (break_code.py, probe.py, `before/agentrig` of the base, `review/` of the reviewer).

## Progress

- Macro tokens read an attribute through `Attribute`, the reader of items; `references` tells what stays visible.
- The rule of standard attributes is recorded anew as I056 with its two limits, `cfg` and `path`.
- The README names both exceptions of `cfg_attr`: a module path and a test mark.

## Verification

- `just test structural_lint`: 444 of 445 passed, one refused a README line too wide; with the line wrapped
  `just test structural_lint::tests` passes 149 and `just lint` prints nothing.
- The two new cases failed on the code before the repair: the hidden entry bypass, `rustdoc` and `arm` in a macro.
- `break_code.py`: each deliberate break of the analysis fails the test it names.
- Not run: Linux; places of Windows and ARM attributes are not confirmed by the compiler here.

## Blockers

None.

## Next action

Commit, build the candidate into `.tmp/RIG-249/after/agentrig`, then a new branch review and a new comparison.
