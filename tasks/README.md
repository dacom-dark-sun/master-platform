# Реестр задач и эпиков — master-platform

Единый локальный трекер автономной реализации MVP (по образцу Благороста). Перед продолжением работы после сброса контекста открывай первый эпик со статусом `in_progress` (или следующий `todo`).

| Эпик | Название | Статус | Тех. аудит (`deepseek-v4.1-flash`) | Виз. аудит (`reviewer`) | Файл |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **E01** | Каркас, чистая архитектура, гейты и CI/CD + деплой на `app-1` | `done` | `PASS` | `PASS` | [E01-foundation.md](E01-foundation.md) |
| **E02** | Единый аккаунт, вход (OAuth + Email OTP) и 152-ФЗ | `done` | `PASS` | `PASS` | [E02-identity.md](E02-identity.md) |
| **E03** | Личная витрина мастера (`/@slug`), медиа и SEO | `done` | `PASS` | `PASS` | [E03-showcase.md](E03-showcase.md) |
| **E04** | Размеченные QR-коды и бессрочная метка источника | `done` | `PASS` | `PASS` | [E04-qr.md](E04-qr.md) |
| **E05** | Заявки, жизненный цикл заказов, передача и SSE | `done` | `PASS` | `PASS` | [E05-orders-sse.md](E05-orders-sse.md) |
| **E06** | Изолированная CRM, бонусный баланс и «Мои мастера» | `done` | `PASS` | `PASS` | [E06-crm-bonuses.md](E06-crm-bonuses.md) |
| **E07** | Каналы уведомлений, боты, очередь `jobs` и анонсы | `done` | `PASS` | `PASS` | [E07-messaging.md](E07-messaging.md) |
| **E08** | Панель оператора 152-ФЗ и агент-готовое API | `done` | `PASS` | `PASS` | [E08-operator-api.md](E08-operator-api.md) |
| **E09** | Сквозной визуальный аудит, релизный бинарник и приёмка | `done` | `PASS` | `PASS` | [E09-acceptance.md](E09-acceptance.md) |
| **E10** | Мультиканальные анонсы, контент-календарь и кросспостинг | `in_progress` | `pending` | `pending` | [E10-social-crossposting.md](E10-social-crossposting.md) |
