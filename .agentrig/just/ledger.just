# What: invoke ledger; Why: use the configured native runtime.
ledger *args:
    @.agentrig/bin/agentrig ledger --root . "$@"
