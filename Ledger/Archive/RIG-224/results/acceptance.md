# RIG-224 — приёмка

Проверено на ветке `feature/RIG-224-modes` тестами затронутых групп: `agent_hooks::tests` (53),
`change_delivery`, `project_setup`, `cli_dispatch`, `project_config` и I023 `init_matches_the_rig_setup_except_listed_differences`
после одобрения пользователем рецептов, `justfile`, `commands.yaml` и NorthStar.

Режим хранится в `.cache/runtime/mode` (`Project/project_config/mode.rs`); `Protection` различает файлы, закрытые
агенту, и файлы, ждущие одобрения, по режиму (`Project/project_config/protection.rs`).

## Критерии

- **AC1 — выполнен.** `Project/agent_hooks/tests/modes.rs`: без записи действует slave; начало сессии называет
  режим, следующий вызов молчит, после переключения пользователем первый вызов называет новый режим, новая сессия —
  его же; нечитаемая запись отказывает с «could not read the mode». `Project/agent_hooks/tests/protected.rs`: агенту
  `just master` и `just slave` отказаны, запись режима закрыта. Режим лежит в каталоге рантайма вне Git, поэтому
  переживает смену ветки; уборку после merge он переживает (`change_delivery/git/tests/sweep.rs`).
- **AC2 — выполнен.** `agent_hooks/tests/modes.rs`: в master правка и shell-запись `.agentrig/commands.yaml`,
  `checks.yaml`, `bin/agentrig`, `just/delivery.just` и `justfile` проходят, файлы режима и стандартов, `.git` и записи
  рантайма отказаны; в slave отказаны и `commands.yaml`. `change_delivery/git/tests/modes.rs`: в master коммит
  изменения команд и нового исключения lint проходит без approve, коммит каждого файла режима и стандартов отказан с
  его путём, после переключения в slave коммит команд отказан. `change_delivery/git/tests/pin.rs`: в master
  `propose-pin HEAD` ставит и закрепляет gated HEAD, коммит проходит без approve; другую ревизию, грязное дерево и
  упавший gate отказывает; в slave готовит предложение для approve. CLAUDE.md, AGENTS.md и NorthStar теперь защищены
  и в slave: slave не разрешает больше master (D246).
- **AC3 — выполнен.** `project_setup/initialization/tests/layout.rs`: `init` пишет `mode.just` с `master` и `slave`,
  в `delivery.just` нет consent, `consent`, `revoke-consent` и `consented-pins` дают `unknown command`. Рецепты
  репозитория совпадают с `init` (I023).
- **AC4 — выполнен.** Gate не читает режим: в master `propose-pin` отказывает при упавшем branch gate
  (`pin.rs`), коммит проходит через те же проверки pre-commit в обоих режимах.
- **AC5 — выполнен.** `Ledger/NorthStar.md`, одобренный пользователем: защищённые файлы и закрепление меняются с
  одобрения пользователя или, кроме файлов режима и стандартов, в режиме master, который включил пользователь.
