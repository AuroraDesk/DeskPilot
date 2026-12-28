# Aurora Desk Store

<img src="../brand/aurora-desk-logo-512.png" alt="Aurora Desk" width="96" height="96" />

Мультитоварный магазин цифровых лицензий для приложений Aurora Desk: витрина, приём оплаты, автоматическая выдача Ed25519-ключей, письмо покупателю и Telegram-бот в одном Rust-сервисе.

## Что входит

- **Витрина** `store/web/` — каталог всех товаров из `store/products.json`, карточки, модальное окно покупки, страница успешной оплаты с ключом и инструкцией.
- **Backend** `store/src/` — Rust + SQLite (`rusqlite`), один бинарник `aurora-store`:
  - `POST /api/orders` — создаёт заказ и платёж;
  - `GET /api/orders/{id}` — статус заказа, ключ и ссылки после оплаты;
  - webhook-и: `/api/payments/webhook/yookassa`, `/api/payments/webhook/generic` (HMAC-SHA256), `/api/payments/webhook/mock` (только для локального теста);
  - `GET /api/products` — активный каталог;
  - `GET /api/admin/orders` — список заказов (заголовок `X-Admin-Token` или `?token=`);
  - `/downloads/*` — раздача сборок приложений с этого же сервера;
  - `/legal/eula` — текст EULA;
  - `/healthz` — проверка живости.
- **Лицензии** — сервер подписывает ключи приватным ключом Ed25519 из переменной окружения `LICENSE_PRIVATE_KEY_B64`:
  - товар с `license_kind: "deskpilot"` получает ключ формата `DP1.<payload>.<signature>` — полностью совместимый с DeskPilot (проверка офлайн, как раньше);
  - товар с `license_kind: "generic"` получает `<KEY_PREFIX>1.<payload>.<signature>` — формат для будущих приложений Aurora Desk;
  - товар с `license_kind: "wallscape"` получает ключ WallScape `WS1-...` (Ed25519), который подписывается ключом из `WALLSCAPE_LICENSE_PRIVATE_KEY` / `WALLSCAPE_LICENSE_PRIVATE_KEY_FILE` (локально `.secrets/wallscape_private.pem`). При `devices <= 1` ключ привязан к коду устройства покупателя, при `devices > 1` выпускается без привязки к одному устройству (`anyDevice = 1`) и код устройства для заказа не требуется.
- **Письма** — `EMAIL_PROVIDER=resend` (Resend API) или `log` (сохраняет `.eml` в `data/outbox` для локального теста).
- **Telegram-бот** — long polling или webhook, регистрируется автоматически при старте:
  - `/start` / `/products` — каталог всех товаров;
  - карточка товара, кнопка «Купить»;
  - запрос email → создание заказа → ссылка на оплату;
  - после оплаты webhook присылает ключ, ссылки и инструкцию в чат;
  - `/order <номер>` — статус заказа/ключ, `/cancel` — отмена ввода.
- **Мультитоварность** — витрина и бот читают `products.json`; чтобы добавить новое приложение, добавьте объект в массив `products`.

## Локальный запуск

Магазин автоматически читает `store/.env` (или `.env` в текущей папке). Уже заданные переменные окружения имеют приоритет над файлом. Для локального запуска достаточно заполнить `store/.env` по образцу `.env.example`:

```dotenv
PAYMENT_PROVIDER=mock
EMAIL_PROVIDER=log
PUBLIC_BASE_URL=http://localhost:8080
TELEGRAM_BOT_TOKEN=ТОКЕН_ИЗ_BOTFATHER
TELEGRAM_MODE=polling
```

Приватный ключ лицензий локально подхватывается из `.secrets\license_key.txt` (он в `.gitignore`); в продакшене задайте `LICENSE_PRIVATE_KEY_B64` в секретах хостинга. Затем из корня репозитория:

