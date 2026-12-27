mod config;
mod db;
mod email;
mod http_client;
mod license;
mod model;
mod payments;
mod telegram;
mod web;
mod workshop;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use config::Config;
use db::Db;
use model::Catalog;

#[derive(Clone)]
pub struct PendingOrder {
    pub product_id: String,
    pub email: Option<String>,
}

pub struct App {
    pub cfg: Config,
    pub db: Db,
    pub catalog: Catalog,
    pub license_seed: [u8; 32],
    pub wallscape_license_seed: Option<[u8; 32]>,
    pub tg_pending: Mutex<HashMap<i64, PendingOrder>>,
}

fn main() {
    let cfg = Config::from_env();
    if let Err(e) = cfg.validate() {
        eprintln!("Ошибка конфигурации: {e}");
        std::process::exit(2);
    }
    let catalog = match Catalog::load(&cfg.products_file) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Ошибка каталога: {e}");
            std::process::exit(2);
        }
    };
    let seed = match license::decode_seed(&cfg.license_private_key_b64) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Ошибка ключа лицензий: {e}");
            std::process::exit(2);
        }
    };
    let wallscape_seed = if cfg.wallscape_license_private_key_pem.trim().is_empty() {
        None
    } else {
        match license::decode_wallscape_seed_from_pem(&cfg.wallscape_license_private_key_pem) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("Ошибка ключа лицензий WallScape: {e}");
                std::process::exit(2);
            }
        }
    };
    let db_path = cfg.data_dir.join("store.db");
    let db = match Db::open(&db_path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Ошибка БД: {e}");
            std::process::exit(2);
        }
    };

    let server = match tiny_http::Server::http(&cfg.bind) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Не удалось запустить сервер на {}: {e}", cfg.bind);
            std::process::exit(2);
        }
    };
    eprintln!("Aurora Desk Store запущен: http://{}", cfg.bind);
    eprintln!("Публичный адрес: {}", cfg.public_base_url);
    eprintln!("Оплата: {} · Email: {} · Товаров: {}", cfg.payment_provider, cfg.email_provider, catalog.active().len());

    let app = Arc::new(App {
        cfg,
        db,
        catalog,
        license_seed: seed,
        wallscape_license_seed: wallscape_seed,
        tg_pending: Mutex::new(HashMap::new()),
    });

    let _ = std::fs::create_dir_all(&app.cfg.workshop_dir);
    workshop::seed_examples(&app);
    telegram::start(app.clone());
    web::serve(app, server);
}
