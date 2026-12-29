# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-fourth VAC, by the user's word: what the four agents of review
round 24 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 7bcf421eb5ee78c1d401739bfaa78e37b6ef1b6e
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- 26 findings are repaired, each with a test except two repairs that only save time. A run over 517 libraries in their
  own layout showed seven more faults, three of them made by these repairs; they are repaired with tests too.
- A name below `Self` or a type parameter is asked of every trait that bounds it. A `use` line passed twice is a circle
  only when nothing was consumed between. An own item leaves no room for a namesake of another crate beside it.
- The builds follow the systems and environments of the targets of `rustc`; conditions of known macros such as `cfg_if!`
  are read, and equal conditions are stored once.
- New files: `outside_names/rival_items.rs`, `build_conditions/known_macros.rs`, `project_setup/tests/test_forms.rs`.
- Drafts RIG-294 (an error of rust-analyzer beside `include!`) and RIG-295 (a false finding of `partial-impl`) are new.
- Notes for a continuation: .tmp/RIG-252/STATUS-39.md and STATUS-40.md.

## Verification

- The whole suite passed: 1346 tests in four runs of `just test` by groups; the commit gate runs the affected groups.
- 517 crates of the local registry: no crash; the differences to 7bcf421 are read and explained (STATUS-40.md). After
  that run one search became linear and three lines got plainer spellings; the suite above ran after them.
- The scripts of the reviewers of round 24 were repeated: every changed answer is an expected repair or a known limit.
- The program lints AgentRig 12 times and TinyWings 6 times: always one answer, without a finding.
- Processor time of `lint`: portable-atomic 21 s (over 300 s before), objc2-foundation 48 s (66 s before).
- `lint` of TinyWings beside 7bcf421 on a busy machine: 23 s against 19 s, 1.9 GB; `lint` of AgentRig: 10 s.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review25/), by the user's word. Clean:
acceptance, archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
