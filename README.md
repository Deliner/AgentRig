# AgentRig

AgentRig is a structural linter for agent-native software development, plus the environment that applies it: YAML
configuration, skills and hooks for Codex and Claude Code. The Rust worker supplies verified atomic changes (VACs),
recovery state, durable decisions, executable invariants and Git delivery. Deterministic checks support development
quality; model judgments remain probabilistic.

The worker is the product: each first-level directory of Project is one feature with a two-word name, except
system_access, settings_model and tests, which the features use. tooling holds development launchers, distribution and
Python verification configuration. Projects select capabilities through configuration modules in `.agentrig/`,
including a separate lint configuration; `agentrig-lint` also runs independently against external projects. See
[consumer setup and configuration](Project/project_setup/README.md).

Download the Linux x86_64 or macOS arm64 binaries from [GitHub releases](https://github.com/Deliner/AgentRig/releases).
Verify the accompanying SHA-256 file, extract the archive and put `agentrig` and `agentrig-lint` on PATH. The Linux
build targets Ubuntu 24.04 or compatible glibc 2.39+ systems. Install Git, Just and your project's tools; read-only
commands use bubblewrap on Linux and the built-in sandbox-exec on macOS.

Create an environment with `agentrig init --root ./my-project --interactive` or non-interactively with
`agentrig init --root ./my-project --key KEY`, where KEY is the queue key of 2 to 10 uppercase Latin letters. Run the
installed binary's `config-check` and `doctor` from the consumer. Consumer projects use the shipped executable and their
own checks; they do not need this repository's Rust build or test suite.

This project is [MIT licensed](LICENSE). The binary archive includes dependency licenses and attribution. See [release
notes](tooling/distribution/RELEASE.md).

To develop AgentRig, start with [repository instructions](AGENTS.md), run `just bootstrap` once, then `just resume`. The
bootstrap installs a verified development revision; `just candidate ...` separately builds the product being edited. See
[development and distribution](tooling/distribution/README.md). [.agentrig](.agentrig) owns paths, commands,
checks, hook routes and oracle bindings. `just list` lists configured commands; `just --list` lists thin recipes. Run
catalog commands with `just run NAME -- ARGS`.

- [Scaffold guide](Project/project_setup/README.md): installation, configuration, memory schemas, recovery and
  Git lifecycle.
- [Linter guide](Project/cli_dispatch/README.md): rule semantics, languages, selectors, severity and repair skills.
- [Independent examples](Project/tests/examples/README.md): Python and Rust consumers and repeatable
  measurements.
- [Feature delivery skill](Project/project_setup/skills/execute-plan-feature/SKILL.md): VACs, evolving the plan,
  blockers and branch handoffs.

A card goes from `Ledger/Drafts/`, where a thought waits unfinished, through `Ledger/Backlog/`, which holds agreed
cards without priority, to `Ledger/Plan/`, the work selected for execution now; `just ledger` lists, moves and deletes
them. `Ledger/Archive/` retains completed outcome cards;
[State](Ledger/State.md) records the current task and next action. Compare State with Git before following it.
[Decisions](Ledger/Decisions.md) links current owners and preserves historical rationale;
[Invariants](Ledger/Invariants.md) links executable behavior checks. Detailed historical decisions are evidence, not a
second set of current instructions; the index identifies their successors.

The runtime lives in Project. Skills have one source in Project/project_setup/skills; .agentrig/skills links to it,
Codex and Claude Code reach it through .agents/skills and .claude/skills, and installed packages embed those same files.
Git and agent registrations are thin adapters. The gate runs
against the actual staged tree at commit and the integration candidate before merge, selecting tests affected by the
commit or the whole branch. It validates configured contracts and checks; semantic atomicity and acceptance adequacy
remain the executing agent's responsibility.
