# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Sixteenth VAC: repair what the fifteenth review proved. Last card of
the set 247, 248, 249, 250, 251, 252, 254; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: b7c1fc52e013ae0e1837f80ec94fd857e39debb0
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- A condition counts where it is written: before the item, inside its module, over its whole file, in `cfg_attr`.
- A macro of a standard name that a wildcard brings from another crate has the name of that crate again.
- Signs beside a path in macro text mean a type, never a module; an import renamed for both kinds is a rival.
- Five pieces of the search that no valid crate needed are removed; two more stay for speed, measured.
- Drafts of older errors and of one refusal: RIG-284, RIG-285, RIG-286, RIG-287.

## Verification

- `just test structural_lint system_access parallel_map`: 583 of 583. `just lint`: clean.
- Each break of the changed places fails a test, measured on a copy of the tree.
- 517 crates of the local registry answer as at b7c1fc5, no crash.
- 599 random crates checked against what the built program prints: no difference from b7c1fc5.
- Deep trees whose files take names both ways are 5 to 13 times slower than before the branch; no cheap repair known.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review16/). Clean: acceptance, archive,
pin, merge. An error of the branch: repair it with a test and review again.
