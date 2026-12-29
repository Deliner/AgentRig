# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-fifth VAC, by the user's word: what the four agents of review
round 25 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 716a29538fcbdd9c0e65f0c52a4ef4ecdf1e2171
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- 24 findings: 21 are repaired, three are written down as limits in the README of the architecture directory (in the
  text of a foreign macro: a declared type hides its name in the block, a word before `=>` and a serde path are unread).
- A path in a serde string is read like a path in code, with type arguments too. An outside parent of an own trait
  gives an own dependency only when the name can come from nowhere else.
- `use` lines that come back in a circle take the name from the `*` beside them. The gate joins the packages of a
  workspace as cargo does, and a `.rs` file that is no text stops nothing.
- 24 rules that no test held have one now; switching each rule off fails a test.
- New files: `cargo_layout.rs`, `unlisted_items.rs`, `standard_attributes.rs`, tests `chosen_names.rs`,
  `lines_of_use.rs`, `joined_packages.rs`.
- The user limited the load of this project to four cores and the size of its folder: .tmp/RIG-252/LIMIT.md.
- Notes for a continuation: .tmp/RIG-252/STATUS-42.md to STATUS-44.md.

## Verification

- The whole suite passed: 1373 tests in three runs of `just test` by groups; the commit gate runs the affected groups.
- 517 crates of the local registry: no crash; every difference is a lost dependency of a name below `Self` or a type
  parameter. The lines were sorted by script, those that look doubtful were read (STATUS-44.md).
- The scripts of the reviewers were repeated: every changed answer is an expected repair or a known limit.
- Instructions of `lint` beside 716a295: rustls and wasmparser equal, objc2-foundation 12 % more.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review26/), by the user's word. Clean:
acceptance, archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
