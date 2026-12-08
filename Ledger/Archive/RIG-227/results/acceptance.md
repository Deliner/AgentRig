# RIG-227 — проверка приёмки

Ветка `feature/RIG-227-ledger-check`.

| Критерий | Итог | Свидетельство |
|---|---|---|
| AC1 | выполнен | тест `the_ledger_is_checked_only_as_a_configured_check`; отказ с файлом и строкой проверяют тесты glossary |
| AC2 | выполнен | прежние тесты `memory-check` проходят через `check --only ledger` с теми же ожиданиями |
| AC3 | выполнен | поиск по `Project`: `memory-check` остался только в тесте отказа; Decisions и Archive не переписаны |
| AC4 | выполнен | тесты `init` и отказа на `kind: memory`; в репозитории `--only ledger` — PASS, `--only memory` — unknown check |

Все 715 тестов прошли (`just test`). Переход рига сделан в два шага: сначала закреплён рантайм, принимающий оба имени,
затем имя `memory` убрано.
