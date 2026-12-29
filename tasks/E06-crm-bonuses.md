# E06 — Изолированная CRM, бонусный баланс и «Мои мастера»

- **Статус:** `todo`
- **Покрытие:** `FR30–FR42`, `NFR5`, `NFR7`

## Задачи

- [ ] Миграция `master_clients`, `bonus_ledger` (с `idempotency_key UNIQUE` и бессрочным `source_qr_id` / `source_label`)
- [ ] Use cases `application/crm`: автосоздание клиента, ручное добавление и склейка офлайн-карточки при входе по контакту, заметки, поиск с cursor-пагинацией, транзакционные операции `bonus_ledger`, список «Мои мастера»
- [ ] Потоковый экспорт всей CRM в CSV (UTF-8 BOM) и `.xlsx` (`rust_xlsxwriter`) из Профиля (`≤ 5 сек` на 5 000 записей)
- [ ] Боевые экраны `MasterClients.vue`, `ClientMasters.vue` и блок экспорта в `ProfileSettings.vue`
- [ ] Строгие интеграционные тесты изоляции тенантов (`403` на чужие CRM/заказы/экспорт) + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [ ] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `pending`
- [ ] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `pending`
