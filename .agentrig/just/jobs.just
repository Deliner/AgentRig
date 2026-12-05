# What: invoke jobs; Why: use the configured native runtime.
jobs:
    @.agentrig/bin/agentrig jobs --root .

# What: invoke job-status; Why: use the configured native runtime.
job-status *args:
    @.agentrig/bin/agentrig job-status --root . "$@"

# What: invoke job-logs; Why: use the configured native runtime.
job-logs *args:
    @.agentrig/bin/agentrig job-logs --root . "$@"

# What: invoke job-start; Why: use the configured native runtime.
job-start *args:
    @.agentrig/bin/agentrig job-start --root . "$@"

# What: invoke job-stop; Why: use the configured native runtime.
job-stop *args:
    @.agentrig/bin/agentrig job-stop --root . "$@"

# What: invoke job-cleanup; Why: use the configured native runtime.
job-cleanup *args:
    @.agentrig/bin/agentrig job-cleanup --root . "$@"
