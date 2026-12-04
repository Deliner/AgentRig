# State

## Focus

RIG-223: `just approve` кладёт каждый одобренный файл новым файлом (временный файл и переименование), сохраняя права.
Plan выбран пользователем: RIG-223, RIG-224, RIG-225 по порядку номеров.

## Workspace

Branch: feature/RIG-223-atomic-approve
Revision: 47d120323399cd10d00e9bb92e079a1aa98051cc

## Progress

VAC 1: `Overlay::apply` и `Applied::restore` пишут через `replace_with_permissions` в
`Project/shared/atomic_files/replacement.rs`: существующий файл сохраняет свои права, новый получает права
предложенного. Тесты: `an_overlay_puts_every_file_as_a_new_file_with_kept_or_proposed_permissions` и проверки inode и
прав в `approve_applies_a_valid_proposal_and_restores_the_files_after_an_invalid_one`.

## Verification

`just run test -- overlay`: 2 passed. `just run test -- approve_applies_a_valid_proposal`: 1 passed.

## Blockers

None.

## Next action

Закоммитить VAC 1, затем записать приёмку в results/, перенести RIG-223 в Archive, `just propose-pin HEAD`.
