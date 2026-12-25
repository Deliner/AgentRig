# State

## Focus

RIG-234, rebase onto the master that holds RIG-207: the pin of the revision that knows the rule unopened-pub.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: ecce9a7246f4bd1dbbed3903eb49fd40cb04ed6b

## Progress

- Stage 1 is committed: the rule kind and its Clippy part on c62298e, records D301 and I042-I044. It is pinned here.
- The other five commits wait at 355778447b4a56110113e25f2ef2595cf400d884, the head before the rebase: ef07d19,
  2df1fe0, 418cdde, 4757b1a, 3557784.
- The user agreed to `Check: manual` on AC4.

## Verification

- The gate passed at ecce9a7 and `just propose-pin HEAD` installed it.

## Blockers

None.

## Next action

Cherry-pick the five commits, compare each file with the three-way merge by `.tmp/RIG-234/stage2.py`, give the
records the next free numbers, then a new review of the whole branch, archive, pin and merge.
