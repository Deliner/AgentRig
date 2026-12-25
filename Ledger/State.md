# State

## Focus

RIG-211: pin the runtime of the delivered card.

## Workspace

Branch: feature/RIG-211-visible-decisions
Revision: 7ed115ddbe6a9382375ae02e4e2b5b1a2cdcd73d, pinned in tooling/distribution/stable.txt.

## Progress

- The card is archived; its review, acceptance and decisions are in its results.

## Verification

- `just propose-pin HEAD` ran the gate of the whole branch and exited 0.

## Blockers

None.

## Next action

Commit the pin, `just feature-merge`, compact. Then RIG-212, 239, 234, 207.
