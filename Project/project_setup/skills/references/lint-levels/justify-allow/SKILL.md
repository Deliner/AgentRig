---
name: justify-allow
description: Remove a lint suppression (allow, expect, a cfg_attr form, an allow level in a TOML lint table or a flag lowering lint levels in the rig's flag list) and fix the finding, or record why it is suppressed with an exception.
---

# Remove a suppression, or record why the lint is silenced

A broad `#[allow(...)]` or `#![allow(...)]` switches a compiler or Clippy lint
off for its scope, and `#[expect(...)]` silences it the same way, adding only an
error once the lint stops firing. A conditional `#[cfg_attr(cond, allow(...))]`,
`#[cfg_attr(cond, expect(...))]` or `#[cfg_attr(cond, ignore)]` is the same
suppression behind a configuration predicate, `#[cfg(not(clippy))]` hides the
code from Clippy altogether, and a lint set to `"allow"` or
`{ level = "allow" }` under `[lints.*]` or `[workspace.lints.*]` in Cargo.toml
silences it for a whole package. An item starting with `-A`, `--allow`,
`--cap-lints` or `--force-warn` in the `rustflags` list of the rig's
`.agentrig/rust.yaml` lowers lint levels in every build the rig runs: `-A` and
`--allow` silence a lint, `--cap-lints` turns the gate's denied lints back into
warnings, and `--force-warn` turns a denied lint into a warning that
`-D warnings` does not raise again. Delete such an item to restore the level.
In every form the gate stays green while the
finding it would raise goes unaddressed: an agent can quiet a rule instead of
fixing the code. Every suppression must be removed with its finding fixed, or
carry an approved exception on the line directly above the attribute, the
manifest key or the flag item, naming the decision that records why the
suppression is right.

1. Read the suppression and the code it covers; establish which lint it
   silences and what that lint would report. A suppression claims the finding
   need not be fixed.
2. Prefer removing the suppression and fixing the finding: delete the dead
   code, repair the unused binding, handle the flagged case, or narrow the
   construct.
3. Narrow a still-needed suppression to the smallest scope and the exact lint it
   must cover, rather than a crate-wide `#![allow]`, a package-wide manifest
   level, a flag in the rig's list or a blanket `cfg_attr`.
4. When the suppression is genuinely required, such as a deprecated upstream
   API with no replacement or a generated construct, record the reason as a
   decision with edit-decisions and put its exception, `// DECISION: DNNN RULE`
   above the attribute or `# DECISION: DNNN RULE` above the manifest key or the
   flag item, RULE being the rule ID the finding names, alone on the line
   directly above it. List it in the decision as `[exception RULE](FILE)`; the
   user approves a new exception through propose-protected-change. Write a Rust
   suppression as
   `#[expect(...)]`, not `#[allow(...)]`: the shared Clippy profile denies
   `allow_attributes`, and an expectation fails once the lint stops firing.
5. Rerun the reported lint check and the affected behavior checks.

The exception is the only accepted form: an exact `DECISION: DNNN RULE`
comment naming this rule, `allow-justification` by default, on the line
directly above the attribute, the key or the item. By project convention the
rule does not read a `reason = ".."` argument, even when it states a sound
reason: record that reason as the decision and put its exception there. A bare
`DECISION:` or `INVARIANT:` reference or any other comment does not justify the
suppression. Do not silence the finding with a plain comment, a `reason`
string, or by widening the rule.

## Clippy profile

The rig's Clippy profile denies `clippy::allow_attributes` in the libraries,
binaries and examples of the configured Cargo workspace; tests are outside the
profile. Clippy reports every outer `#[allow(..)]`, not an inner
`#![allow(..)]`, and the lint check reports each message as an error naming
this skill. Remove the suppression and fix the finding, or write a required
one as `#[expect(..)]` with its exception, as step 4 describes. No exception
keeps an `#[allow]`; do not weaken the profile merely to pass.

## Rule binding

The measurement flags every Rust `#[allow(...)]`, `#![allow(...)]`,
`#[expect(...)]` or `#![expect(...)]` attribute, every `#[cfg_attr(...)]` whose
direct argument after a comma is `allow`, `expect` or `ignore` (a conditional
`ignore` reports under disabled-test), every `cfg` or `cfg_attr` attribute and
`cfg!` or `cfg_select!` macro whose condition names `clippy`, every lint set to
`"allow"` or `{ level = "allow" }` under a `[lints.*]` or `[workspace.lints.*]`
table of a TOML manifest, and every item starting with `-A`, `--allow`,
`--cap-lints` or `--force-warn`, or bundling `-A` behind short switches such as
`-gA`, of a YAML `rustflags` sequence. An exception naming this rule on
the line directly above the attribute, the key or the item lifts the finding.
The flag list is read only when the rule selects `.agentrig/rust.yaml` and the
`.yaml` extension. No other comment and no
`reason` argument is read. Rerun the reported lint check and relevant behavior
checks. Do not weaken the rule or its selectors merely to pass. Apply
complexity-discipline; stop when the suppression is removed or an approved
exception lifts the finding.
