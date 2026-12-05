# State

## Focus

RIG-216 in Plan is the assigned card. This VAC saves the user-confirmed Backlog card RIG-230 on architecture.yaml
and lint weakening: on 2026-12-05 the user chose that leaf directories have no dependents limit and others keep 6,
and that zone is removed completely. RIG-230 is not selected; its Open holds the replacement of the group field.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: ef8fafb
Untracked Backlog cards RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated and stay unstaged.

## Progress

RIG-216 AC4 (without the memory routes of this repository), AC5, AC8 and AC9 are committed. AC6 code follows the
earlier criterion of D249; AC10 is new. RIG-228 is saved in Backlog after RIG-216. Until RIG-230 is delivered, no
lint setting, exception or budget is weakened without the user, and a dependents finding is repaired in code.

## Verification

Memory check of this card save runs in the commit gate; no code changes in this VAC.

## Blockers

None for RIG-216.

## Next action

RIG-216 AC6 by `just reassess` with D251 superseding D249, then AC10 with AC3 and AC2 with AC7, the blocking memory
routes of this repository with the user's `! just approve`, propose-pin and feature-merge.
