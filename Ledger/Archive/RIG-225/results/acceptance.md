# RIG-225 — проверка приёмки

Ветка `feature/RIG-225-mode-behavior`. Поведение записано текстом в CLAUDE.md и AGENTS.md (абзац о режимах в «Resume
and scope», одобрен пользователем через `just approve`) и в навыках edit-backlog, edit-glossary,
propose-protected-change и repair. Проверка средствами rig вне рамок карточки, поэтому свидетельство — текст правил.

- AC1 — выполнено: CLAUDE.md и AGENTS.md велят в master ничего не спрашивать, решать по стандартам репозитория,
  отчитываться в чате и не делать правку, которая ждёт `just approve`, называя её в отчёте; edit-backlog и
  edit-glossary ограничивают согласие режимом slave; propose-protected-change велит в master не предлагать правку
  файлов режима и стандартов и не спрашивать о ней, а называть её в отчёте; propose-protected-change и repair велят
  в master самому исправлять неверную конфигурацию.
- AC2 — выполнено: в slave те же тексты велят спрашивать решения, согласия и одобрения, как прежде.
- AC3 — выполнено: CLAUDE.md и AGENTS.md велят начинать только порученную работу в любом режиме.
- AC4 — выполнено: CLAUDE.md и AGENTS.md говорят, что оба режима держат одни стандарты; правило «never weakening
  thresholds or selectors to pass» не зависит от режима.
