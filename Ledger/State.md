# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twentieth VAC: repair what the nineteenth review proved, together
with the rest of the drafts RIG-284, RIG-285, RIG-286, RIG-287. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: ad95e1e91223824b0ec60b6e7bb96fb775cbdd52
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- Every place that may give a name is one reading with its strength (`resolution/resolved/readings.rs`); a ban and an
  edge ask the same readings, so the order of two `*` and the alphabet no longer decide.
- A ban on a whole module or enum speaks at the `use` line where a block and the file both only guess the name.
- A name given in some builds only, in a block or a file, leaves the standard one judged too, also one named as a crate.
- `use tools::tools;` in a function, `extern crate core as std;` and crate names beside modules mean what rustc takes.
- A macro makes the names its rules write; long lists in macro text are read once.
- `extraction/rust` is split into `syntax/`, `standard_library/` and `macro_text/`.
- Known limits: two `*` of crates in one block or file, `#[cfg]` branches of one name; RIG-287 AC2 waits for RIG-274.

## Verification

- 329 architecture tests pass on the copy the change grew in; one row and one test came after, their files pass.
- 517 crates of the local registry: no crash; refusals 397117 before the branch, 308683 at ad95e1e, 308677 now, none
  new against ad95e1e.
- Random crates that rustc accepts: the wrong answers seen come from known limits, mostly `#[cfg]` branches.
- Unfinished: a run of about 400 breaks of the changed places. So far each unnoticed one changes no crate that
  compiles or only the words of a refusal, or got a test row; the last rows are not yet run against their breaks.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review20/), by the user's word. Clean:
acceptance, archive with the four drafts, pin, merge. A finding: repair it with a test and review again.
