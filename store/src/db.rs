use crate::model::Order;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use std::sync::Mutex;

pub struct Db {
    conn: Mutex<Connection>,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS orders (
    id TEXT PRIMARY KEY,
    product_id TEXT NOT NULL,
    product_name TEXT NOT NULL,
    email TEXT NOT NULL,
    buyer_name TEXT NOT NULL DEFAULT '',
    amount_kopecks INTEGER NOT NULL,
    currency TEXT NOT NULL,
    status TEXT NOT NULL,
    provider TEXT NOT NULL,
    payment_id TEXT,
    payment_url TEXT,
    license_key TEXT,
    license_kind TEXT NOT NULL,
    download_url TEXT NOT NULL,
    eula_url TEXT NOT NULL,
    instructions TEXT NOT NULL DEFAULT '',
    telegram_chat_id INTEGER,
    created_at INTEGER NOT NULL,
    paid_at INTEGER,
    delivered INTEGER NOT NULL DEFAULT 0,
    delivery_error TEXT,
    device_code TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_orders_payment ON orders(provider, payment_id);
CREATE INDEX IF NOT EXISTS idx_orders_created ON orders(created_at);

CREATE TABLE IF NOT EXISTS workshop_items (
    id TEXT PRIMARY KEY,
    app TEXT NOT NULL,
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    author TEXT NOT NULL DEFAULT '',
    tags TEXT NOT NULL DEFAULT '[]',
    version TEXT NOT NULL DEFAULT '1.0.0',
    status TEXT NOT NULL DEFAULT 'pending',
    package_file TEXT NOT NULL,
    package_name TEXT NOT NULL,
    package_size INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    cover_file TEXT NOT NULL DEFAULT '',
    downloads INTEGER NOT NULL DEFAULT 0,
    likes INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    published_at INTEGER,
    manage_hash TEXT NOT NULL DEFAULT '',
    moderation_note TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_workshop_status_app ON workshop_items(status, app, published_at);
CREATE TABLE IF NOT EXISTS workshop_likes (
    item_id TEXT NOT NULL,
    client_hash TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (item_id, client_hash)
);
CREATE TABLE IF NOT EXISTS workshop_ratings (
    item_id TEXT NOT NULL,
    client_hash TEXT NOT NULL,
    rating INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (item_id, client_hash)
);
CREATE TABLE IF NOT EXISTS workshop_reports (
    id TEXT PRIMARY KEY,
    item_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    details TEXT NOT NULL DEFAULT '',
    reporter_hash TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'open',
    created_at INTEGER NOT NULL,
    resolved_at INTEGER
);
CREATE INDEX IF NOT EXISTS idx_workshop_reports_status ON workshop_reports(status, created_at);
"#;

fn row_to_order(row: &Row<'_>) -> rusqlite::Result<Order> {
    Ok(Order {
        id: row.get(0)?,
        product_id: row.get(1)?,
        product_name: row.get(2)?,
        email: row.get(3)?,
        buyer_name: row.get(4)?,
        amount_kopecks: row.get(5)?,
        currency: row.get(6)?,
        status: row.get(7)?,
        provider: row.get(8)?,
        payment_id: row.get(9)?,
        payment_url: row.get(10)?,
        license_key: row.get(11)?,
        license_kind: row.get(12)?,
        download_url: row.get(13)?,
        eula_url: row.get(14)?,
        instructions: row.get(15)?,
        telegram_chat_id: row.get(16)?,
        created_at: row.get(17)?,
        paid_at: row.get(18)?,
        delivered: row.get::<_, i64>(19)? != 0,
        delivery_error: row.get(20)?,
        device_code: row.get(21)?,
    })
}

const ORDER_COLS: &str = "id, product_id, product_name, email, buyer_name, amount_kopecks, currency, status, provider, payment_id, payment_url, license_key, license_kind, download_url, eula_url, instructions, telegram_chat_id, created_at, paid_at, delivered, delivery_error, device_code";

impl Db {
    /// Доступ к соединению для модулей, которые работают со своей схемой (например, мастерской).
    pub(crate) fn lock_conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать папку БД {}: {e}", parent.display()))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("Не удалось открыть БД: {e}"))?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| format!("Не удалось создать схему БД: {e}"))?;
        // Миграция существующей БД: колонка кода устройства WallScape.
        let has_device_code: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('orders') WHERE name = 'device_code'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if has_device_code == 0 {
            conn.execute(
                "ALTER TABLE orders ADD COLUMN device_code TEXT NOT NULL DEFAULT ''",
                [],
            )
            .map_err(|e| format!("Не удалось добавить колонку device_code: {e}"))?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn insert_order(&self, o: &Order) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO orders (id, product_id, product_name, email, buyer_name, amount_kopecks, currency, status, provider, payment_id, payment_url, license_key, license_kind, download_url, eula_url, instructions, telegram_chat_id, created_at, paid_at, delivered, delivery_error, device_code)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)",
            params![
                o.id, o.product_id, o.product_name, o.email, o.buyer_name, o.amount_kopecks,
                o.currency, o.status, o.provider, o.payment_id, o.payment_url, o.license_key,
                o.license_kind, o.download_url, o.eula_url, o.instructions, o.telegram_chat_id,
                o.created_at, o.paid_at, if o.delivered { 1 } else { 0 }, o.delivery_error, o.device_code
            ],
        )
        .map_err(|e| format!("Не удалось сохранить заказ: {e}"))?;
        Ok(())
    }

    pub fn get_order(&self, id: &str) -> Option<Order> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            &format!("SELECT {ORDER_COLS} FROM orders WHERE id = ?1"),
            params![id],
            row_to_order,
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn update_payment(&self, order_id: &str, payment_id: &str, payment_url: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE orders SET payment_id = ?2, payment_url = ?3 WHERE id = ?1",
            params![order_id, payment_id, payment_url],
        )
        .map_err(|e| format!("Не удалось обновить платёж: {e}"))?;
        Ok(())
    }

