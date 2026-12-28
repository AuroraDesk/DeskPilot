use serde::{Deserialize, Serialize};

fn default_currency() -> String {
    "RUB".into()
}
fn default_license_kind() -> String {
    "deskpilot".into()
}
fn default_plan() -> String {
    "pro".into()
}
fn default_prefix() -> String {
    "DP".into()
}
fn default_devices() -> i64 {
    1
}
fn default_eula() -> String {
    "/legal/eula".into()
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Product {
    pub id: String,
    pub name: String,
    /// Путь к иконке приложения для витрины (например, `/assets/deskpilot-icon.png`).
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub description: String,
    pub price_rub: i64,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default = "default_license_kind")]
    pub license_kind: String,
    #[serde(default = "default_plan")]
    pub plan: String,
    #[serde(default)]
    pub days: i64,
    /// Количество устройств, на которое действует лицензия (для WallScape > 1 — ключ без привязки к одному устройству).
    #[serde(default = "default_devices")]
    pub devices: i64,
    #[serde(default = "default_prefix")]
    pub key_prefix: String,
    #[serde(default)]
    pub download_url: String,
    #[serde(default = "default_eula")]
    pub eula_url: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub badge: String,
    #[serde(default = "default_true")]
    pub active: bool,
}

impl Product {
    pub fn amount_kopecks(&self) -> i64 {
        self.price_rub * 100
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct CatalogFile {
    pub products: Vec<Product>,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub products: Vec<Product>,
}

impl Catalog {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Не удалось прочитать каталог {}: {e}", path.display()))?;
        let mut file: CatalogFile = serde_json::from_str(&raw)
            .map_err(|e| format!("Ошибка JSON в {}: {e}", path.display()))?;
        let mut seen = std::collections::HashSet::new();
        for p in &mut file.products {
            p.id = p.id.trim().to_lowercase();
            p.price_rub = p.price_rub.max(0);
            p.devices = p.devices.max(1);
            p.icon = p.icon.trim().to_string();
            p.plan = p.plan.trim().to_string();
            p.license_kind = p.license_kind.trim().to_lowercase();
            p.currency = if p.currency.trim().is_empty() {
                "RUB".into()
            } else {
                p.currency.trim().to_uppercase()
            };
            if p.id.is_empty() || p.name.trim().is_empty() {
                return Err("У каждого товара должны быть id и name".into());
            }
            if !seen.insert(p.id.clone()) {
                return Err(format!("Дублируется id товара: {}", p.id));
            }
        }
        Ok(Self { products: file.products })
    }

    pub fn active(&self) -> Vec<Product> {
        self.products.iter().filter(|p| p.active).cloned().collect()
    }

    pub fn find(&self, id: &str) -> Option<Product> {
        self.products
            .iter()
            .find(|p| p.id == id && p.active)
            .cloned()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Order {
    pub id: String,
    pub product_id: String,
    pub product_name: String,
    pub email: String,
    pub buyer_name: String,
    pub amount_kopecks: i64,
    pub currency: String,
    pub status: String,
    pub provider: String,
    pub payment_id: Option<String>,
    pub payment_url: Option<String>,
    pub license_key: Option<String>,
    pub license_kind: String,
    pub download_url: String,
    pub eula_url: String,
    pub instructions: String,
    pub telegram_chat_id: Option<i64>,
    pub created_at: i64,
    pub paid_at: Option<i64>,
    pub delivered: bool,
    pub delivery_error: Option<String>,
    /// Нормализованный код устройства WallScape (16 символов без дефисов) для привязанного ключа.
    pub device_code: String,
}

impl Order {
    pub fn public_json(&self, base_url: &str) -> serde_json::Value {
        let paid = self.status == "paid";
        serde_json::json!({
            "order_id": self.id,
            "product_id": self.product_id,
            "product_name": self.product_name,
            "email": self.email,
            "amount_kopecks": self.amount_kopecks,
            "currency": self.currency,
            "status": self.status,
            "created_at": self.created_at,
            "paid_at": self.paid_at,
            "license_key": if paid { self.license_key.clone() } else { None },
            "download_url": if paid { Some(crate::http_client::abs_url(base_url, &self.download_url)) } else { None },
            "eula_url": crate::http_client::abs_url(base_url, &self.eula_url),
            "instructions": if paid { Some(self.instructions.clone()) } else { None },
        })
    }
}

pub fn is_valid_email(email: &str) -> bool {
    let e = email.trim();
    if e.is_empty() || e.len() > 254 || e.contains(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = e.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    true
}
