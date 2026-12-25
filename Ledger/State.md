# State

## Focus

RIG-234, rebase onto the master that holds RIG-207, stage 1 of 2: the rule kind unopened-pub with its Clippy part.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 68f7be09050deb8baec22d4c5b3fc0c8b7096a3c

## Progress

- The first two commits of the branch lie on c62298e; their records took the free numbers D301 and I042-I044.
- The other five commits wait at 355778447b4a56110113e25f2ef2595cf400d884, the head before the rebase: ef07d19,
  2df1fe0, 418cdde, 4757b1a, 3557784. They turn the rule on, so the pinned revision must know it first.
- The user agreed to `Check: manual` on AC4.

## Verification

- 67 tests of the Clippy run, of the dependency rules and of the project setup pass on the rebased code.

## Blockers

None.

## Next action

Pin this commit, cherry-pick the five commits, give their records the next free numbers, compare each file with the
three-way merge, then a new review of the whole branch, archive, pin and merge.
