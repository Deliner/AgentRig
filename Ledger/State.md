# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-first VAC, by the user's word: rust-analyzer as a library
resolves the names of Rust instead of the rig's own resolver (D304). Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 9ec0cc6cbf7b1de7a39bb06602f947ff582351cc
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- `architecture/rust_semantics` reads the project through `ra_ap_*` 0.0.373; `resolution/` and the resolving part of
  `extraction/rust` are deleted, Python keeps its own in `python_resolution/`.
- D304 replaces the two decisions on the own resolver. I069 replaces the invariant of a module whose `path` has a
  condition: both of its files are read now.
- Names of `std` and of other crates come from the paths the project and the bans write, learnt in repeated rounds.
- The former tests check the new engine; expectations changed only where the former engine differed from `rustc` or
  where a facade by `pub use …::*` counts itself. New tests hold what the run over real crates showed.
- After the small projects were read: a facade answers for a ban only when it names the banned path; lines of one
  name and modules that open each other are followed once; a function of `std` hides no macro of the language.
- The external list of `.agentrig/lint.yaml` got 12 names of new packages; the gate may ask for `! just approve`.
- By the drafts' criteria done: RIG-264, 267, 269, 270, 271, 273, 275, 276, 278, 279, 280, 282, 283, 285, 286; done
  with a remark: 277, 284, 287; still open: 265, 268, 272, 274, 281 (.tmp/RIG-252/STATUS-32.md).

## Verification

- The whole suite passes on this change (`just test`).
- 517 crates of the local registry: no crash; refusals 308748 at 9ec0cc6, about 28000 now; 65 dependencies that both
  the former engine and the trial have are absent, each cause is known (.tmp/RIG-252/STATUS-34.md).
- 1927 small projects: 1611 answers as both former engines gave, the differences are read; none runs too long.
- The candidate lints AgentRig and TinyWings without a finding. `lint` of TinyWings: 2.8 s and 82 MB before, 14.1 s
  and 2.05 GB now; `lint-edges` of AgentRig: 0.33 s and 32 MB before, 4.2 s and 576 MB now.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review22/), by the user's word. Clean:
acceptance, archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
