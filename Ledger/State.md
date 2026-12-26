# State

## Focus

RIG-247, fourth VAC: repair of what the third review, of adeb3240, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: adeb3240002644abc5743ecdba98935e65857444 before this commit.

## Progress

- `init` asks Git which untracked paths the line `.tmp/` hides, at any depth and in any letter case, instead of
  leaving out only the root directory. The line has one owner, `scratch_rule`.
- `init` refuses `--service` and `--skills` below `.tmp/` at any depth and in `.cache/`, whatever the letter case.

## Verification

- The new test and the new refused places failed before the repair; 71 tests of init, clone, wizard, oracles and
  Git access pass after it. With the choice of the deepest paths switched off on purpose the new test fails.
- The trials of the third review pass on the repaired program. `just lint` passes. The full suite did not run.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Fourth review of the branch, then `results/`, `Invariant:` lines, Defect and the archive. For the report: a merge also
deletes untracked files in a nested `.tmp/`, since Git ignores them by the agreed line.
