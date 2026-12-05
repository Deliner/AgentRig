# State

## Focus

RIG-228 AC8: every context window receives the rig commands and the marked project commands.

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 48507739624036dd793f93f92573de6c227b1c3b

## Progress

`announce: context` on a project command (at most 16, D269), listed with all rig commands at session start; init's
guide names `just sync` and the mark instead of a list.

## Verification

Runner, hook, configuration and setup tests: 190 passed; candidate lint passed.

## Blockers

None.

## Next action

AC13 and AC14: `just sync` renews registrations, skills and new settings. This repository marks or declares commands
only after a runtime knowing `announce` is pinned.
