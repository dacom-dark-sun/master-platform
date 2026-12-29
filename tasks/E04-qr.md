# E04 — Размеченные QR-коды и бессрочная метка источника

- **Статус:** `todo`
- **Покрытие:** `FR16–FR20`, `NFR16`, `NFR22`

## Задачи

- [ ] Миграция `qr_codes` (код, метка, приветственные баллы, закрепление, статистика сканов)
- [ ] Слой `domain/qr` + `application/qr` (создание, закрепление в «Заказах», учёт сканирований, статистика)
- [ ] Нативный генератор печатных макетов PNG/SVG/PDF (`qrcode`, уровень коррекции M/Q) в `infrastructure/export/qr_renderer.rs`
- [ ] Composable `useQrSource.ts` (`localStorage` + first-party cookie + передача через OAuth `state` без срока сброса)
- [ ] Боевой экран `MasterQrCodes.vue` и шторка показа/скачивания QR
- [ ] Тесты бессрочного закрепления источника и валидности PNG/SVG/PDF + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [ ] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `pending`
- [ ] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `pending`
