# What: invoke lint; Why: use the configured native runtime.
lint *args:
    @.agentrig/bin/agentrig lint --root . "$@"

# What: invoke lint-rules; Why: use the configured native runtime.
lint-rules:
    @.agentrig/bin/agentrig lint-rules --root .

# What: invoke lint-config-check; Why: use the configured native runtime.
lint-config-check *args:
    @.agentrig/bin/agentrig lint-config-check --root . "$@"

# What: invoke lint-rule; Why: use the configured native runtime.
lint-rule *args:
    @.agentrig/bin/agentrig lint-rule --root . "$@"

# What: invoke lint-explain; Why: use the configured native runtime.
lint-explain *args:
    @.agentrig/bin/agentrig lint-explain --root . "$@"

# What: invoke lint-edges; Why: use the configured native runtime.
lint-edges *args:
    @.agentrig/bin/agentrig lint-edges --root . "$@"

# What: invoke lint-tree; Why: use the configured native runtime.
lint-tree *args:
    @.agentrig/bin/agentrig lint-tree --root . "$@"

# What: invoke lint-structure; Why: use the configured native runtime.
lint-structure *args:
    @.agentrig/bin/agentrig lint-structure --root . "$@"
