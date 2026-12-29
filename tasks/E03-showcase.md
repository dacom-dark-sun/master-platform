# E03 — Личная витрина мастера (`/@slug`), медиа и SEO

- **Статус:** `todo`
- **Покрытие:** `FR8–FR15`, `NFR1`, `NFR4`, `NFR19`

## Задачи

- [ ] Миграция `masters`, `catalog_items` (суммы в `*_kopeks BIGINT`, настройки оплаты, самовывоза с контактом/графиком, доставки СДЭК/Почта, бонусов, индексации)
- [ ] Слой `domain/showcase` + `application/showcase` (CRUD витрины и 4 категорий позиций с предоплатами, валидация `slug`, загрузка фото)
- [ ] Адаптер `infrastructure/s3` (S3 РФ + `spawn_blocking` перекодировка в WebP ≤ 300 КБ)
- [ ] Серверная инъекция OpenGraph, `noindex` и `window.__INITIAL_STATE__` в `web_embed` для `/@slug`
- [ ] Боевые экраны `MasterShowcase.vue`, `PublicStorefront.vue`, `ProfileSettings.vue` на реальном API
- [ ] Интеграционные тесты и Playwright-скриншоты витрины (390px/1280px, светлая/тёмная) + обновление `docs/architecture-map.md`

## Обязательные аудиты перед закрытием

- [ ] **Технический аудит (`opencode-go/deepseek-v4.1-flash`):** `pending`
- [ ] **Визуальный аудит (субагент `reviewer` по скриншотам CI):** `pending`
