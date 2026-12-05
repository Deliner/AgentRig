# State

## Focus

RIG-216: pin the runtime that carries the card and set this repository's settings to it.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: f3e058e0ead9ef3ceb69a121dd485cf59f17e723

## Progress

f3e058e is installed and pinned. The user approved the blocking memory routes, the `own_sandboxes` marks of `test`,
`candidate` and `propose-pin`, the open `read` and `write` entries, two instruction sentences and the rig differences,
then switched mode master on.

## Verification

The branch gate on f3e058e passed all checks and 681 tests. With the approved settings `just test
project_setup::initialization::` passed (36). Linux bwrap arguments are not run here.

## Blockers

None.

## Next action

Commit, record the acceptance of every criterion in the card's results, archive the card and run `just feature-merge`.
