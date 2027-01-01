//! Инструмент продавца для лицензионных ключей DeskPilot (в поставку покупателю не входит).
//!
//!   license-tool keygen [--out .secrets/license_key.txt]
//!   license-tool issue --key .secrets/license_key.txt --name "Иван Иванов" \
//!                      --machine XXXX-XXXX-XXXX-XXXX \
//!                      [--email buyer@example.ru] [--days 365] [--plan pro]
//!   license-tool pubkey --key .secrets/license_key.txt
//!   license-tool machine
//!   license-tool verify --key <файл|ключ> [--machine XXXX-XXXX-XXXX-XXXX]
//!
//! Без `--days` ключ бессрочный. Каждый ключ обязан быть привязан к коду устройства.

use base64::Engine;
use deskpilot_lib::core::license::{machine_id, now_unix, sign_key, verify_with, LicensePayload, PUBLIC_KEY_B64};
use ed25519_dalek::SigningKey;
use rand_core::{OsRng, RngCore};

fn arg_val(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

/// Приводит код устройства к виду XXXX-XXXX-XXXX-XXXX (16 hex-символов).
fn normalize_machine_code(value: &str) -> Option<String> {
    let hex_chars: String = value
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if hex_chars.len() != 16 {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}",
        &hex_chars[0..4],
        &hex_chars[4..8],
        &hex_chars[8..12],
        &hex_chars[12..16]
    ))
}

fn read_seed(key_arg: &str) -> [u8; 32] {
    let seed_b64 = if std::path::Path::new(key_arg).is_file() {
        std::fs::read_to_string(key_arg).expect("не удалось прочитать ключ")
    } else {
        key_arg.to_string()
    };
    let seed_bytes = base64::engine::general_purpose::STANDARD
        .decode(seed_b64.trim())
        .or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(seed_b64.trim()))
        .expect("приватный ключ должен быть base64");
    seed_bytes
        .as_slice()
        .try_into()
        .expect("приватный ключ должен быть длиной 32 байта")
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
        "pubkey" => {
            let Some(key_arg) = arg_val(&args, "--key") else {
                eprintln!("Не указан --key <файл или base64 приватного ключа>");
                std::process::exit(2);
            };
            let seed = read_seed(&key_arg);
            let sk = SigningKey::from_bytes(&seed);
            println!(
                "{}",
                base64::engine::general_purpose::STANDARD.encode(sk.verifying_key().to_bytes())
            );
        }
        "machine" => {
            println!("{}", machine_id());
        }
        "verify" => {
            let Some(key_arg) = arg_val(&args, "--key") else {
                eprintln!("Не указан --key <файл или ключ>");
                std::process::exit(2);
            };
            let key = if std::path::Path::new(&key_arg).is_file() {
                std::fs::read_to_string(&key_arg).expect("не удалось прочитать ключ").trim().to_string()
            } else {
                key_arg.trim().to_string()
            };
            let mid = arg_val(&args, "--machine").unwrap_or_else(machine_id);
            match verify_with(PUBLIC_KEY_B64, &key, &mid, now_unix()) {
                Ok(p) => {
                    println!(
                        "OK: name={} plan={} machine={} exp={}",
                        p.name,
                        p.plan,
                        p.machine,
                        if p.exp == 0 { "бессрочно".to_string() } else { p.exp.to_string() }
                    );
                }
                Err(e) => {
                    eprintln!("ОШИБКА: {e}");
                    std::process::exit(1);
                }
            }
        }
        "issue" => {
            let Some(key_arg) = arg_val(&args, "--key") else {
                eprintln!("Не указан --key <файл или base64 приватного ключа>");
                std::process::exit(2);
            };
            let Some(machine_raw) = arg_val(&args, "--machine") else {
                eprintln!("Не указан --machine <код устройства XXXX-XXXX-XXXX-XXXX>. Ключи без привязки к устройству запрещены.");
                std::process::exit(2);
            };
            let Some(machine) = normalize_machine_code(&machine_raw) else {
                eprintln!("Некорректный --machine: нужен код вида XXXX-XXXX-XXXX-XXXX (16 hex-символов из «Настройки → Лицензия»).");
                std::process::exit(2);
            };
            let seed = read_seed(&key_arg);
            let name = arg_val(&args, "--name").unwrap_or_else(|| "Customer".into());
            let email = arg_val(&args, "--email").unwrap_or_default();
            let plan = arg_val(&args, "--plan").unwrap_or_else(|| "pro".into());
            let days: i64 = arg_val(&args, "--days").and_then(|v| v.parse().ok()).unwrap_or(0);
            if days < 0 {
                eprintln!("--days не может быть отрицательным");
                std::process::exit(2);
            }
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
                        "Ключ выдан: {}; устройство: {}; срок: {}",
                        payload.name,
                        payload.machine,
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
                "Использование:\n  license-tool keygen [--out path]\n  license-tool issue --key <file|b64> --name <имя> --machine <XXXX-XXXX-XXXX-XXXX> [--email <email>] [--days N] [--plan pro]\n  license-tool pubkey --key <file|b64>\n  license-tool machine\n  license-tool verify --key <file|key> [--machine <XXXX-XXXX-XXXX-XXXX>]"
            );
            std::process::exit(2);
        }
    }
}
