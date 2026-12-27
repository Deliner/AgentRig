# State

## Focus

RIG-252, fourteenth VAC: repair the five errors that the thirteenth review proved.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`, point `77a3e03f77325d330a95e72a781b309ee8ee9cd6`.
Revision: `43ed2cbabfc0d4342b21c2e314eedbd33493a43c`, reviewed with five errors of the branch.

## Progress

- A struct that its name builds counts as a type and as a value; a path in the place of a type means no function.
- Of two `*` that bring different modules the file itself uses the one that comes first, by round and then by line.
- A disputed file is not entered again, so a name is no witness of itself.
- A line that names one path as a type and as a value gets one message.
- The user wants the branch free of errors and suggested subagents to speed the work up.

## Verification

- `just test structural_lint` and `just lint` pass on the content of this commit.
- Of the breaks of this change three fail no test: following a dispute three times or without end instead of twice,
  and entering the disputed file again when the first `*` is asked.
- Random crates against rustc: wrong only where the program before the branch is wrong too or where the answer of
  rustc depends on the order of the modules (RIG-274).
- 517 real crates: no crash; besides `cranelift-codegen` only `log` answers otherwise, and rightly.
- Two layers over 320 files take 4.8 s of processor, as before this change.

## Blockers

None.

## Next action

Commit, then let four new agents review the whole branch side by side, each with its own part, and repair together
what they prove.
