# State

## Focus

RIG-216, on the user's word: bring the dependents budget of shared/diagnostics back to 12 instead of D248's 13.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: 2ff5d0985cab61b58892e0dabd0176707c65ecf8

## Progress

The commit guard returns the reasons of an unapproved commit, the command dispatch prints the refusal (D250), and the
budget is 12 again. RIG-216: AC4 (without this repository's memory routes), AC5, AC8, AC9 committed; AC6 code follows
the earlier criterion (D249) and is to be replaced. The user accepted the AC3 rows about commands that sandbox
themselves.

## Verification

`just lint` passed, `just test approval` passed with 10 tests; the commit gate of this VAC.

## Blockers

None for RIG-216. RIG-228 waits for the user: whether `just read` and `just write` run any program, and whether
`just sync` also rebuilds the agent hook registrations and skill links.

## Next action

AC6 by `just reassess` with D251 superseding D249, then AC2 with AC7, AC3, blocking memory routes of this repository
(`! just approve`), propose-pin, feature-merge.
