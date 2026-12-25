---
name: repair
description: Repair reported configuration or verification failures.
---

# Correct the cause while preserving the governing requirement

A successful repair changes the cause of failure, not the definition of success.

1. Read the original finding, its location and the operation that produced it.
   Distinguish a failed check from unavailable or incomplete verification.
2. Identify the authoritative owner of the violated condition and applicable
   repair guidance. Preserve required behavior, user work and selection intent.
3. Make the smallest correction at that owner. Rerun the failed operation in the
   same relevant scope and compare its actual result with the original finding.
4. Stop when that failure is resolved and the affected contract is verified.

Do not weaken a threshold, selector or expected result to obtain success.
The same check identifier or another failure does not prove the same cause.
A repeated failure requires reassessing the attempted correction against the
new evidence, not accumulating workarounds.

## Project failure or guidance failure

When evidence shows that the instruction or diagnostic itself caused the error,
correct its canonical source within the authorized scope and verify the
previously failing situation. Record that evidence in the current VAC and commit;
do not create another registry or mandatory checkpoint. An unrelated failure
does not justify changing the guidance.

## Runtime binding

Use `just config-check` for settings and `just lint-rules` for implemented
capabilities. The shell guard runs only Just recipes, so the user diagnoses an
installation problem, such as a missing runtime, program, sandbox or hook
registration, with the installed binary's `doctor` in a terminal. While hooks
report invalid configuration, only edits of the configuration files the refusal
lists as editable, `cat` of its listed files and of this skill, `just skill` and
`just config-check` run: read and edit the reported file directly and rerun
`just config-check`; normal work resumes once it passes. The files the refusal
names as protected are readable but not editable, and when the error lies in one
of them, ask the user to correct it. In mode slave, or when the mode cannot be
read, these are `.agentrig/project.yaml`, `git.yaml`, `commands.yaml`,
`checks.yaml`, `hooks.yaml`, `tools.yaml`, `rust.yaml` and the project skills in
`project-skills/`; in mode master only `hooks.yaml`, and you correct the others
yourself. Apply the named skill, then
rerun through Just: a RERUN line names the runtime binary, which the shell guard
does not run. Rerun the recipe that
failed, and a gate check as `just check` with the arguments that follow
`--root ROOT`, such as `just check --only CHECK_ID --staged`. `just report`
shows consecutive failures and delivered guidance, not proof of reading or a
shared cause.

When repairing lint configuration: a numeric warning is below error;
directory-entries rejects extensions; directory-architecture requires explicit
source extensions and architecture settings; unsupported selected languages are
configuration errors. When authorized work adds a rule, implemented measurements,
declared capabilities, behavioral verification and repair guidance are required.
