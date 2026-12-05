# What: invoke commands; Why: use the configured native runtime.
list:
    @.agentrig/bin/agentrig commands --root .

# What: invoke run; Why: use the configured native runtime.
run *args:
    @.agentrig/bin/agentrig run --root . "$@"

# What: invoke run read; Why: use the configured native runtime.
read *args:
    @.agentrig/bin/agentrig run read --root . "$@"

# What: invoke run write; Why: use the configured native runtime.
write *args:
    @.agentrig/bin/agentrig run write --root . "$@"

# What: invoke run build; Why: use the configured native runtime.
build *args:
    @.agentrig/bin/agentrig run build --root . "$@"

# What: invoke run test; Why: use the configured native runtime.
test *args:
    @.agentrig/bin/agentrig run test --root . "$@"

# What: invoke skill; Why: use the configured native runtime.
skill *args:
    @.agentrig/bin/agentrig skill --root . "$@"

# What: invoke reassess; Why: use the configured native runtime.
reassess *args:
    @.agentrig/bin/agentrig reassess --root . "$@"

# What: invoke sync; Why: use the configured native runtime.
sync:
    @.agentrig/bin/agentrig sync --root .
