# Aurora Desk — чек-лист перед публичным запуском

Этот список покрывает шаги, которые требуют ваших аккаунтов, сертификатов и секретов. Всё, что можно было сделать в коде, уже реализовано.

## 1. Сайт и магазин

- [ ] Задеплоить обновлённый `store` (Docker Compose на VPS с volume `/data` или Render с платным persistent disk).
- [ ] Указать `PUBLIC_BASE_URL` с вашим HTTPS-доменом.
- [ ] Задать `ADMIN_TOKEN` (длинная случайная строка) и открыть `/workshop-admin` для модерации.
- [ ] Задать `LICENSE_PRIVATE_KEY_B64` и `WALLSCAPE_LICENSE_PRIVATE_KEY` в секретах хостинга (не коммитить).
- [ ] Настроить оплату: `PAYMENT_PROVIDER=yookassa` + `YOOKASSA_SHOP_ID`/`YOOKASSA_SECRET_KEY` и webhook `https://<домен>/api/payments/webhook/yookassa`, либо `generic` с `GENERIC_WEBHOOK_SECRET`.
- [ ] Настроить почту: `EMAIL_PROVIDER=resend`, `RESEND_API_KEY`, проверенный `EMAIL_FROM`.
- [ ] Настроить Telegram-бота: `TELEGRAM_BOT_TOKEN`, `TELEGRAM_MODE=webhook`, `TELEGRAM_WEBHOOK_URL`, `TELEGRAM_WEBHOOK_SECRET`.
- [ ] Опубликовать аватарку и обложку бота из `assets/aurora-desk-bot/` (аватарка — BotFather → Edit Bot → Edit Botpic; обложка — для превью/канала). Для аватарок GitHub, Telegram-канала и Discord использовать `brand/aurora-desk-logo-512.png` или `store/web/assets/icon-512.png`.
- [ ] Проверить тестовую покупку, выдачу ключа, письмо и Telegram-уведомление.
- [ ] Проверить публикацию, модерацию, жалобу, рейтинг, обновление и удаление работы в `/workshop`.

## 2. WallScape (macOS)

- [ ] Собрать проект на реальном Mac (`cargo tauri build`) после последних изменений.
- [ ] Проверить студию, установку обоев из «Мастерской», `scene.pkg`, экран блокировки (обычные обои и сцены) и восстановление исходной картинки при выходе.
- [ ] Получить Apple Developer ID Application, подписать и нотаризовать `.app`/`.dmg` (без этого Gatekeeper блокирует запуск).
- [ ] Добавить секреты подписи/нотаризации в GitHub Actions и выпустить новую версию (например, `v3.1.0`) с `--prerelease --latest=false` и обновлением `tauri-channel/latest.json`.
- [ ] Проверить установку и обновление у пользователя старой версии.

## 3. DeskPilot (Windows)

- [ ] Собрать установщик/бинарник на Windows после последних изменений.
- [ ] Проверить вкладку «Мастерская»: установка темы и набора макросов, публикация темы и набора макросов, обновление после установки.
- [ ] Подписать exe/установщик сертификатом Code Signing (SmartScreen).
- [ ] Настроить автообновление (`update_feed_url`/`update_token` или Tauri updater) и выпустить новую версию.
- [ ] Проверить установку на чистой Windows 10/11.

## 4. Мастерская и сообщество

- [ ] Опубликовать правила пользовательского контента и порядок жалоб на странице мастерской (раздел «Правила простые» уже есть на `/workshop`).
- [ ] Настроить регулярный просмотр `/workshop-admin` (новые работы и жалобы).
- [ ] Сделать резервные копии `store/data` (SQLite + `workshop/`).
- [ ] При необходимости добавить внешний антивирусный скан загружаемых ZIP/JSON (сейчас форматы строго валидируются, исполняемые файлы в веб-обоях запрещены).

## 5. Git

- [ ] Проверить, что секреты не попали в коммиты, и сделать `git push` в `AuroraDesk/wallscape` и `AuroraDesk/DeskPilot`.
- [ ] Убедиться, что CI/Release зелёные после пуша.
