# State

## Focus

RIG-247, ninth VAC: repair of what the eighth review, of 9c096e17, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: 9c096e17311b1744714bad60d869d3546de07df5 before this commit.

## Progress

- `init` no longer copies directories and ignore files into the project: Git judges the real files, so an interrupted
  `init` leaves nothing behind and a path near the limit of the system is accepted.
- One type in `system_access/vcs/exclusion.rs` answers what Git hides, with a repository or before there is one; the
  refusal of ignored files uses it too. The letter case of a disk is asked in `fs_with_context/letter_case.rs`.
- The draft RIG-256 gained the older finding: a personal rule for this directory hides `AGENTS.md` unnoticed.

## Verification

- The tests of the untouched project and of the long path failed before the repair. 90 tests of init, clone, Git access,
  targeting, the file system and the runtime pass. `just lint` passes. The full suite did not run.
- 390 random trees show no difference from Git; the scripts of the earlier reviews show only the older errors RIG-256
  and RIG-258. A directory with 20000 hidden folders takes 1.05 s, as before the branch.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Ninth review of the branch, then `results/`, `Invariant:` lines, Defect and the archive. For the report: a merge also
deletes untracked files in a nested `.tmp/`; in a sparse checkout without the root `.gitignore` `init` writes a new
one.
