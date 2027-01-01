use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use rand_core::{OsRng, RngCore};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::http_client::now_unix;
use crate::model::{Order, Product};

const B64_URL: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;
const B64_STD: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::STANDARD;

#[derive(Serialize)]
struct DeskPilotPayload<'a> {
    v: u32,
    name: &'a str,
    email: &'a str,
    plan: &'a str,
    machine: &'a str,
    exp: i64,
    issued: i64,
}

#[derive(Serialize)]
struct GenericPayload<'a> {
    v: u32,
    product_id: &'a str,
    product_name: &'a str,
    name: &'a str,
    email: &'a str,
    plan: &'a str,
    exp: i64,
    issued: i64,
}

pub fn decode_seed(private_key_b64: &str) -> Result<[u8; 32], String> {
    let t = private_key_b64.trim();
    if t.is_empty() {
        return Err("Не задан LICENSE_PRIVATE_KEY_B64".into());
    }
    let bytes = B64_STD
        .decode(t)
        .or_else(|_| B64_URL.decode(t))
        .map_err(|_| "LICENSE_PRIVATE_KEY_B64 должен быть base64".to_string())?;
    let seed: [u8; 32] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| "Приватный ключ Ed25519 должен быть длиной 32 байта".to_string())?;
    Ok(seed)
}

/// Достаёт 32-байтовое Ed25519-зерно из PEM (PKCS#8) или base64-строки.
pub fn decode_wallscape_seed_from_pem(pem: &str) -> Result<[u8; 32], String> {
    let t = pem.trim();
    if t.is_empty() {
        return Err("Не задан приватный ключ WallScape".into());
    }
    let body: String = if t.contains("BEGIN") {
        t.lines()
            .filter(|l| !l.trim_start().starts_with("-----"))
            .collect::<Vec<_>>()
            .join("")
    } else {
        t.to_string()
    };
    let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = B64_STD
        .decode(&compact)
        .or_else(|_| B64_URL.decode(&compact))
        .map_err(|_| "Приватный ключ WallScape должен быть PEM (base64)".to_string())?;
    if bytes.len() == 32 {
        return bytes
            .as_slice()
            .try_into()
            .map_err(|_| "Некорректный ключ WallScape".to_string());
    }
    if bytes.len() < 32 {
        return Err("Слишком короткий приватный ключ WallScape".into());
    }
    // PKCS#8 Ed25519: DER-префикс + 32 байта seed в конце.
    let seed: [u8; 32] = bytes[bytes.len() - 32..]
        .try_into()
        .map_err(|_| "Некорректный ключ WallScape".to_string())?;
    Ok(seed)
}

