# State

## Focus

RIG-207, VAC 10: repair what the eighth review of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: dcf957ded10c589c75b097e3cb19200ad3af6706 (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- The lint settings that init writes set no size limit on the flat directory of the project skills.
- `.agentrig/lint.yaml` of the rig keeps the limit; lifting it there would weaken lint and needs the user.

## Verification

- The new test fails on the source of dcf957d and passes now; 53 tests of the setup and `just lint` pass.
- The script of the eighth review shows the refused sixteenth skill on dcf957d and an accepted one now.
- Not done: the ninth review.

## Blockers

- None. The user agreed on 2026-12-25 to `Check: manual` on AC4 of RIG-234; it is not written on its branch yet.

## Next action

Commit, run review 9 with a new agent, then write the results and deliver RIG-207; then RIG-234.
