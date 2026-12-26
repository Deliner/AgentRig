# State

## Focus

RIG-247, eighth VAC: repair of what the seventh review, of 4b7a9d07, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: 4b7a9d07ef2963044a92a810d784a83f6eaa5b9b before this commit.

## Progress

- The temporary folder with the planned ignore files lies in the project, so Git takes the letter case of its disk.
- Names go to `git check-ignore` as bytes, so a name outside UTF-8 in a hidden directory no longer stops `init`.
- New tests pin the wizard over existing files and a linked `.gitignore`.

## Verification

- The test of names failed before the repair; the other two fail when the code they pin is broken. 61 tests of init,
  clone, Git access and targeting pass. `just lint` passes. The full suite did not run.
- 200 random trees with and without Git show no difference from Git, and no trial project keeps the temporary folder.
- The letter case has no test: it needs a disk that tells case apart, which the sandbox does not let mount.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Eighth review of the branch, then `results/`, `Invariant:` lines, Defect and the archive. For the report: a merge also
deletes untracked files in a nested `.tmp/`; in a sparse checkout without the root `.gitignore` `init` writes a new
one.
