# E06 — Изолированная CRM, бонусный баланс и «Мои мастера»

- **Статус:** `done`
- **Покрытие:** `FR30–FR42`, `NFR5`, `NFR7`

## Задачи

- [x] Миграция `master_clients`, `bonus_ledger` (с `idempotency_key UNIQUE` и бессрочным `source_qr_id` / `source_label`)
- [x] Use cases `application/crm`: автосоздание клиента, ручное добавление и склейка офлайн-карточки при входе по контакту, заметки, поиск с cursor-пагинацией, транзакционные операции `bonus_ledger`, список «Мои мастера»
- [x] Потоковый экспорт всей CRM в CSV (UTF-8 BOM) и `.xlsx` (`rust_xlsxwriter`) из Профиля (`≤ 5 сек` на 5 000 записей)
- [x] Боевые экраны `MasterClientsPage.vue`, `ClientMastersPage.vue` и блок экспорта в `ProfileSettingsPage.vue`
- [x] Строгие интеграционные тесты изоляции тенантов (`403` на чужие CRM/заказы/экспорт) + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [x] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `PASS` (раунд 4, `2026-12-29`, 0 P0 / 0 P1, `/tmp/mp-audits/E06-20261229T234637Z-tech-audit.md`)
- [x] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `PASS` (раунд 2, `2026-12-29`, CI `52638204734`, 0 P0 / 0 P1)

## Журнал закрытия

- **Дата закрытия:** `2026-12-29`
- **Финальный зелёный CI:** `52639344617` (`3dc0eb4`)
- **Tech Audit (`deepseek-v4.1-flash`):** `PASS`
- **Visual Audit (`reviewer`):** `PASS`
