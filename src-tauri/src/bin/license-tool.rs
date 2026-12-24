//! Инструмент продавца для лицензионных ключей DeskPilot (в поставку покупателю не входит).
//!
//!   license-tool keygen [--out .secrets/license_key.txt]
//!   license-tool issue --key .secrets/license_key.txt --name "Иван Иванов" \
//!                      [--email buyer@example.ru] [--machine XXXX-XXXX-XXXX-XXXX] \
//!                      [--days 365] [--plan pro]
//!
//! Без `--days` ключ бессрочный. Без `--machine` ключ действует на любом компьютере.

use base64::Engine;
use deskpilot_lib::core::license::{now_unix, sign_key, LicensePayload};
use ed25519_dalek::SigningKey;
use rand_core::{OsRng, RngCore};

fn arg_val(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "keygen" => {
            let out = arg_val(&args, "--out").unwrap_or_else(|| ".secrets/license_key.txt".into());
            let mut seed = [0u8; 32];
            OsRng.fill_bytes(&mut seed);
            let sk = SigningKey::from_bytes(&seed);
            let pub_b64 = base64::engine::general_purpose::STANDARD.encode(sk.verifying_key().to_bytes());
            let priv_b64 = base64::engine::general_purpose::STANDARD.encode(seed);
            if let Some(parent) = std::path::Path::new(&out).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&out, format!("{priv_b64}\n")).expect("не удалось записать приватный ключ");
            println!("PRIVATE_KEY_FILE={out}");
            println!("PUBLIC_KEY_B64={pub_b64}");
            println!("ВАЖНО: сохраните файл приватного ключа в тайне и не кладите его в установщик/репозиторий.");
        }
        "issue" => {
            let Some(key_arg) = arg_val(&args, "--key") else {
                eprintln!("Не указан --key <файл или base64 приватного ключа>");
                std::process::exit(2);
            };
            let seed_b64 = if std::path::Path::new(&key_arg).is_file() {
                std::fs::read_to_string(&key_arg).expect("не удалось прочитать ключ")
            } else {
                key_arg
            };
            let seed_bytes = base64::engine::general_purpose::STANDARD
                .decode(seed_b64.trim())
                .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(seed_b64.trim()))
                .expect("приватный ключ должен быть base64");
            let seed: [u8; 32] = seed_bytes
                .as_slice()
                .try_into()
                .expect("приватный ключ должен быть длиной 32 байта");
            let name = arg_val(&args, "--name").unwrap_or_else(|| "Customer".into());
            let email = arg_val(&args, "--email").unwrap_or_default();
            let machine = arg_val(&args, "--machine").unwrap_or_default().trim().to_uppercase();
            let plan = arg_val(&args, "--plan").unwrap_or_else(|| "pro".into());
            let days: i64 = arg_val(&args, "--days").and_then(|v| v.parse().ok()).unwrap_or(0);
            let now = now_unix();
            let exp = if days > 0 { now + days * 86400 } else { 0 };
            let payload = LicensePayload {
                v: 1,
                name,
                email,
                plan,
                machine,
                exp,
                issued: now,
            };
            match sign_key(&seed, &payload) {
                Ok(key) => {
                    println!("{key}");
                    eprintln!(
                        "Ключ выдан: {}; срок: {}",
                        payload.name,
                        if exp == 0 { "бессрочно".to_string() } else { format!("до unix {exp}") }
                    );
                }
                Err(e) => {
                    eprintln!("Ошибка подписи: {e}");
                    std::process::exit(1);
                }
            }
        }
        _ => {
            eprintln!(
                "Использование:\n  license-tool keygen [--out path]\n  license-tool issue --key <file|b64> --name <имя> [--email <email>] [--machine <ID>] [--days N] [--plan pro]"
            );
            std::process::exit(2);
        }
    }
}
