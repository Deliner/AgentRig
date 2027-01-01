# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Thirty-fourth VAC: what review round 34 proved to be worse than before
the branch is repaired. The user made this round the last one. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 4c56fcf7a850aa8ac40019940e72dc650c7c17ef
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- By the user's word only errors that occur in real code, break the card or are worse than before the branch are
  repaired now; the others become drafts, and the branch is merged.
- A crate whose root is test code keeps its links to the other crates of the project in a circle.
- A line `use c::{self}` in the text of a foreign macro no longer answers for the name it asks about, so the dependency
  and the ban are told as in code.
- A condition that no test held, on a named line beside a wildcard in a text, has a test.
- Drafts: RIG-298 (`use k::k` in the body of an own macro), RIG-299 (a long list in a macro call takes quadratic time;
  the cause lies in rust-analyzer, and fearless_simd has such a call), more forms in RIG-296 and RIG-297.
- Builds, tests and runs go to the computer wrx-lab, by the user's word: `just run wrx`, `just run wrx-copy`. The
  commits made there come here by `just run wrx-fetch`. The three commands stay uncommitted in .agentrig/commands.yaml.
- Notes for a continuation: .tmp/RIG-252/HANDOFF.md and HANDOFF-summary.md.

## Verification

- The whole suite on wrx-lab passed, 1449 tests; own lint and config-check are clean.
- Each of the two repairs and the condition was switched off, and a test noticed it.
- 517 crates of the registry against fd20ca8: no crash and the same answers; five differ only in the name of a
  temporary folder. ash, glam and wasmtime take the time they took at 4c56fcf.
- 60 random projects with crates under tests/: no wrong answer, 8 at 4c56fcf. 673 random crates: the same as there.

## Blockers

None.

## Next action

One agent reads this repair, for the merge needs an answer on the last content. Then acceptance, archive with the drafts
done, pin and merge.
