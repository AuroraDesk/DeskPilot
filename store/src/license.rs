use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use rand_core::{OsRng, RngCore};
use serde::Serialize;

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

fn sign(seed: &[u8; 32], prefix: &str, payload_json: &[u8]) -> Result<String, String> {
    let sk = SigningKey::from_bytes(seed);
    let payload_b64 = B64_URL.encode(payload_json);
    let sig = sk.sign(payload_b64.as_bytes());
    let sig_b64 = B64_URL.encode(sig.to_bytes());
    Ok(format!("{prefix}.{payload_b64}.{sig_b64}"))
}

/// Выпускает лицензионный ключ для товара.
/// - `deskpilot` — формат `DP1.<payload>.<sig>`, полностью совместимый с DeskPilot.
/// - `generic` — формат `<KEY_PREFIX>1.<payload>.<sig>` для будущих приложений Aurora Desk.
pub fn sign_order_key(seed: &[u8; 32], product: &Product, order: &Order) -> Result<String, String> {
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

    if product.license_kind == "deskpilot" {
        let payload = DeskPilotPayload {
            v: 1,
            name: buyer,
            email: &order.email,
            plan: if product.plan.is_empty() { "pro" } else { &product.plan },
            machine: "",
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
            tagline: String::new(),
            description: String::new(),
            price_rub: 990,
            currency: "RUB".into(),
            license_kind: "deskpilot".into(),
            plan: "pro".into(),
            days: 0,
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
            amount_kopecks: 99000,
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
        }
    }

    #[test]
    fn signs_deskpilot_key_that_verifies() {
        let seed = [7u8; 32];
        let sk = SigningKey::from_bytes(&seed);
        let key = sign_order_key(&seed, &test_product(), &test_order()).unwrap();
        let parts: Vec<&str> = key.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0], "DP1");
        let payload_ok = B64_URL.decode(parts[1]).unwrap();
        let payload: serde_json::Value = serde_json::from_slice(&payload_ok).unwrap();
        assert_eq!(payload["email"], "buyer@example.ru");
        assert_eq!(payload["plan"], "pro");
        assert_eq!(payload["v"], 1);
        let sig_bytes = B64_URL.decode(parts[2]).unwrap();
        let sig = Signature::from_slice(&sig_bytes).unwrap();
        let vk: VerifyingKey = sk.verifying_key();
        assert!(vk.verify(parts[1].as_bytes(), &sig).is_ok());
    }

    #[test]
    fn signs_generic_key() {
        let seed = [9u8; 32];
        let mut p = test_product();
        p.license_kind = "generic".into();
        p.key_prefix = "NOTE".into();
        p.id = "notes-app".into();
        let key = sign_order_key(&seed, &p, &test_order()).unwrap();
        assert!(key.starts_with("NOTE1."));
        assert_eq!(key.split('.').count(), 3);
    }
}
