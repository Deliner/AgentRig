# State

## Focus

RIG-213: a commit message and a branch name show their card.

## Workspace

Branch: feature/RIG-213-commit-names
Revision: 4c33935 (master, the parent of this VAC)

## Progress

- The reference hook refuses a commit on a card branch without `KEY-N: text`, over 100 characters or silent about a
  cancelled decision or invariant.
- `feature-start` admits only a name with an existing card that is not delivered.
- `ledger archive` takes a settled draft of small work once results/ names every ACn.
- Skills and README describe the rules; the card is archived with its acceptance and blind reading.
- The blind reading of RIG-236 is stored beside its acceptance.

## Verification

- `just lint` passes. Of the tests of git, queue and consumer delivery three failed; each was repaired and passes.
- The commit gate runs the affected groups on the staged index.

## Blockers

None.

## Next action

Pin this revision with `just propose-pin HEAD`, archive RIG-242 with the new runtime, commit the pin and run
`just feature-merge`; then start RIG-237.
