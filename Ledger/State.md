# State

## Focus

RIG-228: pin the runtime built from the branch head.

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 1fd33bac35be7dd62aca2c2feb20eaedfbdacf1c

## Progress

`just propose-pin HEAD` installed 1fd33ba and wrote it to `tooling/distribution/stable.txt` in mode master. The
untracked Backlog drafts are stashed as `rig228-drafts` and are unrelated work.

## Verification

The propose-pin gate passed on 1fd33ba with 711 tests.

## Blockers

None.

## Next action

Commit the pin, run `just sync` and `just list` on this repository, write acceptance records, feature-merge, restore the
stash.
