# State

## Focus

RIG-247, tenth VAC: repair of what the ninth review, of 91632057, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: 916320570df22a9b1b7c14034988f43082f08381 before this commit.

## Progress

- `init` lists the files of a directory with and without Git by one function, `versioned_inventory` in
  `structural_lint/targeting/file_discovery`; without Git the blank repository answers. Decomposed names and nested
  repositories are judged as Git will judge them.
- `init` refuses `--service` and `--skills` at the root `.gitignore`, which it writes itself.
- The draft RIG-256 lost the rows this repair settled; the draft RIG-259 holds an older error of lint.

## Verification

- Three tests failed before the repair: decomposed names, the nested repository, the refused layouts. 91 tests of init,
  clone, Git access, targeting, the file system and the runtime pass. `just lint` passes. The full suite did not run.
- 270 random trees show no difference from Git. A directory without Git with 20000 hidden folders takes 0.58 s against
  1.04 s before the branch. The scripts of the earlier reviews show only the older errors RIG-256 to RIG-259.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Tenth review of the branch, then `results/` from `.tmp/RIG-247/acceptance.md` and `review.md`, `Invariant:` lines,
Defect and the archive. For the report: a merge also deletes untracked files in a nested `.tmp/`; in a sparse checkout
without the root `.gitignore` `init` writes a new one.
