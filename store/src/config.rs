use std::path::PathBuf;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

pub struct Config {
    pub bind: String,
    pub public_base_url: String,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub products_file: PathBuf,
    pub downloads_dir: PathBuf,
    pub eula_file: PathBuf,

    pub payment_provider: String,
    pub yookassa_shop_id: String,
    pub yookassa_secret_key: String,
    pub yookassa_api_base: String,
    pub generic_webhook_secret: String,

    pub email_provider: String,
    pub resend_api_key: String,
    pub email_from: String,

    pub telegram_bot_token: String,
    pub telegram_mode: String,
    pub telegram_webhook_url: String,
    pub telegram_webhook_secret: String,

    pub license_private_key_b64: String,
    pub admin_token: String,
}

impl Config {
    pub fn from_env() -> Self {
        let port = env_or("PORT", "8080");
        let bind = env_or("STORE_BIND", &format!("0.0.0.0:{port}"));
        let public_base_url = env_or("PUBLIC_BASE_URL", &format!("http://localhost:{port}"))
            .trim_end_matches('/')
            .to_string();
        let telegram_bot_token = env_or("TELEGRAM_BOT_TOKEN", "");
        let telegram_webhook_url = env_or("TELEGRAM_WEBHOOK_URL", "");
        let telegram_mode = env_or(
            "TELEGRAM_MODE",
            if !telegram_webhook_url.is_empty() {
                "webhook"
            } else if !telegram_bot_token.is_empty() {
                "polling"
            } else {
                "off"
            },
        );
        Self {
            bind,
            public_base_url,
            data_dir: PathBuf::from(env_or("STORE_DATA_DIR", "store/data")),
            web_dir: PathBuf::from(env_or("STORE_WEB_DIR", "store/web")),
            products_file: PathBuf::from(env_or("STORE_PRODUCTS_FILE", "store/products.json")),
            downloads_dir: PathBuf::from(env_or("STORE_DOWNLOADS_DIR", "store/downloads")),
            eula_file: PathBuf::from(env_or("STORE_EULA_FILE", "LICENSE")),
            payment_provider: env_or("PAYMENT_PROVIDER", "mock").to_lowercase(),
            yookassa_shop_id: env_or("YOOKASSA_SHOP_ID", ""),
            yookassa_secret_key: env_or("YOOKASSA_SECRET_KEY", ""),
            yookassa_api_base: env_or("YOOKASSA_API_BASE", "https://api.yookassa.ru")
                .trim_end_matches('/')
                .to_string(),
            generic_webhook_secret: env_or("GENERIC_WEBHOOK_SECRET", ""),
            email_provider: env_or("EMAIL_PROVIDER", "log").to_lowercase(),
            resend_api_key: env_or("RESEND_API_KEY", ""),
            email_from: env_or("EMAIL_FROM", "Aurora Desk <onboarding@resend.dev>"),
            telegram_bot_token,
            telegram_mode: telegram_mode.to_lowercase(),
            telegram_webhook_url,
            telegram_webhook_secret: env_or("TELEGRAM_WEBHOOK_SECRET", ""),
            license_private_key_b64: env_or("LICENSE_PRIVATE_KEY_B64", ""),
            admin_token: env_or("ADMIN_TOKEN", ""),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        match self.payment_provider.as_str() {
            "mock" | "generic" => {}
            "yookassa" => {
                if self.yookassa_shop_id.is_empty() || self.yookassa_secret_key.is_empty() {
                    return Err("Для PAYMENT_PROVIDER=yookassa нужны YOOKASSA_SHOP_ID и YOOKASSA_SECRET_KEY".into());
                }
            }
            other => return Err(format!("Неизвестный PAYMENT_PROVIDER: {other}")),
        }
        if !self.web_dir.is_dir() {
            return Err(format!("Не найдена папка сайта: {}", self.web_dir.display()));
        }
        if !self.products_file.is_file() {
            return Err(format!("Не найден каталог товаров: {}", self.products_file.display()));
        }
        Ok(())
    }
}
