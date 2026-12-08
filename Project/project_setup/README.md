# Portable scaffold runtime

`agentrig init` installs the runtime into a consumer project configured by the `.agentrig/` modules. Consumers need
Git, Just, their own configured tools and a sandbox (bubblewrap on Linux, sandbox-exec on macOS); they do not
compile the worker or run its tests; see the [independent examples](../shared/testing/examples/README.md). A distributor
builds both executables with `cargo build --release --locked --manifest-path Project/Cargo.toml`.

## Installation

`agentrig init --root CONSUMER` copies its executable and bundled assets, pins the package version in the configuration,
rejects collisions before writing, creates a Git repository when none exists, gives a base without commits an empty
first commit, registers the Git hooks through `core.hooksPath` and sets `remote: origin` when that remote exists.
Sources go in `Project`, memory in `Ledger`. Init needs `--key KEY`, the queue key of 2 to 10 uppercase Latin letters,
and takes `--language python|rust`, `--skills`, `--service`, `--base` and `--prefix`; `--interactive` asks for each.
Rust projects need a `rustc` of at least the rig's Rust, else init refuses before writing, and get `rustfmt` and
`rust-test` checks; `manifest` in `rust.yaml` names the `Cargo.toml` lint checks with Clippy. Init prepends missing
AgentRig thresholds to the file Clippy reads, the first `.clippy.toml` or `clippy.toml` upward from the manifest
directory, or a new root `clippy.toml`; a different value there is a collision.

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
| `feature-start NAME` / `feature-merge` | Create or integrate a feature branch; merge keeps the branch. |
| `hook --agent NAME` | Read an agent event as JSON on stdin and emit guidance or denial. |

## Configuration

Configuration is strict YAML in `.agentrig/`; unknown fields are errors and paths cannot escape the root. The required
`project.yaml` holds `version: 1`, the exact `runtime`, the queue `key`, `config_skill`, `paths` (sources, service
files, memory, skills, lint settings, runtime data) and `capabilities.lint`, off only without lint checks. Each optional
module holds one section as its whole content, never in `project.yaml`; see [lint settings](../README.md#lint).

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
  and [`affected`](../change_delivery/gate/README.md).
- `tools.yaml`: `recognize` globs besides shebang or executable files, `locations`, `entries` outside the catalog and
  `removed` tools (`purpose`, `reason`, `path`, `revision`); before merge `tools` reports misplaced or stale ones.
- `hooks.yaml`: ordered skill routes with paths, events (`edit`, `shell`, `check`) and optional `block`, the reminder
  schedule and discipline skill. A block waits for `just skill`, a checkpoint for `just reassess TEXT`. `project` lists
  own hooks (`name`, `event` `PreToolUse` or `SessionStart`, `argv`), run in order with the event on stdin and
  `AGENTRIG_AGENT` set: after the rig allows a call, a failure or 10 seconds for all refuses it, output deciding
  nothing; a session start receives their output. Files `argv` names are protected.
- `oracles.yaml`: per invariant, check, runner (`pytest` or `cargo`) and target, for cargo the test's module path.
- `rust.yaml`: `rustflags`, the only compiler flags of rig-launched cargo runs; init copies `build.rustflags` there. An
  optional `manifest` names the `Cargo.toml` that lint checks with [Clippy](../README.md#lint).

## Delivery and memory

`feature-merge` commits the reset State, rebases a divergent feature, passes the gate on unchanged inputs, merges into
the base with `--no-ff`, stops its runs and removes what Git ignores except the rig's state and `keep` paths, retrying
failures on the next merge. No other catalog command changes the base. Pre-commit runs `check --staged` and
`guard-commit`, refusing the empty State template on a feature unless only State changes. Post-commit resets State.
With `remote`, merge pushes the base, and merge and post-commit push the feature with `--force-with-lease`.

Memory holds Plan, Backlog, Decisions, Invariants and State. Decision links to Rust, Python or shell owners need a
`DECISION: DNNN` comment; committed decisions are immutable and superseded by new ones. Invariants link a test with
`INVARIANT: INNN` and a configured oracle. `resume` compares State's Branch and Revision with Git, never writing State.
