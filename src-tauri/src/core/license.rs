//! Лицензирование DeskPilot: 14-дневный пробный период и офлайн-ключи Ed25519.
//!
//! Ключ выглядит так: `DP1.<payload_base64url>.<signature_base64url>`,
//! где payload — JSON `LicensePayload`, подписанный приватным ключом продавца
//! (инструмент `license-tool`, приватный ключ хранится в `.secrets/` и в поставку не входит).
//! Проверка полностью офлайн по встроенному публичному ключу.

use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Длительность пробного периода, дней.
pub const TRIAL_DAYS: i64 = 14;
const KEY_PREFIX: &str = "DP1";

/// Публичный ключ Ed25519 продавца (32 байта, base64). Приватный ключ — `.secrets/license_key.txt`.
/// Заменяется после `license-tool keygen`.
pub const PUBLIC_KEY_B64: &str = "tXxUpJAz5SS+sZVC+AHTJDjuH+mQ6VJYy0SLU2iJZyw=";

const B64: base64::engine::general_purpose::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;
const B64_STD: base64::engine::general_purpose::GeneralPurpose = base64::engine::general_purpose::STANDARD;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LicensePayload {
    pub v: u32,
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub plan: String,
    /// Пусто — ключ действует на любом компьютере; иначе — Machine ID покупателя.
    #[serde(default)]
    pub machine: String,
    /// Unix-время окончания (0 — бессрочно).
    #[serde(default)]
    pub exp: i64,
    #[serde(default)]
    pub issued: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LicenseStatus {
    /// trial | trial_expired | licensed | invalid
    pub state: String,
    /// Доступны ли Pro-функции (в триале — да).
    pub pro: bool,
    pub plan: String,
    pub licensee: String,
    pub machine_id: String,
    pub trial_days_left: i64,
    pub trial_total_days: i64,
    /// Unix-время окончания лицензии/триала (0 — бессрочно).
    pub expires_at: i64,
    pub message: String,
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Короткий стабильный идентификатор компьютера (XXXX-XXXX-XXXX-XXXX).
pub fn machine_id() -> String {
    let mut raw = String::from("deskpilot:");
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey("SOFTWARE\\Microsoft\\Cryptography") {
            if let Ok(guid) = k.get_value::<String, _>("MachineGuid") {
                raw.push_str(guid.trim().to_lowercase().as_str());
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        let id = std::fs::read_to_string("/etc/machine-id")
            .or_else(|_| std::fs::read_to_string("/var/lib/dbus/machine-id"))
            .unwrap_or_default();
        raw.push_str(id.trim().to_lowercase().as_str());
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = std::process::Command::new("ioreg")
            .args(["-rd1", "-c", "IOPlatformExpertDevice"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().find(|l| l.contains("IOPlatformUUID")) {
                if let Some(uuid) = line.split('"').nth(3) {
                    raw.push_str(uuid.trim().to_lowercase().as_str());
                }
            }
        }
    }
    raw.push(':');
    raw.push_str(
        &std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_default()
            .to_lowercase(),
    );
    let digest = Sha256::digest(raw.as_bytes());
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02X}")).collect();
    format!("{}-{}-{}-{}", &hex[0..4], &hex[4..8], &hex[8..12], &hex[12..16])
}

fn data_dir() -> PathBuf {
    let d = crate::core::paths::default_data_dir();
    let _ = std::fs::create_dir_all(&d);
    d
}

fn trial_path() -> PathBuf {
    data_dir().join("trial.json")
}

fn key_path() -> PathBuf {
    data_dir().join("license.key")
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct TrialFile {
    start: i64,
    last: i64,
}

fn reg_get(name: &str) -> Option<i64> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey("Software\\DeskPilot").ok()?;
        key.get_value::<String, _>(name).ok().and_then(|s| s.parse::<i64>().ok())
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        None
    }
}

fn reg_set(name: &str, v: i64) {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.create_subkey("Software\\DeskPilot").map(|(k, _)| k) {
            let _ = key.set_value(name, &v.to_string());
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (name, v);
    }
}

fn load_trial() -> Option<TrialFile> {
    std::fs::read_to_string(trial_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

fn save_trial(t: &TrialFile) {
    if let Ok(s) = serde_json::to_string(t) {
        let _ = std::fs::write(trial_path(), s);
    }
    reg_set("TrialStart", t.start);
    reg_set("TrialLast", t.last);
}

/// Возвращает (начало триала, последний виденный запуск, был ли откат часов).
/// Начало триала дублируется в файле и в реестре — берётся самая ранняя дата.
fn trial_info(now: i64) -> (i64, i64, bool) {
    let f = load_trial();
    let rs = reg_get("TrialStart");
    let rl = reg_get("TrialLast");
    let starts: Vec<i64> = [f.as_ref().map(|x| x.start), rs]
        .into_iter()
        .flatten()
        .filter(|v| *v > 1_000_000_000)
        .collect();
    let lasts: Vec<i64> = [f.as_ref().map(|x| x.last), rl]
        .into_iter()
        .flatten()
        .filter(|v| *v > 1_000_000_000)
        .collect();
    let start = starts.iter().min().copied().unwrap_or(now);
    let last = lasts.iter().max().copied().unwrap_or(start);
    let rollback = now + 86400 < last;
    let next = TrialFile {
        start,
        last: last.max(now),
    };
    let need_save = f.is_none()
        || rs.is_none()
        || rl.is_none()
        || f.as_ref().map(|x| x.start != next.start || x.last != next.last).unwrap_or(true);
    if need_save {
        save_trial(&next);
    }
    (start, last, rollback)
}

pub fn saved_key() -> String {
    std::fs::read_to_string(key_path())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn save_key(key: &str) {
    let _ = std::fs::write(key_path(), key.trim());
}

/// Подписывает payload приватным ключом (32 байта seed) и возвращает ключ-строку.
pub fn sign_key(seed: &[u8; 32], payload: &LicensePayload) -> Result<String, String> {
    use ed25519_dalek::{Signer, SigningKey};
    let sk = SigningKey::from_bytes(seed);
    let json = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let payload_b64 = B64.encode(&json);
    let sig = sk.sign(payload_b64.as_bytes());
    let sig_b64 = B64.encode(sig.to_bytes());
    Ok(format!("{KEY_PREFIX}.{payload_b64}.{sig_b64}"))
}

/// Проверяет ключ указанным публичным ключом (для приложения используется PUBLIC_KEY_B64).
pub fn verify_with(pubkey_b64: &str, key: &str, machine: &str, now: i64) -> Result<LicensePayload, String> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let key = key.trim();
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() != 3 || parts[0] != KEY_PREFIX {
        return Err("Неверный формат ключа".into());
    }
    let pub_bytes = B64_STD
        .decode(pubkey_b64.trim())
        .or_else(|_| B64.decode(pubkey_b64.trim()))
        .map_err(|_| "Публичный ключ повреждён".to_string())?;
    let pub_arr: [u8; 32] = pub_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "Публичный ключ повреждён".to_string())?;
    let vk = VerifyingKey::from_bytes(&pub_arr).map_err(|_| "Публичный ключ повреждён".to_string())?;
    let sig_bytes = B64.decode(parts[2]).map_err(|_| "Ключ повреждён".to_string())?;
    let sig_arr: [u8; 64] = sig_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "Ключ повреждён".to_string())?;
    let sig = Signature::from_bytes(&sig_arr);
    vk.verify_strict(parts[1].as_bytes(), &sig)
        .map_err(|_| "Ключ недействителен (подпись не совпадает)".to_string())?;
    let json = B64.decode(parts[1]).map_err(|_| "Ключ повреждён".to_string())?;
    let payload: LicensePayload = serde_json::from_slice(&json).map_err(|_| "Ключ повреждён".to_string())?;
    if payload.v != 1 {
        return Err("Неподдерживаемая версия ключа".into());
    }
    if !payload.machine.trim().is_empty() && !payload.machine.trim().eq_ignore_ascii_case(machine.trim()) {
        return Err("Ключ привязан к другому компьютеру".into());
    }
    if payload.exp > 0 && now > payload.exp {
        return Err("Срок действия ключа истёк".into());
    }
    Ok(payload)
}

pub fn status() -> LicenseStatus {
    let now = now_unix();
    let mid = machine_id();
    let key = saved_key();

    if !key.is_empty() {
        return match verify_with(PUBLIC_KEY_B64, &key, &mid, now) {
            Ok(p) => LicenseStatus {
                state: "licensed".into(),
                pro: true,
                plan: if p.plan.is_empty() { "pro".into() } else { p.plan },
                licensee: p.name,
                machine_id: mid,
                trial_days_left: 0,
                trial_total_days: TRIAL_DAYS,
                expires_at: p.exp,
                message: "Лицензия активна".into(),
            },
            Err(e) => LicenseStatus {
                state: "invalid".into(),
                pro: false,
                plan: String::new(),
                licensee: String::new(),
                machine_id: mid,
                trial_days_left: 0,
                trial_total_days: TRIAL_DAYS,
                expires_at: 0,
                message: format!("Сохранённый ключ не подходит: {e}. Введите новый ключ."),
            },
        };
    }

    let (start, _last, rollback) = trial_info(now);
    let elapsed_days = (now - start).max(0) / 86400;
    let left = (TRIAL_DAYS - elapsed_days).max(0);
    if rollback || left <= 0 {
        return LicenseStatus {
            state: "trial_expired".into(),
            pro: false,
            plan: String::new(),
            licensee: String::new(),
            machine_id: mid,
            trial_days_left: 0,
            trial_total_days: TRIAL_DAYS,
            expires_at: 0,
            message: if rollback {
                "Обнаружен перевод системных часов назад — пробный период завершён.".into()
            } else {
                "Пробный период истёк. Введите лицензионный ключ, чтобы открыть Pro-функции.".into()
            },
        };
    }
    LicenseStatus {
        state: "trial".into(),
        pro: true,
        plan: "trial".into(),
        licensee: String::new(),
        machine_id: mid,
        trial_days_left: left,
        trial_total_days: TRIAL_DAYS,
        expires_at: start + TRIAL_DAYS * 86400,
        message: format!("Пробный период: осталось {left} дн. из {TRIAL_DAYS}"),
    }
}

/// Доступны ли Pro-функции (лицензия или активный триал).
pub fn is_pro() -> bool {
    status().pro
}

#[tauri::command]
pub fn cmd_license_status() -> LicenseStatus {
    status()
}

#[tauri::command]
pub fn cmd_license_activate(key: String) -> LicenseStatus {
    let now = now_unix();
    let mid = machine_id();
    match verify_with(PUBLIC_KEY_B64, &key, &mid, now) {
        Ok(_) => {
            save_key(&key);
            status()
        }
        Err(e) => {
            let mut st = status();
            st.message = format!("Ключ не принят: {e}");
            st
        }
    }
}

#[tauri::command]
pub fn cmd_license_deactivate() -> LicenseStatus {
    let _ = std::fs::remove_file(key_path());
    status()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key(seed: [u8; 32], payload: &LicensePayload) -> (String, String) {
        let sk = ed25519_dalek::SigningKey::from_bytes(&seed);
        let pub_b64 = B64_STD.encode(sk.verifying_key().to_bytes());
        let key = sign_key(&seed, payload).unwrap();
        (pub_b64, key)
    }

    #[test]
    fn license_roundtrip_and_checks() {
        let seed = [7u8; 32];
        let payload = LicensePayload {
            v: 1,
            name: "ООО Тест".into(),
            email: "buyer@example.ru".into(),
            plan: "pro".into(),
            machine: "AAAA-BBBB-CCCC-DDDD".into(),
            exp: 0,
            issued: 100,
        };
        let (pub_b64, key) = test_key(seed, &payload);
        let ok = verify_with(&pub_b64, &key, "aaaa-bbbb-cccc-dddd", 200).unwrap();
        assert_eq!(ok.name, "ООО Тест");
        assert_eq!(ok.plan, "pro");
        // Чужой компьютер.
        assert!(verify_with(&pub_b64, &key, "ZZZZ-0000-0000-0000", 200).is_err());
        // Повреждённый ключ.
        let bad = format!("{}x", key);
        assert!(verify_with(&pub_b64, &bad, "AAAA-BBBB-CCCC-DDDD", 200).is_err());
        // Подмена payload без подписи.
        let forged = key.replacen("DP1.", "DP1.eyJ2IjoxfQ.", 1);
        assert!(verify_with(&pub_b64, &forged, "AAAA-BBBB-CCCC-DDDD", 200).is_err());
        // Срок действия.
        let limited = LicensePayload { exp: 150, ..payload.clone() };
        let (pub2, key2) = test_key(seed, &limited);
        assert!(verify_with(&pub2, &key2, "AAAA-BBBB-CCCC-DDDD", 200).is_err());
        assert!(verify_with(&pub2, &key2, "AAAA-BBBB-CCCC-DDDD", 100).is_ok());
        // Ключ без привязки к машине.
        let free = LicensePayload { machine: String::new(), ..payload };
        let (pub3, key3) = test_key(seed, &free);
        assert!(verify_with(&pub3, &key3, "ЛЮБАЯ-МАШИНА", 200).is_ok());
    }
}
