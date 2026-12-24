# State

## Focus

RIG-246: pin the runtime that gives each card `.tmp/KEY-N/`. Selected set after it, in this order: RIG-213, 237, 238,
211, 212, 239, 234, 207.

## Workspace

Branch: feature/RIG-246-card-scratch
Revision: 1176d68

## Progress

The card is archived with its acceptance and blind reading. This commit carries only the pin.

## Verification

`just propose-pin HEAD` passed the branch gate at 1176d68, installed and pinned it.

## Blockers

None.

## Next action

`just feature-merge`, then start RIG-213 by the design in `.tmp/RIG-213/design.md`; the blind readings of the
remaining cards lie in `.tmp/RIG-207/readings/`.
