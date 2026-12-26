# State

## Focus

RIG-247, seventh VAC: repair of what the sixth review, of 45a4ace0, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: 45a4ace01048afce1f2d46feff47cb0880380800 before this commit.

## Progress

- `init` asks the repository of the project itself about existing files, over a temporary folder that holds the ignore
  files as they will be. Its letter case and personal rules apply on their own, so the two special settings of the
  former temporary repository are gone. Only a directory without Git still gets a temporary repository.
- A directory that a tracked link or submodule keeps in Git counts as seen.
- Drafts of older errors: RIG-257 now names a directory that hides its own content; RIG-258, code in `target`.

## Verification

- A new test failed before the repair for the letter case, and its submodule scenario failed on the former program;
  58 tests of init, clone, Git access and targeting pass. `just lint` passes. The full suite did not run.
- 200 random trees of the reviewer: all pass, 18 of them failed before the branch. 90 more trees show no difference
  from Git. The special cases of reviews four to six pass, except the older errors that RIG-256 to RIG-258 record.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Seventh review of the branch, then `results/`, `Invariant:` lines, Defect and the archive. For the report: a merge also
deletes untracked files in a nested `.tmp/`, since Git ignores them by the agreed line.
