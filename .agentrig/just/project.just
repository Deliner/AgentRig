# What: install the runtime; Why: work before an installed runtime exists.
bootstrap *args:
    @bash tooling/distribution/bootstrap.sh "$@"

# What: invoke run candidate; Why: use the configured native runtime.
candidate *args:
    @.agentrig/bin/agentrig run candidate --root . "$@"

# What: invoke run candidate-lint; Why: use the configured native runtime.
candidate-lint *args:
    @.agentrig/bin/agentrig run candidate-lint --root . "$@"

# What: invoke run mypy; Why: use the configured native runtime.
mypy:
    @.agentrig/bin/agentrig run mypy --root .

# What: invoke run propose-pin; Why: use the configured native runtime.
propose-pin *args:
    @.agentrig/bin/agentrig run propose-pin --root . "$@"

# What: invoke run release; Why: use the configured native runtime.
release:
    @.agentrig/bin/agentrig run release --root .

# What: invoke run ruff; Why: use the configured native runtime.
ruff:
    @.agentrig/bin/agentrig run ruff --root .

# What: invoke run ruff-format; Why: use the configured native runtime.
ruff-format:
    @.agentrig/bin/agentrig run ruff-format --root .

# What: invoke run rustfmt; Why: use the configured native runtime.
rustfmt:
    @.agentrig/bin/agentrig run rustfmt --root .

# What: invoke run typos; Why: use the configured native runtime.
typos:
    @.agentrig/bin/agentrig run typos --root .

# What: invoke run vulture; Why: use the configured native runtime.
vulture:
    @.agentrig/bin/agentrig run vulture --root .
