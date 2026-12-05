# State

## Focus

RIG-228, VAC12: acceptance tests for the card rows that already behaved: a refused `init` of an installed project and
configured and unconfigured `build` and `test`.

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: b29fe101b4266fb2d0129fe71cec2ee25ccd0d66

## Progress

The implementation of AC1–AC9 and AC11–AC14 is committed on this branch; VAC12 adds tests only. Untracked Backlog
drafts RIG-218–221, 226 and 227 are unrelated work and stay unstaged.

## Verification

`just run test -- project_setup::synchronization:: project_setup::initialization::tests::layout::`: 29 passed.
`just candidate-lint` passed.

## Blockers

None.

## Next action

Commit VAC12, compare this repository's agent registrations with the generator, write acceptance records, propose-pin,
feature-merge.
