# State

## Focus

RIG-107: a misspelled or renamed grammar node or field name stops the gate (D279). Selected set: RIG-107, RIG-229,
RIG-214, RIG-218, in that order.

## Workspace

Branch: feature/RIG-107-grammar-names
Revision: 91934a8

## Progress

Names are checked types made by `node!` and `field!`; the card is archived with its acceptance in this VAC.

## Verification

`just test` and `just lint` passed; temporary typos and a dropped grammar name were refused with their places.

## Blockers

The commit waits for the user's `! just approve` of `.agentrig/lint.yaml`: two crate roots and three external names.

## Next action

After approval: commit, `just propose-pin HEAD`, commit the pin, `just feature-merge`, then RIG-229.