```powershell
Copy-Item dist\DeskPilot-2.0.0-windows-x64.zip store\downloads\DeskPilot-2.0.0-windows-x64.zip -Force
.\store\target\release\aurora-store.exe
```

Или запуск через Cargo:

```powershell
cargo run --manifest-path store\Cargo.toml
```

Не коммитьте `store/.env` — файл уже добавлен в `.gitignore`.

Откройте `http://localhost:8080`, выберите товар, введите email, нажмите «Купить» → откроется тестовая страница оплаты → «Оплатить (тест)». После этого откроется страница заказа с ключом; письмо появится в `store/data/outbox/*.eml`. Скопируйте ключ в DeskPilot («Настройки → Лицензия»).

Проверка API:

```powershell
Invoke-RestMethod http://localhost:8080/api/products
$order = Invoke-RestMethod -Method Post -Uri http://localhost:8080/api/orders -ContentType 'application/json' -Body '{"product_id":"deskpilot-pro","email":"buyer@example.ru","name":"Иван"}'
Invoke-RestMethod -Method Post -Uri http://localhost:8080/api/payments/webhook/mock -ContentType 'application/json' -Body (@{order_id=$order.order_id} | ConvertTo-Json)
Invoke-RestMethod http://localhost:8080/api/orders/$($order.order_id)
```

## Переменные окружения

См. `.env.example`. Ключевые:

| Переменная | Назначение |
|---|---|
| `PUBLIC_BASE_URL` | Публичный HTTPS-адрес магазина (для ссылок в письмах/чеках и возврата после оплаты) |
| `PAYMENT_PROVIDER` | `mock` (локально), `yookassa`, `generic` |
| `YOOKASSA_SHOP_ID`, `YOOKASSA_SECRET_KEY` | Реквизиты магазина ЮKassa |
| `GENERIC_WEBHOOK_SECRET` | Секрет HMAC для `/api/payments/webhook/generic` |
| `EMAIL_PROVIDER`, `RESEND_API_KEY`, `EMAIL_FROM` | Отправка писем |
| `TELEGRAM_BOT_TOKEN`, `TELEGRAM_MODE`, `TELEGRAM_WEBHOOK_URL`, `TELEGRAM_WEBHOOK_SECRET` | Telegram-бот |
| `LICENSE_PRIVATE_KEY_B64` | Приватный ключ Ed25519 (32 байта base64), **только в секретах хостинга** |
| `WALLSCAPE_LICENSE_PRIVATE_KEY` / `WALLSCAPE_LICENSE_PRIVATE_KEY_FILE` | PEM-ключ Ed25519 для ключей WallScape `WS1-` (локально `.secrets/wallscape_private.pem`) |
| `ADMIN_TOKEN` | Доступ к `/api/admin/orders` |
| `STORE_DATA_DIR`, `STORE_DOWNLOADS_DIR` | Папка БД/outbox и папка сборок |

Приватный ключ не коммитьте и не кладите в сборку. Для локального теста он читается из `.secrets/license_key.txt`, который уже в `.gitignore`.

## Платежи

### ЮKassa (рекомендуется для РФ)

1. Зарегистрируйте магазин в ЮKassa и получите `shop_id` и секретный ключ.
2. В настройках магазина укажите HTTP-уведомления на `https://<ваш-домен>/api/payments/webhook/yookassa` (события `payment.succeeded`, `payment.canceled`).
3. Установите `PAYMENT_PROVIDER=yookassa`, `YOOKASSA_SHOP_ID`, `YOOKASSA_SECRET_KEY`.
4. Сервер создаёт платёж через `/v3/payments` и возвращает `confirmation_url`; при webhook он **перечитывает платёж через API** и сверяет статус, `metadata.order_id` и сумму, поэтому подделка webhook невозможна.

### Generic webhook

Для другого платёжного сервиса: `PAYMENT_PROVIDER=generic`, задайте `GENERIC_WEBHOOK_SECRET` и отправляйте на `/api/payments/webhook/generic` JSON:

