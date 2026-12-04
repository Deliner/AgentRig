# State

## Focus

Maintenance the user ordered: mode master keeps card decisions and glossary words with the user.

## Workspace

Branch: feature/master-keeps-cards. Revision: 8c8724a before this commit. Mode: master. Untracked Backlog cards
RIG-216 to RIG-221, RIG-226 and RIG-227 are not part of this branch: stash them before `just propose-pin HEAD`.

## Progress

Edited the skills edit-backlog, edit-plan and edit-glossary; the user approved AGENTS.md and CLAUDE.md.

## Verification

AGENTS.md has 70 nonblank lines, none over 120 characters. This commit runs the staged gate.

## Blockers

None.

## Next action

Run `just propose-pin HEAD`, commit the pin and feature-merge. RIG-216 stays in Backlog with Open until the user
decides on it and on the fresh reading.
