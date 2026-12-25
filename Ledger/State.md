# State

## Focus

RIG-234, VAC 2 of 3: the rig's Clippy run no longer contradicts the rule unopened-pub.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: c9a74c26a52371dfc6bda7d738faa0712e734e13

## Progress

- VAC 1 (c9a74c2) added the kind unopened-pub, its skill and I036-I038; its revision is pinned in this commit.
- This VAC runs the Clippy profile as warnings and drops two messages: `redundant_pub_crate` on `pub(super)` and
  `unused_imports` on a type an entry `mod.rs` opens (D298). Both skills on visibility say so.
- Unstaged in the worktree: the visibility cleanup of about 110 files for VAC 3. On a copy with the rule enabled it
  leaves no finding of the rule.

## Verification

- 23 Clippy tests pass, three of them new; one older test now expects the program's finding beside the library's.

## Blockers

None.

## Next action

Pin this commit, then VAC 3: enable the rule in .agentrig/lint.yaml and init (`.tmp/RIG-234/fix/inert.py on`), commit
the cleanup with the tests and invariants of AC2-AC4, then review, comparison, archive, merge.