/// Алфавит кода устройства WallScape (Crockford base32 без I, L, O, U).
const WALLSCAPE_DEVICE_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Приводит код устройства WallScape к 16 символам без дефисов/пробелов.
pub fn normalize_wallscape_device_code(value: &str) -> Option<String> {
    let mut out = String::new();
    for ch in value.trim().to_ascii_uppercase().chars() {
        if ch.is_whitespace() || ch == '-' {
            continue;
        }
        let mapped = match ch {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !WALLSCAPE_DEVICE_ALPHABET.contains(&(mapped as u8)) {
            return None;
        }
        out.push(mapped);
    }
    if out.len() == 16 { Some(out) } else { None }
}

/// Приводит код устройства DeskPilot к каноническому виду XXXX-XXXX-XXXX-XXXX (16 hex-символов).
pub fn normalize_deskpilot_machine_code(value: &str) -> Option<String> {
    let hex: String = value
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if hex.len() != 16 {
        return None;
    }
    Some(format!(
        "{}-{}-{}-{}",
        &hex[0..4],
        &hex[4..8],
        &hex[8..12],
        &hex[12..16]
    ))
}

/// 8 байт привязки ключа WallScape: SHA-256("wallscape-license-device-v1:<код>")[..8].
pub fn wallscape_device_hash(value: &str) -> Option<[u8; 8]> {
    let norm = normalize_wallscape_device_code(value)?;
    let mut hasher = Sha256::new();
    hasher.update(format!("wallscape-license-device-v1:{norm}").as_bytes());
    let digest = hasher.finalize();
    let mut out = [0u8; 8];
    out.copy_from_slice(&digest[..8]);
    Some(out)
}

fn sign(seed: &[u8; 32], prefix: &str, payload_json: &[u8]) -> Result<String, String> {
    let sk = SigningKey::from_bytes(seed);
    let payload_b64 = B64_URL.encode(payload_json);
    let sig = sk.sign(payload_b64.as_bytes());
    let sig_b64 = B64_URL.encode(sig.to_bytes());
    Ok(format!("{prefix}.{payload_b64}.{sig_b64}"))
}

/// Выпускает лицензионный ключ для товара.
/// - `wallscape` — `WS1-<base64url(16 байт payload + 64 байта Ed25519)>`: при `devices <= 1` ключ
///   привязан к коду устройства, при `devices > 1` выпускается без привязки (`anyDevice = 1`).
/// - `deskpilot` — формат `DP1.<payload>.<sig>`, полностью совместимый с DeskPilot.
/// - `generic` — формат `<KEY_PREFIX>1.<payload>.<sig>` для будущих приложений Aurora Desk.
pub fn sign_order_key(
    seed: &[u8; 32],
    wallscape_seed: Option<&[u8; 32]>,
    product: &Product,
    order: &Order,
) -> Result<String, String> {
    let issued = now_unix();
    let exp = if product.days > 0 {
        issued + product.days * 86400
    } else {
        0
    };
    let buyer = if order.buyer_name.trim().is_empty() {
        order.email.split('@').next().unwrap_or("Customer")
    } else {
        order.buyer_name.trim()
    };

    if product.license_kind == "wallscape" {
        let ws_seed = wallscape_seed.ok_or_else(|| {
            "Не задан приватный ключ WallScape (WALLSCAPE_LICENSE_PRIVATE_KEY / .secrets/wallscape_private.pem)".to_string()
        })?;
        let days: u32 = if product.days > 0 {
            let today = (issued.max(0) / 86400) as u32;
            today.saturating_add(product.days.max(0) as u32)
        } else {
            0
        };
        // Формат WS1 хранит один device_hash, поэтому лицензия на несколько устройств
        // выпускается без привязки к устройству (anyDevice = 1).
        let any_device = product.devices > 1;
        let device_hash = if any_device {
            [0u8; 8]
        } else {
            wallscape_device_hash(&order.device_code).ok_or_else(|| {
                "Не указан или некорректен код устройства WallScape (XXXX-XXXX-XXXX-XXXX)".to_string()
            })?
        };
        let mut payload = [0u8; 16];
        payload[0] = 1; // версия формата WallScape
        payload[1..9].copy_from_slice(&device_hash);
        payload[9..13].copy_from_slice(&days.to_be_bytes());
        payload[13] = if any_device { 1 } else { 0 };
        let sk = SigningKey::from_bytes(ws_seed);
        let sig = sk.sign(&payload);
        let mut bytes = Vec::with_capacity(80);
        bytes.extend_from_slice(&payload);
        bytes.extend_from_slice(&sig.to_bytes());
        Ok(format!("WS1-{}", B64_URL.encode(bytes)))
    } else if product.license_kind == "deskpilot" {
        // Все ключи DeskPilot привязаны к коду устройства — без него ключ не выпускается.
        let machine = normalize_deskpilot_machine_code(&order.device_code).ok_or_else(|| {
            "Укажите код устройства DeskPilot (XXXX-XXXX-XXXX-XXXX из «Настройки → Лицензия»)".to_string()
        })?;
        let payload = DeskPilotPayload {
            v: 1,
            name: buyer,
            email: &order.email,
            plan: if product.plan.is_empty() { "pro" } else { &product.plan },
            machine: &machine,
            exp,
            issued,
        };
        let json = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        sign(seed, "DP1", &json)
    } else {
        let prefix_raw = product.key_prefix.trim().to_uppercase();
        let prefix_clean: String = prefix_raw
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(8)
            .collect();
        let prefix = if prefix_clean.is_empty() {
            "AR1".to_string()
        } else {
            format!("{}1", prefix_clean)
        };
        let payload = GenericPayload {
            v: 1,
            product_id: &product.id,
            product_name: &product.name,
            name: buyer,
            email: &order.email,
            plan: if product.plan.is_empty() { "standard" } else { &product.plan },
            exp,
            issued,
        };
        let json = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        sign(seed, &prefix, &json)
    }
}

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn random_hex_id() -> String {
    random_hex(10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};

    fn test_product() -> Product {
        Product {
            id: "deskpilot-pro".into(),
            name: "DeskPilot Pro".into(),
            icon: String::new(),
            tagline: String::new(),
            description: String::new(),
            price_rub: 999,
            currency: "RUB".into(),
            license_kind: "deskpilot".into(),
            plan: "pro".into(),
            days: 0,
            devices: 1,
            key_prefix: "DP".into(),
            download_url: String::new(),
            eula_url: "/legal/eula".into(),
            instructions: String::new(),
            features: vec![],
            badge: String::new(),
            active: true,
        }
    }

    fn test_order() -> Order {
        Order {
            id: "testorder".into(),
            product_id: "deskpilot-pro".into(),
            product_name: "DeskPilot Pro".into(),
            email: "buyer@example.ru".into(),
            buyer_name: "Иван".into(),
            amount_kopecks: 99900,
            currency: "RUB".into(),
            status: "paid".into(),
            provider: "mock".into(),
            payment_id: None,
            payment_url: None,
            license_key: None,
            license_kind: "deskpilot".into(),
            download_url: String::new(),
            eula_url: "/legal/eula".into(),
            instructions: String::new(),
            telegram_chat_id: None,
            created_at: 0,
            paid_at: None,
            delivered: false,
            delivery_error: None,
            device_code: String::new(),
        }
    }

    #[test]
    fn signs_deskpilot_key_bound_to_device_and_verifies() {
        let seed = [7u8; 32];
        let sk = SigningKey::from_bytes(&seed);
        let mut order = test_order();
        order.device_code = "abcd1234ef56ab78".into();
        let key = sign_order_key(&seed, None, &test_product(), &order).unwrap();
        let parts: Vec<&str> = key.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], "DP1");
        let payload_ok = B64_URL.decode(parts[1]).unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&payload_ok).unwrap();
        assert_eq!(payload["email"], "buyer@example.ru");
        assert_eq!(payload["plan"], "pro");
        assert_eq!(payload["v"], 1);
        assert_eq!(payload["machine"], "ABCD-1234-EF56-AB78");
        let sig_bytes = B64_URL.decode(parts[2]).unwrap();
        let sig = Signature::from_slice(&sig_bytes).unwrap();
        let vk: VerifyingKey = sk.verifying_key();
        assert!(vk.verify(parts[1].as_bytes(), &sig).is_ok());
    }

    #[test]
    fn deskpilot_key_requires_device_code() {
        let seed = [7u8; 32];
        let err = sign_order_key(&seed, None, &test_product(), &test_order()).unwrap_err();
        assert!(err.contains("код устройства DeskPilot"), "err={err}");
        let mut order = test_order();
        order.device_code = "не-код".into();
        let err2 = sign_order_key(&seed, None, &test_product(), &order).unwrap_err();
        assert!(err2.contains("код устройства DeskPilot"), "err2={err2}");
        assert_eq!(
            normalize_deskpilot_machine_code("abcd1234ef56ab78").unwrap(),
            "ABCD-1234-EF56-AB78"
        );
    }

    #[test]
    fn signs_generic_key() {
        let seed = [9u8; 32];
        let mut p = test_product();
        p.license_kind = "generic".into();
        p.key_prefix = "NOTE".into();
        p.id = "notes-app".into();
        let key = sign_order_key(&seed, None, &p, &test_order()).unwrap();
        assert!(key.starts_with("NOTE1."));
        assert_eq!(key.split('.').count(), 3);
    }

    #[test]
    fn signs_wallscape_key_that_verifies() {
        let seed = [7u8; 32];
        let ws_seed = [13u8; 32];
        let mut p = test_product();
        p.id = "wallscape-macos".into();
        p.name = "WallScape".into();
        p.license_kind = "wallscape".into();
        p.key_prefix = "WS".into();
        p.days = 0;
        let mut order = test_order();
        order.device_code = "ABCD-EFGH-JKMN-PQRS".into();
        let key = sign_order_key(&seed, Some(&ws_seed), &p, &order).unwrap();
        assert!(key.starts_with("WS1-"));
        let raw = B64_URL.decode(&key[4..]).unwrap();
        assert_eq!(raw.len(), 80);
        assert_eq!(raw[0], 1);
        assert_eq!(raw[13] & 1, 0, "ключ должен быть привязан к устройству");
        assert_eq!(
            &raw[1..9],
            &[0x38, 0xea, 0x99, 0xf9, 0xcb, 0x46, 0xa1, 0x04],
            "deviceHash должен совпадать с алгоритмом WallScape"
        );
        assert_eq!(&raw[9..13], &[0, 0, 0, 0], "бессрочный ключ");
        let sig = Signature::from_slice(&raw[16..]).unwrap();
        let vk = SigningKey::from_bytes(&ws_seed).verifying_key();
        assert!(vk.verify(&raw[..16], &sig).is_ok());
        assert_eq!(
            normalize_wallscape_device_code("abcd-efgh-jkmn-pqrs").unwrap(),
            "ABCDEFGHJKMNPQRS"
        );
    }

    #[test]
    fn signs_wallscape_multi_device_key_without_device_code() {
        let seed = [7u8; 32];
        let ws_seed = [13u8; 32];
        let mut p = test_product();
        p.id = "wallscape-macos-3".into();
        p.name = "WallScape на 3 устройства".into();
        p.license_kind = "wallscape".into();
        p.key_prefix = "WS".into();
        p.devices = 3;
        let order = test_order();
        let key = sign_order_key(&seed, Some(&ws_seed), &p, &order).unwrap();
        assert!(key.starts_with("WS1-"));
        let raw = B64_URL.decode(&key[4..]).unwrap();
        assert_eq!(raw.len(), 80);
        assert_eq!(raw[1..9], [0u8; 8], "ключ на несколько устройств без привязки");
        assert_eq!(raw[13] & 1, 1, "anyDevice должен быть включён");
        assert_eq!(&raw[9..13], &[0, 0, 0, 0], "бессрочный ключ");
        let sig = Signature::from_slice(&raw[16..]).unwrap();
        let vk = SigningKey::from_bytes(&ws_seed).verifying_key();
        assert!(vk.verify(&raw[..16], &sig).is_ok());
    }

    #[test]
    fn wallscape_key_requires_device_code() {
        let seed = [7u8; 32];
        let ws_seed = [13u8; 32];
        let mut p = test_product();
        p.license_kind = "wallscape".into();
        let err = sign_order_key(&seed, Some(&ws_seed), &p, &test_order()).unwrap_err();
        assert!(err.contains("код устройства WallScape"));
    }

    #[test]
    fn decodes_wallscape_pem_seed() {
        let seed = [5u8; 32];
        let mut der = vec![
            0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22,
            0x04, 0x20,
        ];
        der.extend_from_slice(&seed);
        let b64 = B64_STD.encode(&der);
        let pem = format!("-----BEGIN PRIVATE KEY-----\n{b64}\n-----END PRIVATE KEY-----\n");
        assert_eq!(decode_wallscape_seed_from_pem(&pem).unwrap(), seed);
    }
}
