# Decisions

The choices in force. Read a record with `just decision DNNN`.

Next: D304

| ID | Решение | Область | Мотив |
| --- | --- | --- | --- |
| D005 | Route agent shell commands through one Just gateway over a logged command catalogue | структура | безопасность |
| D013 | Keep recovery context in one versioned State.md reconciled with live Git on resume | хранение | простота |
| D015 | Run agent hooks and Git guards in one native Rust binary with no script fallback | исполнение | цена для агента |
| D016 | Own lint measurements in one native engine with a compiled rule registry and strict configuration | структура | простота |
| D017 | Analyze source with Tree-sitter handlers sharing one parse per file, without type inference | зависимость | корректность |
| D018 | Share one loader and target selector between lint and the configuration check | структура | корректность |
| D020 | Serve every project from one runtime and keep one physical skill tree for discovery and packaging | структура | корректность |
| D022 | Keep only the latest check attempt, bound to HEAD and content, in the transient runtime directory | хранение | корректность |
| D026 | Use strict YAML, decoded at one typed boundary, as the only configuration format | обмен | корректность |
| D027 | Develop with a pinned installed runtime and build the candidate separately | сборка | корректность |
| D028 | Keep contracts beside their directories and check measured dependency edges with one shared policy | структура | простота |
| D034 | Contain jobs with process groups and sandbox read commands per platform | исполнение | кроссплатформенность |
| D035 | Select merge tests by applying the affected-path map to the whole branch diff | алгоритм | цена для агента |
| D037 | Share one reference-comment parser; lint judges form, the memory check judges existence | структура | простота |
| D038 | Hold configuration in one-section modules under a fixed .agentrig/ directory | хранение | цена для агента |
| D039 | Import grouped recipe files from a recipe-free root justfile | структура | цена для агента |
| D043 | Limit directory contracts to purpose, files and directories | модель данных | простота |
| D047 | Merge all hook requirements of an event in one dispatcher with per-session delivery state | исполнение | цена для агента |
| D053 | Compare init delivery with the live configuration by test, with listed worker-only checks | сборка | корректность |
| D066 | Call libc through unsafe FFI for process identity and group control under one soundness contract | зависимость | внешнее ограничение |
| D091 | Cleanup of a child that failed to attach discards its own errors | исполнение | корректность |
| D092 | Job run directory is a temporary directory persisted with keep() | хранение | корректность |
| D094 | Macro arguments are re-parsed as a call list to run the call detectors | алгоритм | корректность |
| D095 | Output drain stops by poll after child exit; signal defaults are restored by libc | исполнение | корректность |
| D098 | Lint handlers inspect a syntax tree or a whole document; TOML is read by the toml crate | структура | простота |
| D103 | Unsafe in macros is found by token, not by re-parsing the body | алгоритм | корректность |
| D105 | Disallowed paths are matched on resolver output, not on source text | алгоритм | корректность |
| D107 | Crate-wide deny of unsafe, lifted only on the jobs module | сборка | корректность |
| D108 | Reader exit flag is Release/Acquire and loaded before poll | исполнение | корректность |
| D109 | One console module of functions owns all printing | структура | корректность |
| D113 | Best-effort libc calls ignore results; info<T> requires plain data | исполнение | корректность |
| D127 | One owner slices node text from source under a lint exception | структура | простота |
| D129 | Rule kind Display reuses the serde name and drops the impossible error | модель данных | простота |
| D133 | Rule kinds are family enums under an untagged wrapper | структура | цена для агента |
| D134 | A kind name is parsed by the family enums, not by the shipped list | алгоритм | корректность |
| D136 | Architecture analysis measures macros, includes and globs without expansion | алгоритм | качество результата |
| D141 | Keep incomplete-analysis issues apart from violations; absence claims run only on complete analysis | модель данных | корректность |
| D142 | One function yields the coupling edges that budgets, findings and edge listings all use | структура | корректность |
| D144 | Take a test file's module path from a tolerant walk of the declared module tree, not the resolver | алгоритм | корректность |
| D146 | Flag test edges when built and filter in the budget, instead of dropping them at extraction | модель данных | корректность |
| D148 | Find panics in macro_rules bodies by token patterns, not by re-parsing them as Rust | алгоритм | корректность |
| D150 | Commit one runtime per platform behind a constant POSIX launcher | хранение | кроссплатформенность |
| D156 | Keep foreign std enum comparisons as equality under an exception instead of full matches | структура | простота |
| D159 | Build the latency measurement as a cargo example that the gate's Clippy compiles | сборка | качество результата |
| D160 | Reuse staged builds through recorded file times and a cargo target used only by staged runs | хранение | производительность |
| D161 | Move each staged export onto a freshly created temporary path reused across runs | хранение | корректность |
| D173 | Name the Rust version in one root rust-toolchain.toml that rustup applies to every call | сборка | простота |
| D174 | Embed the toolchain file and compare its channel with the project's rustc without editing the project | сборка | простота |
| D176 | Deny unused dependencies and resolve only versions at least three days old, in the rig only | зависимость | безопасность |
| D179 | Push base and feature separately, the feature with a lease, from a runtime command | обмен | корректность |
| D182 | Set CARGO_ENCODED_RUSTFLAGS from the rig's list for every launched process | исполнение | безопасность |
| D188 | Install skills once, link agent directories to them and name paths through the caller's directory | структура | цена для агента |
| D189 | Wire the rig like a project, its service launcher only forwarding to the development launcher | структура | простота |
| D190 | Give an unborn base an empty-tree commit without touching the index or running hooks | алгоритм | корректность |
| D191 | Reset State from the post-commit hook and integration so a stale one shows as the empty template | исполнение | цена для агента |
| D193 | Run a read command unsandboxed only after a probe proves its directory refuses writes | исполнение | безопасность |
| D195 | Keep AGENTS.md and CLAUDE.md as two byte-equal files checked by lint, not an import or link | структура | кроссплатформенность |
| D196 | Read written paths from path-program operands and match routes by literal prefix overlap | алгоритм | цена для агента |
| D198 | Own program language names in one table separate from the lint handler registry | модель данных | корректность |
| D199 | Normalize path spelling in the shared resolver to the names the file system stores | алгоритм | кроссплатформенность |
| D200 | Classify every tool call in one place, refuse unknown ones and exit 2 when the hook cannot start | структура | безопасность |
| D201 | Guard shell text by quoting, resolve recipes from the generated table and pin --root first | алгоритм | безопасность |
| D202 | Parse denied flags into typed forms matching parser spellings; allow operand-only arguments | модель данных | безопасность |
| D203 | Model command access as one enum enforced by the platform sandbox, with Git unconfined | исполнение | безопасность |
| D206 | Emit canonical classifications per file and compare them across files in rule evaluation | алгоритм | корректность |
| D213 | Agents propose enforcement changes; the user approves content, which the commit guard compares | хранение | безопасность |
| D217 | The rig is linted by both the installed pinned runtime and the candidate | сборка | корректность |
| D218 | Approval installs a proposed runtime first and writes the pin only after success | исполнение | корректность |
| D221 | Keep libc's deprecated Mach timebase binding for macOS CPU time | зависимость | простота |
| D222 | One owner outside the detectors lifts findings and reports unused exceptions | структура | корректность |
| D225 | File-use rules read the dependencies the architecture rules resolve | структура | простота |
| D227 | Python package initialization is a dependency relation separate from use | модель данных | корректность |
| D229 | Foreign traits are recognized from one file; an undecided binding counts as the project's | алгоритм | простота |
| D230 | Required compaction is a working-copy record: merge writes, hook refuses, session start clears | исполнение | внешнее ограничение |
| D232 | The release profile compiles incrementally | сборка | производительность |
| D238 | A cargo oracle is bound to its file by a module walk shared with the configuration check | алгоритм | корректность |
| D239 | The Clippy profile is one list inside the runtime, run by lint itself | структура | корректность |
| D240 | Each Clippy profile entry names its own repair skill | структура | корректность |
| D246 | The user's mode is an uncommitted runtime record, slave when absent | хранение | корректность |
| D247 | A skill counts as read when the hook passes the skill command, not from the transcript | исполнение | корректность |
| D250 | The commit guard returns reasons and the command dispatch words the refusal | структура | простота |
| D251 | A complexity checkpoint is answered by a command, not read from the conversation record | обмен | внешнее ограничение |
| D253 | Runtime records closed to agents lie in one records directory | хранение | корректность |
| D254 | The sandbox, not command-line reading, refuses undeclared writes under routed paths | исполнение | безопасность |
| D261 | Lint settings are compared structurally; only recognized tightening passes without approval | алгоритм | безопасность |
| D262 | One table of rig commands drives init, sync, the shell guard and the listing | структура | корректность |
| D263 | The installer's recipe runs its argv without the runtime | сборка | простота |
| D264 | Generated recipes are checked by regenerating from the exported index | алгоритм | корректность |
| D266 | A proposed git operation is stored as git's arguments only and removed before it runs | обмен | безопасность |
| D271 | Sync recognizes rig hook routes by the launcher's hook command and keeps other entries | алгоритм | корректность |
| D272 | Sync inserts missing settings as text instead of re-encoding configuration modules | алгоритм | качество результата |
| D274 | Context size is read from the last message iteration of a response | алгоритм | внешнее ограничение |
| D275 | An argument that is not valid shell words is split at whitespace and quotes | алгоритм | корректность |
| D276 | Repair rights come from path settings and the mode record, with no stored last-valid protection | хранение | простота |
| D277 | One summary-rule text feeds the merge requirement and the generated mod | структура | простота |
| D279 | Grammar names are types built only by compile-time checked macros | модель данных | корректность |
| D280 | The rig is the only registered agent hook and runs project hooks after its own checks | исполнение | безопасность |
| D281 | Keep the registry as the current state and tie it to code only by marks | хранение | цена для агента |
| D282 | A card's state is the directory it lies in; no index lists cards | хранение | простота |
| D283 | Drop the recorded file times of a staged export when its links or attribute files change | хранение | корректность |
| D284 | Complete the project's one Clippy file with the rig's thresholds and refuse weaker values and a second file | сборка | внешнее ограничение |
| D285 | Mark catalog processes for the reference guard and refuse branch copies and renames by their flags | исполнение | безопасность |
| D286 | An approved lint exception is identified by the line beneath, for unsafe code by the whole construct | модель данных | безопасность |
| D287 | Post-merge cleanup walks Git's ignored list file by file and keeps what has another owner | алгоритм | корректность |
| D288 | Read and write run any program under the sandbox; a file the project may lack is held absent | исполнение | безопасность |
| D289 | Features and named support lie directly in Project, entries hold no code, tests live in tests | структура | цена для агента |
| D290 | One filesystem owner whose errors name the action and path | структура | цена для агента |
| D291 | tree-sitter-rust is vendored with a local grammar fix and committed parser | зависимость | корректность |
| D292 | The Claude Code mod ships as a project plugin marketplace, installed as a protected copy | сборка | внешнее ограничение |
| D293 | One builder in diagnostics words every demand to read a skill | структура | простота |
| D296 | The merge accepts a review when its revision merges cleanly with the base into the head | алгоритм | цена для агента |
| D297 | Inputs of tests are the project files whose paths the Rust sources hold as literals | алгоритм | корректность |
| D298 | Project skills lie in a directory of their own and name their paths in the frontmatter | структура | простота |
| D299 | Ship the Rust capability list as one embedded text file checked against the rig's project skill | структура | простота |
| D300 | The directory of the project skills may be missing and is then held absent, not created | исполнение | цена для агента |
| D302 | Clippy's denied profile is capped at warnings, and its two messages that reject the visibility unopened-pub asks for are dropped | алгоритм | корректность |
| D303 | The root .gitignore that Git stores hides .tmp/, beside the ignore file that feature-start writes | хранение | корректность |
