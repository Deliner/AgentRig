# Portable scaffold runtime

`agentrig init` installs the runtime into a consumer project configured by the `.agentrig/` modules. Consumers need
Git 2.38+, Just, their own configured tools and a sandbox (bubblewrap on Linux, sandbox-exec on macOS); they do not
compile the worker or run its tests; see the [independent examples](../tests/examples/README.md). A distributor
builds both executables with `cargo build --release --locked --manifest-path Project/Cargo.toml`.

## Installation

`agentrig init --root CONSUMER` copies its executable and assets, pins its version in the configuration, first refuses
collisions, active Git hooks and ignore rules over its files, creates a missing Git repository, starts a base without
commits with an empty one, appends `.tmp/`, cards' temporary files, to the root `.gitignore`, registers the Git hooks
through `core.hooksPath`, as `just sync` does in a clone, and sets `remote: origin` if that remote exists. Sources go in
`Project`, memory in `Ledger`. It needs `--key KEY`, a queue key of 2 to 10 uppercase Latin letters, and takes
`--language`, `--skills`, `--service`, `--base` and `--prefix`; `--interactive` asks for each. The language is `python`
or `rust`, which needs the rig's Rust or newer and gets `rustfmt` and `rust-test` checks; `manifest` in `rust.yaml`
names the `Cargo.toml` lint checks with Clippy. Init prepends missing AgentRig thresholds to the file Clippy reads, the
first `.clippy.toml` or `clippy.toml` upward from the manifest, or a new root one; a weaker value there is a collision.

`paths.service` (default `.agentrig`) holds the runtimes, Git hooks, skills and lint settings; configuration modules
and `just/` always stay in `.agentrig`, runtime data in the ignored `.cache/runtime`. The root `justfile` imports
recipes by group, the project's in `just/project.just`; `just sync` renews them (differing ones don't commit), the
rig's mods and skills (not through a linked skills directory), missing skill links, new settings and `runtime`.
Init registers Codex in `.codex/`, Claude Code in `.claude/`, each running `hook --agent NAME`; sync renews those.

`bin/agentrig` runs the committed runtime `bin/PLATFORM/agentrig` for `uname -sm`, such as `macos-arm64` or
`linux-x86_64`. Without one, hooks and recipes name the platform and `agentrig runtime-add`, to run in the project root
with an AgentRig built for it. The first merge that brings a platform to the base runs on a platform the base has.

## Commands

Every command accepts `--root PATH` (default: the current directory, first one counts); recipes pass `--root .` first.

| Command | Result |
| --- | --- |
| `init --key KEY` | Create configuration, memory, skills, runtime and adapters, keeping existing file contents. |
| `runtime-add` | Install the launcher and this executable as this platform's runtime; converts a single binary. |
| `config-check` / `doctor` | Check configuration and affected maps; diagnose runtime, tools, rustc, sandbox, hooks. |
| `commands` / `run NAME -- ARGS` | List rig and project commands and tools, or execute one; arguments stay argv. |
| `lint` / `lint-config-check` / `lint-rules` | Lint (`--warnings`; exit 1 findings, 2 settings), check, list rules. |
| `check [--staged \| --revision REV] [--only ID]` | Run the [gate](../change_delivery/gate/README.md). |
| `feature-start NAME` / `feature-merge` | Create a card's only branch `KEY-N-words` or integrate it; merge keeps it. |
| `hook --agent NAME` | Read an agent event as JSON on stdin and emit guidance or denial. |

## Configuration

Configuration is strict YAML in `.agentrig/`; unknown fields or files and paths out of the root are errors. The required
`project.yaml` holds `version: 1`, the exact `runtime`, the queue `key`, `config_skill`, `paths` (sources, service
files, memory, skills, lint settings, runtime data) and `capabilities.lint`, off only without lint checks. Each optional
module, such as [`lint.yaml`](../cli_dispatch/README.md#lint), holds one section as its whole content.

- `git.yaml`: base branch, feature prefix, optional `remote` receiving branches, `keep` globs of ignored paths to keep.
- `commands.yaml`: per name, `purpose`, `doc`, `argv`, `cwd`, `accepts_args` (`operands` refuses words starting with
  `-`), `access` (`read-only`, `project` writing only in the project, `unconfined`), `lifetime`, `programs`, `writes`,
  `output` (`success`, `failure` show `matching`, `tail`). An empty `argv` runs any program, one in `programs` only with
  its `subcommands`, `deny` flags and own `access`; with `project` it cannot write `.git` or agent-closed files. With
  `announce: context` (at most 16) a project command joins the rig's in every context window. With
  `writes` (project, absolute or `~/` paths) a command writes only those and `$TMPDIR`; else an agent's run writes no
  `shell` route's paths unless `mkdir`, `cp`, `mv`, `rm`, `touch` or `chmod` names them, the caller names Git or the
  command sets `own_sandboxes`. Rig `read`, `write`, `build` and `test` run these entries; other names are project's.
- `checks.yaml`: ordered IDs with `kind` (`command`, `lint`, `ledger`, `tools`), command, `include`, `skill`, `warning`
  and [`affected`](../change_delivery/gate/README.md); `empty`, as in lint rules, lists `include` entries without files.
- `tools.yaml`: `recognize` globs besides shebang or executable files, `locations`, `entries` outside the catalog and
  `removed` tools (`purpose`, `reason`, `path`, `revision`); before merge `tools` reports misplaced or stale ones.
- `hooks.yaml`: ordered skill routes with paths, events (`edit`, `shell`, `check`) and optional `block`, the reminder
  schedule and discipline skill. A block waits for `just skill`, a checkpoint for `just reassess TEXT`. `project` lists
  hooks (`name`, `argv`, `event` `PreToolUse` or `SessionStart`) run in order, event on stdin, `AGENTRIG_AGENT` set: a
  failure or 10 seconds for all refuses an allowed call; only session starts get output. Files in `argv` are protected.
- `project-skills/NAME/SKILL.md`: the project's own skill, which the edits its frontmatter `paths` match wait for.
- `oracles.yaml`: per invariant, check, runner (`pytest` or `cargo`) and target, for cargo the test's module path.
- `rust.yaml`: `rustflags`, the only compiler flags of rig-launched cargo runs, without `@file` items, and `manifest`.

## Delivery and memory

`feature-merge` wants `Reviewed: REVISION` in a card's results unless only memory, the pin or plain Markdown changed; it
commits the reset State, rebases a divergent feature, passes the gate on unchanged inputs, merges it with `--no-ff`,
stops its runs and removes what Git ignores but rig and agent files, nested repositories, `keep` paths, locked
directories and other cards' `.tmp/KEY-N/`. It alone changes the base, never replacing ignored `keep` files. Pre-commit
runs `guard-commit`, refusing an empty or old State, and `check --staged`. On a card's branch `guard-reference` wants
`KEY-N: text` in 100 characters and the numbers of cancelled decisions and invariants. Post-commit resets State, not
newer notes. With `remote`, merge pushes the base, and both the feature, over only its own last push.

Memory holds cards, which `ledger` moves, Decisions, Invariants and State. `DECISION: DNNN` in code marks a decision,
cancelled but never rewritten, `INVARIANT: INNN` the test of an invariant; archived criteria name one or are manual.
