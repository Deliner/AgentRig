# What: invoke master; Why: use the configured native runtime.
master:
    @.agentrig/bin/agentrig master --root .

# What: invoke slave; Why: use the configured native runtime.
slave:
    @.agentrig/bin/agentrig slave --root .
