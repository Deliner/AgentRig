# State

## Focus

RIG-247, fifth VAC: repair of what the fourth review, of ea7690cb, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: ea7690cb896d6e335b7076daffb2b2f534d83b68 before this commit.

## Progress

- `init` asks Git about the existing files under the ignore files as it will leave them: a temporary empty repository
  gets the `.gitignore` files of the project, the root one with the added line. `newly_hidden` is gone.
- So a nested `.gitignore` that shows `.tmp/` again counts, and so do the ignore files of a project without Git yet.
- Draft RIG-256 holds the older error that is left: a repository nested in a directory without Git.

## Verification

- The new test failed before the repair on `docs/.gitignore` with `!*`; 73 tests of init, clone, wizard, oracles and
  Git access pass after it. `just lint` passes. The full suite did not run.
- On the repaired program `config-check` gives 0 in every trial of the fourth review, and 200 random trees, 120 of them
  with their own ignore files, show no difference between the settings and Git.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Fifth review of the branch, then `results/`, `Invariant:` lines, Defect and the archive. For the report: a merge also
deletes untracked files in a nested `.tmp/`, since Git ignores them by the agreed line.
