# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-second VAC, by the user's word: every error the four agents of
review round 22 proved is repaired in this branch, old ones too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 717d5f619b2b51aa323c494ef7620ce53238eff1
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- `crate_survey/` finds the conditions and the files of a crate by the walk that also resolves names, in the order of
  the text; `crate_database/build_conditions` and `reached_files.rs` are gone. Builds are chosen anew while conditions
  appear; a line that no build holds is incomplete, in the gate too.
- A name in a macro body that the calling file gives counts at the call; names of the crate stay at the body. A facade
  before generated code answers for what it opens. `<Type>::name` is read as `Type::name`.
- An import of an own crate that the engine cannot resolve hides the name of the prelude; one of an outside crate does
  not. A name that two outside `*` may give stays unknown on purpose, as before the branch.
- The order of findings no longer depends on the run: modules, calls of macros and files are walked as written.
- Drafts done by their criteria: RIG-264, 267, 269, 270, 271, 273, 275, 276, 278, 279, 280, 282, 283, 285, 286; done
  with a remark: 277, 284, 287; still open: 265, 268, 272, 274, 281 (.tmp/RIG-252/STATUS-32.md).

## Verification

- The whole suite passes on this change: 1281 tests in three runs of `just test` by groups.
- 517 crates of the local registry: no crash, 1040 s of program time; the differences to 717d5f6 are read and explained
  (.tmp/RIG-252/STATUS-37.md). 1927 small projects: 6 differ from 717d5f6, all six are right now.
- The candidate lints AgentRig 30 times and TinyWings 6 times: always one answer, without a finding.
- `lint` of TinyWings: 14.5 s and 2.03 GB; of AgentRig: 6.4 s and 620 MB. `lint-edges` of
  `Project/structural_lint`: 5.1 s and 612 MB. zerocopy, the heaviest crate: 91 s and 3.4 GB.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review23/), by the user's word. Clean:
acceptance, archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
