# State

## Focus

RIG-227, first VAC: the runtime accepts the check kind `ledger`, so the rig can switch its checks.yaml after a pin.

## Workspace

Branch: feature/RIG-227-ledger-check
Revision: af5b4f3

## Progress

The alias is added. The rest of RIG-227 lies in the stash `RIG-227-ledger`.

## Verification

The commit gate runs on this commit.

## Blockers

None.

## Next action

propose-pin HEAD, commit the pin, `git stash pop`, set `kind: ledger` in .agentrig/checks.yaml and finish RIG-227.