```json
{"order_id":"...","payment_id":"...","status":"paid","amount_kopecks":99900}
```

с заголовком `X-Signature: sha256=<hex HMAC-SHA256(raw_body, secret)>`.

## Telegram-бот

1. Создайте бота у [@BotFather](https://t.me/BotFather), получите токен и задайте `TELEGRAM_BOT_TOKEN`.
2. Для локального запуска: `TELEGRAM_MODE=polling` — бот сам забирает обновления, публичный HTTPS для него не нужен.
3. На хостинге: `TELEGRAM_MODE=webhook`, `TELEGRAM_WEBHOOK_URL=https://<ваш-домен>/api/telegram/webhook`, `TELEGRAM_WEBHOOK_SECRET=<случайная строка>`. При старте сервер вызовет `setWebhook`.
4. Бот использует тот же каталог и ту же БД, что и сайт. Если заказ создан в боте, после оплаты ключ автоматически приходит в чат.

## Бесплатный хостинг

В репозитории есть `render.yaml` и `store/Dockerfile` для [Render](https://render.com) (бесплатный тариф: 750 часов/мес, засыпает после 15 минут простоя, просыпается по HTTP-запросу; есть бесплатный PostgreSQL/Key Value, но **локальный SQLite на бесплатном тарифе без постоянного диска теряет данные при перезапуске/редеплое**).

Важно:
- Для реальных продаж подключите постоянный диск Render (платно) либо разместите сервис на VPS/хостинге с volume; иначе заказы в SQLite могут пропасть после рестарта. Для теста бесплатного тарифа достаточно.
- Деплой на Render требует вашего аккаунта: зайдите в Render → **New → Blueprint** → выберите репозиторий `AuroraDesk/DeskPilot` → Render прочитает `render.yaml` → заполните секретные переменные (`LICENSE_PRIVATE_KEY_B64`, `TELEGRAM_BOT_TOKEN`, `PUBLIC_BASE_URL` после получения домена, данные ЮKassa/Resend).
- После деплоя укажите `PUBLIC_BASE_URL=https://<выданный-домен>` и перезапустите сервис.
- Если Render недоступен из РФ, тот же Docker-образ (`store/Dockerfile`) разворачивается на любом VPS/хостинге с Docker: достаточно пробросить порт 8080 и задать переменные окружения.

## Как добавить ещё одно приложение

Добавьте в `store/products.json` новый объект:

```json
{
  "id": "my-app-pro",
  "name": "My App Pro",
  "tagline": "Короткое описание",
  "description": "Подробное описание",
  "price_rub": 650,
  "currency": "RUB",
  "license_kind": "generic",
  "plan": "pro",
  "days": 0,
  "devices": 1,
  "key_prefix": "MYAPP",
  "download_url": "/downloads/MyApp-1.0.0.zip",
  "eula_url": "/legal/eula",
  "instructions": "Инструкция по активации",
  "features": ["Функция 1", "Функция 2"],
  "badge": "",
  "active": true
}
```

Для DeskPilot-совместимых приложений используйте `"license_kind": "deskpilot"` — ключ `DP1...` подойдёт любому приложению с тем же публичным ключом. Для остальных — `"license_kind": "generic"`, ключ будет `<KEY_PREFIX>1.<payload>.<sig>` (payload — JSON с `product_id`, `product_name`, `name`, `email`, `plan`, `exp`, `issued`, подпись Ed25519).

## Мастерская (Aurora Workshop)

Раздел «Мастерская» на сайте (`/workshop`) — общий каталог пользовательских работ для WallScape и DeskPilot; отдельная служебная страница модерации — `/workshop-admin`.

- **Форматы:** WallScape — `.wsw` с `format: "wallscape.wallpaper/1"` (пресет студии) или `wallscape.web/1` (текстовые файлы веб-обоев); DeskPilot — JSON `deskpilot.package/1` с `kind: "theme"` или `"macros"`.
- **API:** `GET /api/workshop/items` (фильтры `app`, `kind`, `q`, `sort`, `limit`, `offset`, `client_id`; в ответе `rating_avg`, `rating_count`, `my_rating`, `liked`), `GET /api/workshop/items/{id}`, `/cover`, `/download`, `POST /api/workshop/items/{id}/like`, `/rating` (`{client_id, rating: 1..5}`), `/report` (`{client_id, reason, details}`), `/status`, `/update` (новый пакет/обложка/версия по `manage_token`), `/delete` (скрыть и удалить файлы автором), `POST /api/workshop/publish`.
- **Модерация и жалобы:** `GET /api/workshop/admin/items?status=pending|approved|rejected|deleted|all`, `POST /api/workshop/admin/items/{id}/approve|reject`, `GET /api/workshop/admin/reports?status=open`, `POST /api/workshop/admin/reports/{id}/resolve` (`{action: "dismiss"|"remove"}`), скачивание пакета модератором `/api/workshop/admin/items/{id}/download`; заголовок `X-Admin-Token` или `?token=`.
- **Защита:** встроенные лимиты запросов (публикация, обновление, оценка, жалоба), проверка форматов и запрет исполняемых файлов в веб-обоях, жалобы дедуплицируются по устройству; новые публикации и обновления получают статус `pending` и попадают в каталог только после `approve`. Для локального теста можно включить `WORKSHOP_AUTO_APPROVE=1`.
- **Хранение:** пакеты и обложки лежат в `store/data/workshop/<id>/`, метаданные — в таблицах `workshop_items`, `workshop_likes`, `workshop_ratings`, `workshop_reports` SQLite. На бесплатном Render без постоянного диска файлы и БД теряются при перезапуске — для постоянной работы используйте `docker-compose.yml` на VPS (volume `/data`) или платный persistent disk Render с `mountPath: /data`.
- **Переменные:** `STORE_WORKSHOP_DIR` (папка файлов), `WORKSHOP_MAX_MB` (лимит пакета, по умолчанию 40 МБ), `WORKSHOP_AUTO_APPROVE=0|1`.
- **Приложения:** WallScape подключается к адресу сайта из «Студия / Мастерская → Адрес мастерской», DeskPilot — из вкладки «Мастерская → Адрес мастерской`. По умолчанию используется `https://aurora-desk-store.onrender.com`; адрес можно сменить на свой домен или `http://localhost:8080` для теста.

## Постоянное хранение и деплой

Для VPS/сервера с Docker в корне репозитория есть `docker-compose.yml`:

```bash
cp store/.env.example store/.env   # заполните PUBLIC_BASE_URL, ADMIN_TOKEN, ключи и платежи
docker compose up -d --build
```

Том `aurora_store_data` монтируется в `/data` (там `store.db`, outbox, пакеты мастерской), поэтому заказы, лицензии и работы переживают перезапуск контейнера. На Render подключите persistent disk с `mountPath: /data` и переменную `STORE_DATA_DIR=/data`; без диска данные на бесплатном тарифе не сохраняются. `render.yaml` дополнен `WORKSHOP_MAX_MB=40`, `WORKSHOP_AUTO_APPROVE=0` и `WALLSCAPE_LICENSE_PRIVATE_KEY`.

## Безопасность

- Не публикуйте `.env`, `.secrets/`, `LICENSE_PRIVATE_KEY_B64`, токены ботов и платёжных сервисов.
- В продакшене используйте только HTTPS (`PUBLIC_BASE_URL` с `https://`).
- После настройки Telegram webhook удалите `TELEGRAM_BOT_TOKEN` из публичных обсуждений/логов; при утечке перевыпустите токен через BotFather.
- SQLite-файл `store/data/store.db` содержит email покупателей и выданные ключи — ограничьте к нему доступ.
