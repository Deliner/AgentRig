# State

## Focus

RIG-242, AC4: every draft has one form with Given, When and Then, and its open questions were settled with the user.

## Workspace

Branch: feature/RIG-242-drafts-cleanup. Revision before this commit: fde331fa9f4a57f81de2646c8feb9a4a3a14abce.

## Progress

- Rewritten and agreed with the user: RIG-112, 139, 141, 207, 212, 232, 234, 236, 237, 238, 239, 241; RIG-221 got AC7.
- New drafts: RIG-243 and RIG-244 split from RIG-141 and RIG-232; RIG-245 and RIG-246 from the user's words.
- RIG-241 is a map of a direction and is not worked on itself.

## Verification

`just check --only ledger` passed on the cards before this State was written; the commit gate checks the index.

## Blockers

None.

## Next action

Run `just propose-pin HEAD`, since the branch changes the edit-backlog skill, commit the pin, then `just feature-merge`.
