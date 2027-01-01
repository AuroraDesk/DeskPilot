//! Лицензирование DeskPilot: 7-дневный пробный период и офлайн-ключи Ed25519.
//!
//! Ключ выглядит так: `DP1.<payload_base64url>.<signature_base64url>`,
//! где payload — JSON `LicensePayload`, подписанный приватным ключом продавца
//! (инструмент `license-tool`, приватный ключ хранится в `.secrets/` и в поставку не входит).
//! Проверка полностью офлайн по встроенному публичному ключу.
//!
//! Защита от обхода:
//! - ключ обязан быть подписан ключом продавца (Ed25519) и привязан к коду устройства;
//! - состояние пробного периода и «последнее виденное время» хранится в нескольких
//!   независимых местах (файл в данных, ProgramData, два раздела реестра HKCU) в виде
//!   записи с HMAC-SHA256, привязанной к коду устройства; повреждённые/удалённые копии
//!   восстанавливаются из оставшихся, берётся самая ранняя дата начала;
//! - перевод системных часов назад блокирует пробный период и срочные лицензии;
//! - если защищённых записей нет, но в папке данных уже есть база приложения,
//!   пробный период отсчитывается от времени её создания (удаление файлов не сбрасывает триал).

use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Длительность пробного периода, дней.
pub const TRIAL_DAYS: i64 = 7;
const KEY_PREFIX: &str = "DP1";

/// Публичный ключ Ed25519 продавца (32 байта, base64). Приватный ключ — `.secrets/license_key.txt`.
/// Заменяется после `license-tool keygen`.
pub const PUBLIC_KEY_B64: &str = "tXxUpJAz5SS+sZVC+AHTJDjuH+mQ6VJYy0SLU2iJZyw=";

const B64: base64::engine::general_purpose::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;
const B64_STD: base64::engine::general_purpose::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Допустимое расхождение часов (синхронизация NTP), секунды.
const CLOCK_SKEW_SECS: i64 = 900;
/// Как часто продвигать «последнее виденное время», секунды.
const STATE_ADVANCE_SECS: i64 = 60;
/// Секрет для подписи защищённого состояния (trial / high-water mark).
const STATE_PEPPER: &str = "dskp!s7t4te#2027$9f1c0a7e5b2d48c6";
const STATE_PREFIX: &str = "DPT1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LicensePayload {
    pub v: u32,
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub plan: String,
    /// Machine ID покупателя. Пустой ключ не принимается: все ключи привязаны к устройству.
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

#[cfg(windows)]
mod win {
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetVolumeInformationW(
            root_path_name: *const u16,
            volume_name_buffer: *mut u16,
            volume_name_size: u32,
            volume_serial_number: *mut u32,
            maximum_component_length: *mut u32,
            file_system_flags: *mut u32,
            file_system_name_buffer: *mut u16,
            file_system_name_size: u32,
        ) -> i32;
    }
}

