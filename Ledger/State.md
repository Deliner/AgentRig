# State

## Focus

RIG-247, last VAC: the pin of the runtime with the root `.gitignore` rule. Next in the selected set: RIG-248, 249, 250,
251, 252, 254, in this order, without questions between cards (mode master).

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones
Revision: e6ace6c827e4942bf3e5a79a43662dee9211cfe8 (before this commit)

## Progress

- `just propose-pin HEAD` installed e6ace6c8 and wrote it into tooling/distribution/stable.txt.
- The card with its results lies in Archive/RIG-247.

## Verification

- The gate accepted e6ace6c8; the installation of the pinned revision ended with code 0.
- The review of 71deb174 stays valid: later commits change only the memory directory and the pin.

## Blockers

None.

## Next action

Commit the pin, `just feature-merge`, report to the user, compact, then start RIG-248.
