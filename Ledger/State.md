# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-third VAC, by the user's word: what the four agents of review
round 23 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: ae36875e3ca92a5b636a7f4b24f64d04b3c505d1
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- 32 findings: one refuted by D141, one is an error of rust-analyzer and stands in the limits of the README (a module
  file declared by a macro beside `include!`), the rest is repaired with tests.
- A conditional line is known by its place, the calls that lead to it and its own condition; macros are looked for again
  until nothing new appears; a module in the text of a foreign macro is told as unread.
- `external.rust` holds `std`, `core` and `alloc` again when a path names them; a ban on a whole crate of the language
  speaks of written paths only.
- An unknown attribute on an item that a foreign macro takes is not told, since it may belong to that macro.
- `system_access/panic_text` is new: `parallel_map` and `command_runner/jobs` share it.
- Two errors of these repairs were found on real crates and repaired before this commit (libm, jni-sys).
- Known and not repairable here: an endless macro with two calls hangs rust-analyzer; `rustc` refuses such code.

## Verification

- The whole suite passed: 1315 tests in three runs of `just test` by groups. After that one search was made faster; the
  393 architecture tests passed again, and the commit gate runs the affected groups.
- 517 crates of the local registry: no crash; the differences to ae36875 are read and explained
  (.tmp/RIG-252/STATUS-38.md). 1927 small projects: 4 differ, all four are right now.
- The program lints AgentRig 12 times and TinyWings 6 times: always one answer, without a finding.
- `lint` of TinyWings: 16.5 s (14.5 s before; the modules are now numbered in one order), 1.98 GB; `lint` of AgentRig:
  8.2 s, 630 MB.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review24/), by the user's word. Clean:
acceptance, archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