#[cfg(windows)]
fn system_volume_serial() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let drive: String = root.chars().take(2).collect();
    let mut root_wide: Vec<u16> = format!("{drive}\\").encode_utf16().collect();
    root_wide.push(0);
    let mut serial: u32 = 0;
    let ok = unsafe {
        win::GetVolumeInformationW(
            root_wide.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut serial,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if ok != 0 {
        format!("{serial:08x}")
    } else {
        String::new()
    }
}

/// Короткий стабильный идентификатор компьютера (XXXX-XXXX-XXXX-XXXX).
/// Учитывает MachineGuid Windows, серийный номер системного тома и имя компьютера.
pub fn machine_id() -> String {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE.get_or_init(compute_machine_id).clone()
}

fn compute_machine_id() -> String {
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
        raw.push(':');
        raw.push_str(system_volume_serial().as_str());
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

fn key_path() -> PathBuf {
    data_dir().join("license.key")
}

fn guard_file_paths() -> Vec<PathBuf> {
    let mut v = vec![data_dir().join("trial.dat")];
    if let Ok(pd) = std::env::var("ProgramData") {
        if !pd.trim().is_empty() {
            v.push(PathBuf::from(pd).join("DeskPilot").join("trial.dat"));
        }
    }
    v
}

#[cfg(windows)]
fn reg_read_str(subkey: &str, name: &str) -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey(subkey).ok()?;
    key.get_value::<String, _>(name).ok()
}

#[cfg(not(windows))]
fn reg_read_str(_subkey: &str, _name: &str) -> Option<String> {
    None
}

#[cfg(windows)]
fn reg_write_str(subkey: &str, name: &str, value: &str) {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.create_subkey(subkey).map(|(k, _)| k) {
        let _ = key.set_value(name, &value.to_string());
    }
}

#[cfg(not(windows))]
fn reg_write_str(_subkey: &str, _name: &str, _value: &str) {}

#[cfg(windows)]
fn reg_read_i64(subkey: &str, name: &str) -> Option<i64> {
    reg_read_str(subkey, name).and_then(|s| s.trim().parse::<i64>().ok())
}

#[cfg(not(windows))]
fn reg_read_i64(_subkey: &str, _name: &str) -> Option<i64> {
    None
}

/// Два независимых раздела реестра HKCU для защищённой записи состояния.
fn guard_reg_slots() -> [(&'static str, &'static str); 2] {
    [
        ("Software\\DeskPilot", "TrialState"),
        ("Software\\Classes\\DeskPilot.License", "Guard"),
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct GuardState {
    start: i64,
    last: i64,
    #[serde(default)]
    machine: String,
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut k = [0u8; BLOCK];
    if key.len() > BLOCK {
        let h = Sha256::digest(key);
        k[..32].copy_from_slice(&h);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    let digest = outer.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

fn state_mac_key(mid: &str) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(STATE_PEPPER.as_bytes());
    h.update(b"|");
    h.update(mid.as_bytes());
    h.update(b"|");
    h.update(PUBLIC_KEY_B64.as_bytes());
    let d = h.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&d);
    out
}

fn const_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn encode_guard(state: &GuardState, mid: &str) -> String {
    let json = serde_json::to_vec(state).unwrap_or_default();
    let payload = B64.encode(&json);
    let mac = hmac_sha256(&state_mac_key(mid), format!("{STATE_PREFIX}.{payload}").as_bytes());
    format!("{STATE_PREFIX}.{payload}.{}", B64.encode(mac))
}

fn decode_guard(raw: &str, mid: &str) -> Option<GuardState> {
    let raw = raw.trim();
    let parts: Vec<&str> = raw.split('.').collect();
    if parts.len() != 3 || parts[0] != STATE_PREFIX {
        return None;
    }
    let mac = B64.decode(parts[2]).ok()?;
    let want = hmac_sha256(&state_mac_key(mid), format!("{STATE_PREFIX}.{}", parts[1]).as_bytes());
    if !const_eq(&mac, &want) {
        return None;
    }
    let json = B64.decode(parts[1]).ok()?;
    let st: GuardState = serde_json::from_slice(&json).ok()?;
    if !st.machine.eq_ignore_ascii_case(mid) {
        return None;
    }
    if st.start < 1_000_000_000 || st.last < st.start {
        return None;
    }
    Some(st)
}

fn read_str_opt(path: &PathBuf) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Переводит системные часы назад?
fn is_rollback(now: i64, last: i64) -> bool {
    now + CLOCK_SKEW_SECS < last
}

/// Самая ранняя дата, которую можно считать началом использования приложения,
/// если защищённых записей ещё нет (переход со старой версии или удаление файлов триала).
fn earliest_usage_footprint(now: i64) -> i64 {
    let mut start = now;
    let dir = crate::core::paths::default_data_dir();
    for p in [dir.join("deskpilot.db"), dir.clone()] {
        if let Ok(md) = std::fs::metadata(&p) {
            if let Ok(created) = md.created() {
                if let Ok(d) = created.duration_since(UNIX_EPOCH) {
                    let t = d.as_secs() as i64;
                    if t > 1_000_000_000 && t < start {
                        start = t;
                    }
                }
            }
        }
    }
    start
}

struct GuardInfo {
    start: i64,
    last: i64,
    rollback: bool,
}

/// Загружает защищённое состояние из всех хранилищ, берёт самые ранние/поздние
/// валидные значения и восстанавливает недостающие или повреждённые копии.
fn guard_info(now: i64, mid: &str) -> GuardInfo {
    let mut found: Vec<GuardState> = Vec::new();
    for p in guard_file_paths() {
        if let Some(raw) = read_str_opt(&p) {
            if let Some(g) = decode_guard(&raw, mid) {
                found.push(g);
            }
        }
    }
    for (sub, name) in guard_reg_slots() {
        if let Some(raw) = reg_read_str(sub, name) {
            if let Some(g) = decode_guard(&raw, mid) {
                found.push(g);
            }
        }
    }

    // Переход со старой версии: старые хранилища без подписи учитываем только тогда,
    // когда защищённых записей ещё нет (иначе подмена старых файлов ничего не даёт).
    let mut legacy_start: Option<i64> = None;
    let mut legacy_last: Option<i64> = None;
    if found.is_empty() {
        if let Some(raw) = read_str_opt(&data_dir().join("trial.json")) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(t) = v.get("start").and_then(|x| x.as_i64()) {
                    if t > 1_000_000_000 {
                        legacy_start = Some(legacy_start.map_or(t, |cur| cur.min(t)));
                    }
                }
                if let Some(t) = v.get("last").and_then(|x| x.as_i64()) {
                    if t > 1_000_000_000 {
                        legacy_last = Some(legacy_last.map_or(t, |cur| cur.max(t)));
                    }
                }
            }
        }
        if let Some(t) = reg_read_i64("Software\\DeskPilot", "TrialStart") {
            if t > 1_000_000_000 {
                legacy_start = Some(legacy_start.map_or(t, |cur| cur.min(t)));
            }
        }
        if let Some(t) = reg_read_i64("Software\\DeskPilot", "TrialLast") {
            if t > 1_000_000_000 {
                legacy_last = Some(legacy_last.map_or(t, |cur| cur.max(t)));
            }
        }
    }

    let (start, last) = if !found.is_empty() {
        let st = found.iter().map(|g| g.start).min().unwrap_or(now);
        let la = found.iter().map(|g| g.last).max().unwrap_or(st).max(st);
        (st, la)
    } else if legacy_start.is_some() || legacy_last.is_some() {
        let st = legacy_start.or(legacy_last).unwrap_or(now).min(now);
        let la = legacy_last.unwrap_or(st).max(st);
        (st, la)
    } else {
        let st = earliest_usage_footprint(now);
        (st, st)
    };

    let rollback = is_rollback(now, last);
    // Продвигаем «последнее виденное время» не чаще раза в минуту и никогда назад.
    let target_last = if rollback {
        last
    } else if now >= last + STATE_ADVANCE_SECS {
        now
    } else {
        last
    };
    let target = GuardState {
        start,
        last: target_last,
        machine: mid.to_string(),
    };
    let encoded = encode_guard(&target, mid);
    // Пишем только в те хранилища, где записи нет или она отличается от актуальной.
    let files = guard_file_paths();
    for (i, p) in files.iter().enumerate() {
        let cur = read_str_opt(p);
        if cur.as_deref() != Some(encoded.as_str()) {
            if i > 0 {
                if let Some(parent) = p.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, &encoded).is_ok() {
                if std::fs::rename(&tmp, p).is_err() {
                    let _ = std::fs::write(p, &encoded);
                    let _ = std::fs::remove_file(&tmp);
                }
            }
        }
    }
    for (sub, name) in guard_reg_slots() {
        if reg_read_str(sub, name).as_deref() != Some(encoded.as_str()) {
            reg_write_str(sub, name, &encoded);
        }
    }
    GuardInfo { start, last, rollback }
}

pub fn saved_key() -> String {
    std::fs::read_to_string(key_path())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn save_key(key: &str) {
    let p = key_path();
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, key.trim()).is_ok() {
        if std::fs::rename(&tmp, &p).is_err() {
            let _ = std::fs::write(&p, key.trim());
            let _ = std::fs::remove_file(&tmp);
        }
    }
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
/// Ключ обязан быть привязан к устройству (`machine` не пустой) и совпадать с ним.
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
    let key_machine = payload.machine.trim();
    if key_machine.is_empty() {
        return Err("Ключ не привязан к устройству. Получите ключ, привязанный к коду этого компьютера.".into());
    }
    if !key_machine.eq_ignore_ascii_case(machine.trim()) {
        return Err("Ключ привязан к другому компьютеру".into());
    }
    if payload.exp < 0 || payload.issued < 0 {
        return Err("Ключ повреждён".into());
    }
    if payload.exp > 0 && payload.issued > 0 && payload.exp <= payload.issued {
        return Err("Некорректный срок действия ключа".into());
    }
    if payload.exp > 0 && now > payload.exp {
        return Err("Срок действия ключа истёк".into());
    }
    Ok(payload)
}

fn invalid_status(mid: String, message: String) -> LicenseStatus {
    LicenseStatus {
        state: "invalid".into(),
        pro: false,
        plan: String::new(),
        licensee: String::new(),
        machine_id: mid,
        trial_days_left: 0,
        trial_total_days: TRIAL_DAYS,
        expires_at: 0,
        message,
    }
}

pub fn status() -> LicenseStatus {
    let now = now_unix();
    let mid = machine_id();
    let key = saved_key();

    if !key.is_empty() {
        return match verify_with(PUBLIC_KEY_B64, &key, &mid, now) {
            Ok(p) => {
                let guard = guard_info(now, &mid);
                if p.exp > 0 && guard.rollback {
                    return invalid_status(
                        mid,
                        "Обнаружен перевод системных часов назад — срочная лицензия приостановлена до восстановления времени.".into(),
                    );
                }
                LicenseStatus {
                    state: "licensed".into(),
                    pro: true,
                    plan: if p.plan.is_empty() { "pro".into() } else { p.plan },
                    licensee: p.name,
                    machine_id: mid,
                    trial_days_left: 0,
                    trial_total_days: TRIAL_DAYS,
                    expires_at: p.exp,
                    message: "Лицензия активна".into(),
                }
            }
            Err(e) => invalid_status(mid, format!("Сохранённый ключ не подходит: {e}. Введите новый ключ.")),
        };
    }

    let guard = guard_info(now, &mid);
    let elapsed_days = ((guard.last.max(now) - guard.start).max(0)) / 86400;
    let left = (TRIAL_DAYS - elapsed_days).max(0);
    if guard.rollback || left <= 0 {
        return LicenseStatus {
            state: "trial_expired".into(),
            pro: false,
            plan: String::new(),
            licensee: String::new(),
            machine_id: mid,
            trial_days_left: 0,
            trial_total_days: TRIAL_DAYS,
            expires_at: 0,
            message: if guard.rollback {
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
        expires_at: guard.start + TRIAL_DAYS * 86400,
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
    let _ = std::fs::remove_file(key_path().with_extension("tmp"));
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
        let bad = format!("{key}x");
        assert!(verify_with(&pub_b64, &bad, "AAAA-BBBB-CCCC-DDDD", 200).is_err());
        // Подмена payload без подписи.
        let forged = key.replacen("DP1.", "DP1.eyJ2IjoxfQ.", 1);
        assert!(verify_with(&pub_b64, &forged, "AAAA-BBBB-CCCC-DDDD", 200).is_err());
        // Срок действия и некорректные даты.
        let limited = LicensePayload { exp: 150, ..payload.clone() };
        let (pub2, key2) = test_key(seed, &limited);
        assert!(verify_with(&pub2, &key2, "AAAA-BBBB-CCCC-DDDD", 200).is_err());
        assert!(verify_with(&pub2, &key2, "AAAA-BBBB-CCCC-DDDD", 100).is_ok());
        let bad_dates = LicensePayload { exp: 90, ..payload.clone() };
        let (pub_bad, key_bad) = test_key(seed, &bad_dates);
        assert!(verify_with(&pub_bad, &key_bad, "AAAA-BBBB-CCCC-DDDD", 100).is_err());
        // Ключ без привязки к устройству не принимается.
        let free = LicensePayload { machine: String::new(), ..payload.clone() };
        let (pub3, key3) = test_key(seed, &free);
        assert!(verify_with(&pub3, &key3, "ЛЮБАЯ-МАШИНА", 200).is_err());
        assert!(verify_with(&pub3, &key3, "AAAA-BBBB-CCCC-DDDD", 200).is_err());
    }

    #[test]
    fn signed_guard_state_detects_tampering_and_foreign_machine() {
        let mid = "AAAA-BBBB-CCCC-DDDD";
        let st = GuardState { start: 1_700_000_000, last: 1_700_100_000, machine: mid.into() };
        let enc = encode_guard(&st, mid);
        let back = decode_guard(&enc, mid).expect("valid state must decode");
        assert_eq!(back.start, st.start);
        assert_eq!(back.last, st.last);
        // Подмена данных или подписи.
        let mut parts: Vec<String> = enc.split('.').map(|s| s.to_string()).collect();
        let forged = GuardState { start: 1_800_000_000, last: 1_800_000_100, machine: mid.into() };
        parts[1] = B64.encode(serde_json::to_vec(&forged).unwrap());
        assert!(decode_guard(&parts.join("."), mid).is_none());
        assert!(decode_guard(&enc, "ZZZZ-0000-0000-0000").is_none());
        let broken = format!("{enc}x");
        assert!(decode_guard(&broken, mid).is_none());
        assert!(decode_guard("DPT1.not-base64.sig", mid).is_none());
    }

    #[test]
    fn clock_rollback_detection() {
        let last = 1_700_000_000;
        assert!(!is_rollback(last + 3600, last));
        assert!(!is_rollback(last - 300, last)); // небольшое расхождение NTP допустимо
        assert!(!is_rollback(1_700_000_000 - CLOCK_SKEW_SECS, last));
        assert!(is_rollback(last - CLOCK_SKEW_SECS - 1, last));
        assert!(is_rollback(last - 86400, last));
    }

    #[test]
    fn machine_id_has_expected_format() {
        let mid = machine_id();
        let parts: Vec<&str> = mid.split('-').collect();
        assert_eq!(parts.len(), 4, "machine_id={mid}");
        assert!(parts.iter().all(|p| p.len() == 4 && p.chars().all(|c| c.is_ascii_hexdigit())));
    }

    #[test]
    fn hmac_matches_rfc4231_vector() {
        // RFC 4231 test case 2.
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        let hex: String = mac.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }
}
