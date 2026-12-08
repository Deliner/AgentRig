# State

## Focus

RIG-227: pin the runtime that accepts the check kind `ledger`.

## Workspace

Branch: feature/RIG-227-ledger-check
Revision: 114820f

## Progress

114820f is pinned. The rest of RIG-227 lies in the stash `RIG-227-ledger`.

## Verification

propose-pin ran the gate on 114820f and installed it.

## Blockers

None.

## Next action

`git stash pop`, set `kind: ledger` in .agentrig/checks.yaml, drop the old alias and finish RIG-227.
