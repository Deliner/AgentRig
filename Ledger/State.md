# State

## Focus

RIG-254, third VAC: `init` checks the finished instructions against both limits lint holds for AGENTS.md.

## Workspace

Branch: `feature/RIG-254-name-master-choices-and-project-skills`
Revision: `4e735e00ec7cdd659ccfdf3a5ec196bec6307c9a`, the head of the second review; branch point
`3be66494566190c0887297b14f8216a3c23445bb`.

## Progress

- The second review proved that a long `--service` of short words gave a Rust project an AGENTS.md of 71 nonblank lines.
  `instructions()` in `Project/project_setup/bundle/assembly.rs` now builds the whole text, the Rust section too, and
  `ensure_instructions_fit()` in `lint.rs` refuses it over `MARKDOWN_LINES` or `MARKDOWN_WIDTH`.
- The second comparison: no scenario lacks a check, but the cancelled rule before I065 claimed a true path for every
  service directory. I065 leaves unusual spaces out and its test puts the rig's skills in `guides`.
- The draft RIG-266 names tabs and no-break spaces beside two spaces in a row.

## Verification

- The changed test in `Project/project_setup/initialization/tests/layout.rs` failed without the repair, at the long
  path of a Rust project, and passes with it, also with a path of 103 Cyrillic letters.
- `just test project_setup::initialization project_setup::tests::defaults project_setup::rust`: passed.
- Not done yet: the third review of the whole branch and the third comparison of the scenarios.

## Blockers

None. RIG-252 waits for the user's yes to its corrected text; this card does not depend on it.

## Next action

Have new agents review the whole branch and compare the scenarios again, then archive the card.
