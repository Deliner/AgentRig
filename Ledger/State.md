# State

## Focus

RIG-216: record the acceptance and archive the card.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: 06b6937a0ca1cd956d0edcf1e4d6ab42e000030c

## Progress

The card moved to `Ledger/Archive/RIG-216/` with its acceptance record, and the decision index links it there.

## Verification

The commit gate on the pin and the approved settings passed all checks and 681 tests. Live probes in this repository
refused a hidden write of `Ledger/Decisions.md` and held a memory write until `just skill`.

## Blockers

None.

## Next action

Commit and run `just feature-merge`, then compact the context. RIG-228 and RIG-230 stay in Backlog until selected.
