# State

## Focus

RIG-247, second VAC: repair of what the review of c7f5de7 proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: c7f5de73340478d3c3d4b046ce7ef22fcdcb610e before this commit.

## Progress

- `init` compares the lines of `.gitignore` as bytes, so a file outside UTF-8 no longer stops it.
- `init` refuses a root `.gitignore` that is a link, since Git does not read it, and changes nothing.
- `init` appends the line before it writes any other file, so a failed write leaves no half of an installation.
- The clone test starts from the project of the card, without its own rule for `.cache/`: the first merge does not
  name `.tmp/`, the second runs with `.cache/` hidden on that machine only.
- Older defect proved by the review: a clone shows `.cache/` and `feature-merge` refuses. Draft RIG-255.

## Verification

- The three tests of the findings failed before the repair; 64 tests of init, clone, wizard and oracles pass after it.
- `just lint` and the format check pass. The full suite did not run.
- All five scenarios of the card have a check in a test, by an agent that did not write them.

## Blockers

None.

## Next action

Second review of the whole branch, then `results/`, the lines `Invariant:`, the section Defect, archive, pin, merge.
