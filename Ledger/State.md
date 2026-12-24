# State

## Focus

RIG-237, pin: the rig now runs the version that asks for a review before a merge.
Then: RIG-238, 211, 212, 239, 234, 207.

## Workspace

Branch: feature/RIG-237-branch-review. Revision: 72bff096c367c0386c8ffd98638d8b0ade8da5bc, forked at 773e3f9.

## Progress

- `just propose-pin HEAD` passed the branch gate, installed 72bff09 and wrote it to tooling/distribution/stable.txt.

## Verification

- `just propose-pin HEAD` exit 0.

## Blockers

None.

## Next action

`just feature-merge`, compact, then `just feature-start` for RIG-238.
