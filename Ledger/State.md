# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Eighteenth VAC: repair what the seventeenth review proved, together
with the rest of the drafts RIG-284, RIG-285, RIG-286, RIG-287. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 1e941dc1b282994bcb5364f427948a17bfe083d2
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- Only an item of a block declares a name there; a `*` of an inner block goes before outer imports.
- `T::name` stands for every bound of the type; a path through `Self` is read where the type is written.
- A ban sees a name of an external `*` only where nothing else gives it; renamed and conditional crates are known.
- `crate::name!` of an exported macro belongs to the root; a macro of a local crate the root opens is not its own.
- A closed import counts where a file below enters it, and only a module that sees it enters it.
- Branches of code no valid crate needs and two tests no break makes fail are removed.
- RIG-287 AC2 asks for the message of RIG-274 AC1; that stays with RIG-274.

## Verification

- 278 architecture tests pass on the copy the change grew in; `just lint` on the repository: clean.
- Every break of the changed places fails a test, except two in code older than the branch.
- 517 crates of the local registry: no crash; refusals 397117 before the branch, 321945 at 1e941dc, 308647 now.
- 4600 random crates against 1e941dc: the compiling ones that differ are right now. 620 more judged by `rustc`: two
  wrong, both known as the limit on `#[cfg]` branches read together.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review18/), by the user's word. Clean:
acceptance, archive with the four drafts, pin, merge. A finding: repair it with a test and review again.
