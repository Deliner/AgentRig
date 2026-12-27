# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Fifteenth VAC: repair what the fourteenth review proved. Last card of
the set 247, 248, 249, 250, 251, 252, 254; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 62526c89edf7aff57e26812c14daf7c4b51c1fcc
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- Items, modules and `use` lines carry their `#[cfg]` lines; a closed name of one branch hides none of the other.
- A struct that its name builds is as open as its most closed field; a type is recognized in macro text by its signs.
- Disputes of wildcards are followed only for names that the crate declares more than once.
- Worker threads have a stack of 64 MB, and the resolvers are built in them.
- The search of a standard macro name behind a wildcard is removed as needless.
- Drafts of older errors: RIG-282, RIG-283.

## Verification

- `just test structural_lint system_access parallel_map`: 572 of 572. `just lint`: clean.
- Each break of the changed places fails a test, measured on a copy of the tree.
- 517 crates of the local registry: no crash, 54 answer otherwise than 62526c8, nearly all by refusals gone.
- 928 random crates: the search with and without the new filter answers alike.
- Trees of 341 modules: 1.54 s of processor before the branch, 7.22 s at 62526c8, 1.23 s now. Chains of 3000 pass.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review15/). Clean: acceptance, archive,
pin, merge. An error of the branch: repair it with a test and review again.
