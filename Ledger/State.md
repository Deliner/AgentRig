# State

## Focus

RIG-207, VAC 7: repair what the fifth review of the project skills found.

## Workspace

Branch: feature/RIG-207-project-skills
Revision: 3d81eb8d6b7654f2f5047c0914a14bd127def585 (base dd061e71be579493ea5f9fa4598c74203ca9acff)

## Progress

- Moving a card leaves its link in a file closed to agents in the current mode, a project skill in slave among them.
- While the path settings cannot be resolved, the project skills of the configured service directory stay closed too.
- A project skill has a name that `just skill NAME` takes as it is; another name is a configuration error.

## Verification

- The three new tests fail on the sources of 3d81eb8 and pass now; 35 affected tests and `just lint` pass.
- The two scripts of the fifth review show the three errors on 3d81eb8 and none of them on the repaired program.
- Not done: the sixth review.

## Blockers

- None. The user agreed on 2026-12-25 to `Check: manual` on AC4 of RIG-234; it is not written on its branch yet.

## Next action

Commit, run review 6 with a new agent, then write the results and deliver RIG-207; then RIG-234.
