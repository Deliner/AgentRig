# State

## Focus

RIG-230, VAC приведения репозитория к лимиту 6: разобранный исходник и классификации Rust — лист
`structural_lint/source_reading`.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 7d5dc113ad37d2c91408a62234fee7584532a76d
Черновики Ledger/Backlog/RIG-218..227 не относятся к карточке и не индексируются.

## Progress

`languages/rust/exemptions` переехал в `source_reading` вместе с `Code`, `text`, обходом узлов и `Project`;
`Measurement` принадлежит `rule_identities`; ссылки решений перенесены, среди них исключение D127, переехавшее
вместе с `text`. Выполнено 8 из 11 папок, замыслы остальных — в results/dependents-triage.md.

## Verification

`just candidate lint --root .` без находок; `just run test -- structural_lint::` 358 passed;
`just check --only memory` PASS.

## Blockers

Нет.

## Next action

`project_config`, затем `command_runner` и фасад `structural_lint`.