    pub fn set_status(&self, order_id: &str, status: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE orders SET status = ?2 WHERE id = ?1",
            params![order_id, status],
        )
        .map_err(|e| format!("Не удалось обновить статус заказа: {e}"))?;
        Ok(())
    }

    /// Помечает заказ оплаченным. Возвращает `(заказ, был ли переход в paid сейчас)`.
    pub fn mark_paid_and_get(&self, order_id: &str, payment_id: Option<&str>, now: i64) -> Result<Option<(Order, bool)>, String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let before = conn
            .query_row(
                &format!("SELECT {ORDER_COLS} FROM orders WHERE id = ?1"),
                params![order_id],
                row_to_order,
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(before) = before else {
            return Ok(None);
        };
        if before.status == "paid" {
            return Ok(Some((before, false)));
        }
        let changed = conn
            .execute(
                "UPDATE orders SET status = 'paid', paid_at = ?2, payment_id = COALESCE(?3, payment_id) WHERE id = ?1 AND status != 'paid'",
                params![order_id, now, payment_id],
            )
            .map_err(|e| format!("Не удалось отметить заказ оплаченным: {e}"))?;
        let after = conn
            .query_row(
                &format!("SELECT {ORDER_COLS} FROM orders WHERE id = ?1"),
                params![order_id],
                row_to_order,
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(after.map(|o| (o, changed > 0)))
    }

    pub fn set_license(&self, order_id: &str, license_key: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE orders SET license_key = ?2 WHERE id = ?1",
            params![order_id, license_key],
        )
        .map_err(|e| format!("Не удалось сохранить лицензионный ключ: {e}"))?;
        Ok(())
    }

    pub fn mark_delivered(&self, order_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE orders SET delivered = 1, delivery_error = NULL WHERE id = ?1",
            params![order_id],
        )
        .map_err(|e| format!("Не удалось отметить доставку: {e}"))?;
        Ok(())
    }

    pub fn set_delivery_error(&self, order_id: &str, error: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE orders SET delivery_error = ?2 WHERE id = ?1",
            params![order_id, error],
        )
        .map_err(|e| format!("Не удалось сохранить ошибку доставки: {e}"))?;
        Ok(())
    }

    pub fn list_orders(&self, limit: i64) -> Vec<Order> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let mut stmt = match conn.prepare(&format!(
            "SELECT {ORDER_COLS} FROM orders ORDER BY created_at DESC LIMIT ?1"
        )) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map(params![limit], row_to_order);
        match rows {
            Ok(r) => r.flatten().collect(),
            Err(_) => Vec::new(),
        }
    }
}
