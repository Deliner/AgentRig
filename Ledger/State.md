# State

## Focus

RIG-254, second VAC: `init` refuses a path that makes a line of the new instructions too wide for its own lint.

## Workspace

Branch: `feature/RIG-254-name-master-choices-and-project-skills`
Revision: `adbe67704595df5e2d8c30ec1cc3442cc724921a`, the reviewed text change; branch point
`3be66494566190c0887297b14f8216a3c23445bb`.

## Progress

- The review of `adbe677` proved one error of the branch: `init` accepted a `--service` of 104 to 112 characters and
  the new project failed its rule `markdown-width`. `guidance()` in `Project/project_setup/bundle/assembly.rs` now
  refuses such a path, and a `--skills` as long, before a file is written; the limit is `MARKDOWN_WIDTH` of `lint.rs`.
- The comparison of the scenarios asked for a Rust project in the test of I064: added.
- An older error, two spaces in a path that the text joins into one, is the draft RIG-266.

## Verification

- The new test in `Project/project_setup/initialization/tests/layout.rs` failed without the repair and passes with it.
- `just test` of the two changed tests, the defaults, the wizard and the comparison of `init` with the rig: passed.
- Not done yet: the second review of the whole branch and the second comparison of the scenarios.

## Blockers

None. RIG-252 waits for the user's yes to its corrected text; this card does not depend on it.

## Next action

Have new agents review the whole branch and compare the scenarios again, then archive the card.
