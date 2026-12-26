# State

## Focus

RIG-247, sixth VAC: repair of what the fifth review, of 9493a271, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: 9493a2719d11d1898b5fe866b79a79682b10f65c before this commit.

## Progress

- The temporary repository `init` asks about existing files holds every directory of the project, so a directory whose
  own `.gitignore` hides only its content counts as seen, as `config-check` counts it.
- It takes no personal Git rules when the project has a repository, whose listing has applied them already.
- `git check-ignore` gets names as `./name`, so a file called `:!note.txt` no longer stops `init`.
- Drafts of older errors the review proved: RIG-256, a directory without Git; RIG-257, an empty directory.

## Verification

- Two new trees and a new test failed before the repair; 74 tests of init, clone, wizard, oracles and Git access pass
  after it. `just lint` passes. The full suite did not run.
- 200 random trees of the reviewer on both programs: none got worse, 14 that failed before the branch pass now. 130
  more trees with odd file names and the special cases of the fourth and fifth reviews show no difference from Git.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Sixth review of the branch, then `results/`, `Invariant:` lines, Defect and the archive. For the report: a merge also
deletes untracked files in a nested `.tmp/`, since Git ignores them by the agreed line.
