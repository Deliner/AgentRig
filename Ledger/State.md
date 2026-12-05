# State

## Focus

RIG-228: record the acceptance and archive the card.

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 8c54097b4b9c3bf8662bbb3bb4b92d4ef6c00882

## Progress

The card lies in `Ledger/Archive/RIG-228/` with its acceptance in `results/acceptance.md`; the decision rows link it
there. The untracked Backlog drafts are stashed as `rig228-drafts` and are unrelated work.

## Verification

Recorded in the acceptance: the propose-pin gate on 1fd33ba and the commit gate on 8c54097, 711 Rust tests each.

## Blockers

None.

## Next action

Commit, run `just feature-merge`, restore the stash `rig228-drafts`.
