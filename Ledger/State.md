# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Nineteenth VAC: repair what the eighteenth review proved, together
with the rest of the drafts RIG-284, RIG-285, RIG-286, RIG-287. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 917dad58795092b32f655e75c2e1b8fde3c49412
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- A `*` of a crate in a block takes no name that the file gives; both guesses are asked by a ban and an edge.
- `extern crate X;` in a function names that crate there; a second name of a crate holds only where it is written.
- A ban follows a name through every crate that may give it, by its kind, and stops where a crate surely gives it.
- Only a macro that the block calls makes a name there; a word handed to it may be a declaration.
- An own exported macro counts on the entry of the directory that declares it, no longer on the crate root.
- A `use` of a block is entered when a path goes through its module; names repeated in one block are followed once.
- Known limit: a `*` of a block that starts from another `*` or a renamed module of the same block is refused.
- RIG-287 AC2 asks for the message of RIG-274 AC1; that stays with RIG-274.

## Verification

- 297 architecture tests pass on the copy the change grew in; `just lint` on the repository: clean.
- Every one of 108 breaks of the changed places fails a test or never ends.
- 517 crates of the local registry: no crash; refusals 397117 before the branch, 308647 at 917dad5, 308683 now. The 38
  new ones, all in cranelift-codegen, come only from the tolerant trial build.
- 7500 random crates; where `rustc` judged, the wrong ones come from known limits, mostly from `#[cfg]` branches.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review19/), by the user's word. Clean:
acceptance, archive with the four drafts, pin, merge. A finding: repair it with a test and review again.
