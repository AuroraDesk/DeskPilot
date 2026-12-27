use std::path::PathBuf;

/// Загружает локальный `.env` (в текущей папке или `store/.env`).
/// Уже заданные переменные окружения имеют приоритет над файлом.
fn load_dotenv() {
    let candidates = [PathBuf::from(".env"), PathBuf::from("store/.env")];
    for path in candidates {
        let Ok(content) = std::fs::read_to_string(&path) else { continue };
        for raw in content.lines() {
            let mut line = raw.trim().trim_start_matches('\u{feff}');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("export ") {
                line = rest.trim_start();
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let key = key.trim();
            if key.is_empty()
                || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                continue;
            }
            if std::env::var_os(key).is_some() {
                continue;
            }
            let mut val = value.trim().to_string();
            if val.len() >= 2
                && ((val.starts_with('"') && val.ends_with('"'))
                    || (val.starts_with('\'') && val.ends_with('\'')))
            {
                val = val[1..val.len() - 1].to_string();
            }
            std::env::set_var(key, val);
        }
        break;
    }
}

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
    pub wallscape_license_private_key_pem: String,
    pub admin_token: String,

    pub workshop_dir: PathBuf,
    pub workshop_max_mb: u64,
    pub workshop_auto_approve: bool,

    pub support_email: String,
    pub developer_email: String,
    pub telegram_bot_url: String,
    pub telegram_channel_url: String,
    pub discord_url: String,
}

impl Config {
    pub fn from_env() -> Self {
        load_dotenv();
        let port = env_or("PORT", "8080");
        let bind = env_or("STORE_BIND", &format!("0.0.0.0:{port}"));
        let public_base_url = env_or("PUBLIC_BASE_URL", &format!("http://localhost:{port}"))
            .trim_end_matches('/')
            .to_string();
        let telegram_bot_token = env_or("TELEGRAM_BOT_TOKEN", "");
        let telegram_webhook_url = env_or("TELEGRAM_WEBHOOK_URL", "");
        let mut license_private_key_b64 = env_or("LICENSE_PRIVATE_KEY_B64", "");
        if license_private_key_b64.is_empty() {
            if let Ok(s) = std::fs::read_to_string(".secrets/license_key.txt") {
                let s = s.trim().to_string();
                if !s.is_empty() {
                    license_private_key_b64 = s;
                }
            }
        }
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
        // Ключ WallScape: PEM из окружения/файла, локально — .secrets/wallscape_private.pem.
        let mut wallscape_license_private_key_pem = env_or("WALLSCAPE_LICENSE_PRIVATE_KEY", "");
        if wallscape_license_private_key_pem.is_empty() {
            let key_file = std::env::var("WALLSCAPE_LICENSE_PRIVATE_KEY_FILE")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| ".secrets/wallscape_private.pem".to_string());
            if let Ok(s) = std::fs::read_to_string(&key_file) {
                wallscape_license_private_key_pem = s;
            }
        }
        let data_dir = PathBuf::from(env_or("STORE_DATA_DIR", "store/data"));
        let workshop_dir = std::env::var("STORE_WORKSHOP_DIR")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("workshop"));
        let workshop_max_mb = env_or("WORKSHOP_MAX_MB", "40")
            .parse::<u64>()
            .unwrap_or(40)
            .clamp(1, 80);
        let workshop_auto_approve = matches!(
            env_or("WORKSHOP_AUTO_APPROVE", "0").to_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        );
        Self {
            bind,
            public_base_url,
            data_dir,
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
            license_private_key_b64,
            wallscape_license_private_key_pem,
            admin_token: env_or("ADMIN_TOKEN", ""),
            workshop_dir,
            workshop_max_mb,
            workshop_auto_approve,
            support_email: env_or("SUPPORT_EMAIL", "support@auroradesk.test"),
            developer_email: env_or("DEVELOPER_EMAIL", "developer@auroradesk.test"),
            telegram_bot_url: env_or("TELEGRAM_BOT_URL", "https://t.me/Aur0ra_Desk_BOT"),
            telegram_channel_url: env_or("TELEGRAM_CHANNEL_URL", ""),
            discord_url: env_or("DISCORD_URL", ""),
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
