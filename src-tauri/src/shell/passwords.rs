//! Локальный менеджер паролей: сейф шифруется Argon2id + AES-256-GCM.
//! Мастер-пароль нигде не хранится; для просмотра/копирования пароля он запрашивается заново.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::State;

use crate::data::AppState;

const AUTO_LOCK_SECS: u64 = 300;
const B64: base64::engine::general_purpose::GeneralPurpose = base64::engine::general_purpose::STANDARD;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PmEntry {
    id: i64,
    service: String,
    login: String,
    password: String,
    #[serde(default)]
    notes: String,
    created: i64,
    updated: i64,
}

#[derive(Clone, Serialize)]
pub struct PmMeta {
    pub id: i64,
    pub service: String,
    pub login: String,
    pub notes: String,
    pub updated: i64,
}

#[derive(Clone, Serialize)]
pub struct PmStatus {
    pub initialized: bool,
    pub unlocked: bool,
    pub count: usize,
    pub auto_lock_secs: u64,
}

#[derive(Deserialize)]
pub struct PmInput {
    pub id: Option<i64>,
    #[serde(default)]
    pub service: String,
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Serialize, Deserialize)]
struct VaultFile {
    v: u32,
    salt: String,
    nonce: String,
    data: String,
}

struct Unlocked {
    salt: [u8; 16],
    key: [u8; 32],
    entries: Vec<PmEntry>,
    touched: Instant,
}

pub struct PmState {
    inner: Mutex<Option<Unlocked>>,
}

impl Default for PmState {
    fn default() -> Self {
        Self { inner: Mutex::new(None) }
    }
}

fn vault_path() -> PathBuf {
    crate::core::paths::default_data_dir().join("passwords.vault")
}

fn now_unix() -> i64 {
    crate::core::license::now_unix()
}

fn derive_key(master: &str, salt: &[u8; 16]) -> Result<[u8; 32], String> {
    let params = Params::new(19456, 2, 1, Some(32)).map_err(|e| format!("Ошибка параметров шифрования: {e}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon.hash_password_into(master.as_bytes(), salt, &mut key).map_err(|e| format!("Ошибка ключа: {e}"))?;
    Ok(key)
}

fn encrypt_entries(salt: &[u8; 16], key: &[u8; 32], entries: &[PmEntry]) -> Result<VaultFile, String> {
    let json = serde_json::to_vec(entries).map_err(|e| e.to_string())?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "Ошибка шифра".to_string())?;
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let data = cipher
        .encrypt(Nonce::from_slice(&nonce), json.as_slice())
        .map_err(|_| "Не удалось зашифровать сейф".to_string())?;
    Ok(VaultFile { v: 1, salt: B64.encode(salt), nonce: B64.encode(nonce), data: B64.encode(data) })
}

fn read_vault() -> Result<VaultFile, String> {
    let s = std::fs::read_to_string(vault_path()).map_err(|_| "Сейф ещё не создан".to_string())?;
    serde_json::from_str(&s).map_err(|_| "Файл сейфа повреждён".to_string())
}

fn decrypt_vault(file: &VaultFile, master: &str) -> Result<([u8; 16], [u8; 32], Vec<PmEntry>), String> {
    let salt_vec = B64.decode(file.salt.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let salt: [u8; 16] = salt_vec.as_slice().try_into().map_err(|_| "Файл сейфа повреждён".to_string())?;
    let nonce_vec = B64.decode(file.nonce.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let data = B64.decode(file.data.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let key = derive_key(master, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| "Ошибка шифра".to_string())?;
    let plain = cipher
        .decrypt(Nonce::from_slice(&nonce_vec), data.as_slice())
        .map_err(|_| "Неверный мастер-пароль".to_string())?;
    let entries: Vec<PmEntry> = serde_json::from_slice(&plain).map_err(|_| "Файл сейфа повреждён".to_string())?;
    Ok((salt, key, entries))
}

fn write_vault(salt: &[u8; 16], key: &[u8; 32], entries: &[PmEntry]) -> Result<(), String> {
    let file = encrypt_entries(salt, key, entries)?;
    let p = vault_path();
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let s = serde_json::to_string(&file).map_err(|e| e.to_string())?;
    std::fs::write(&p, s).map_err(|e| format!("Не удалось сохранить сейф: {e}"))
}

fn metas(entries: &[PmEntry]) -> Vec<PmMeta> {
    entries
        .iter()
        .map(|e| PmMeta {
            id: e.id,
            service: e.service.clone(),
            login: e.login.clone(),
            notes: e.notes.clone(),
            updated: e.updated,
        })
        .collect()
}

fn make_status(state: &PmState) -> PmStatus {
    let initialized = vault_path().is_file();
    let mut guard = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(u) = guard.as_ref() {
        if u.touched.elapsed().as_secs() >= AUTO_LOCK_SECS {
            *guard = None;
        }
    }
    let unlocked = guard.is_some();
    let count = guard.as_ref().map(|u| u.entries.len()).unwrap_or(0);
    PmStatus { initialized, unlocked, count, auto_lock_secs: AUTO_LOCK_SECS }
}

fn with_unlocked<T>(state: &PmState, f: impl FnOnce(&mut Unlocked) -> Result<T, String>) -> Result<T, String> {
    let mut guard = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(u) = guard.as_ref() {
        if u.touched.elapsed().as_secs() >= AUTO_LOCK_SECS {
            *guard = None;
        }
    }
    let Some(u) = guard.as_mut() else {
        return Err("Сейф паролей заблокирован".into());
    };
    u.touched = Instant::now();
    f(u)
}

/// Возвращает пароль из разблокированного сейфа для шага макроса.
/// Сам пароль в JSON макроса не попадает — подставляется только в момент выполнения.
pub fn macro_password(state: &PmState, id: i64) -> Option<String> {
    with_unlocked(state, |u| {
        Ok(u.entries.iter().find(|e| e.id == id).map(|e| e.password.clone()))
    })
    .ok()
    .flatten()
}

fn reveal_password(id: i64, master: &str) -> Result<String, String> {
    let file = read_vault()?;
    let (_salt, _key, entries) = decrypt_vault(&file, master)?;
    entries
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.password.clone())
        .ok_or_else(|| "Запись не найдена".to_string())
}

fn copy_pwd(pwd: &str, paste: bool, clear_secs: u32) {
    crate::shell::clipboard::copy_text(pwd);
    if paste {
        std::thread::sleep(Duration::from_millis(80));
        crate::shell::clipboard::send_paste();
    }
    // Автоочистка буфера: через N секунд, только если там всё ещё этот пароль.
    if clear_secs > 0 {
        let expected = pwd.to_string();
        let secs = clear_secs as u64;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            if crate::shell::clipboard::clear_if_text(&expected) {
                crate::shell::seclog::log("clipboard", &format!("Буфер обмена очищен через {} с после копирования пароля", secs));
            }
        });
    }
}

#[tauri::command]
pub fn cmd_pm_status(state: State<'_, PmState>) -> PmStatus {
    make_status(state.inner())
}

#[tauri::command]
pub async fn cmd_pm_create(state: State<'_, PmState>, master: String) -> Result<PmStatus, String> {
    if vault_path().is_file() {
        return Err("Сейф уже создан".into());
    }
    if master.chars().count() < 8 {
        return Err("Мастер-пароль должен быть не короче 8 символов".into());
    }
    // Argon2 и запись файла — в фоновом потоке, чтобы UI не зависал.
    let created = tauri::async_runtime::spawn_blocking(move || -> Result<([u8; 16], [u8; 32]), String> {
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let key = derive_key(&master, &salt)?;
        write_vault(&salt, &key, &[])?;
        Ok((salt, key))
    })
    .await
    .map_err(|e| format!("Ошибка создания сейфа: {e}"))??;
    let (salt, key) = created;
    {
        let mut guard = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(Unlocked { salt, key, entries: Vec::new(), touched: Instant::now() });
    }
    Ok(make_status(state.inner()))
}

#[tauri::command]
pub async fn cmd_pm_unlock(state: State<'_, PmState>, master: String) -> Result<PmStatus, String> {
    let decrypted = tauri::async_runtime::spawn_blocking(move || -> Result<([u8; 16], [u8; 32], Vec<PmEntry>), String> {
        let file = read_vault()?;
        decrypt_vault(&file, &master)
    })
    .await
    .map_err(|e| format!("Ошибка открытия сейфа: {e}"))?;
    let (salt, key, entries) = match decrypted {
        Ok(v) => v,
        Err(e) => {
            crate::shell::seclog::log("passwords", &format!("Неудачная попытка открыть менеджер паролей ({e})"));
            return Err(e);
        }
    };
    crate::shell::seclog::log("passwords", "Менеджер паролей разблокирован");
    {
        let mut guard = state.inner.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(Unlocked { salt, key, entries, touched: Instant::now() });
    }
    Ok(make_status(state.inner()))
}

#[tauri::command]
pub fn cmd_pm_lock(state: State<'_, PmState>) -> PmStatus {
    let mut guard = state.inner.lock().unwrap_or_else(|e| e.into_inner());
    *guard = None;
    drop(guard);
    make_status(state.inner())
}

#[tauri::command]
pub fn cmd_pm_list(state: State<'_, PmState>) -> Result<Vec<PmMeta>, String> {
    with_unlocked(state.inner(), |u| Ok(metas(&u.entries)))
}

#[tauri::command]
pub fn cmd_pm_save(state: State<'_, PmState>, entry: PmInput) -> Result<Vec<PmMeta>, String> {
    with_unlocked(state.inner(), |u| {
        let ts = now_unix();
        let service = entry.service.trim().to_string();
        let login = entry.login.trim().to_string();
        let notes = entry.notes.trim().to_string();
        if service.is_empty() {
            return Err("Укажите сервис или сайт".into());
        }
        if let Some(id) = entry.id {
            let Some(e) = u.entries.iter_mut().find(|e| e.id == id) else {
                return Err("Запись не найдена".into());
            };
            e.service = service;
            e.login = login;
            e.notes = notes;
            if !entry.password.is_empty() {
                e.password = entry.password;
            }
            e.updated = ts;
        } else {
            if entry.password.is_empty() {
                return Err("Введите пароль".into());
            }
            let id = u.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
            u.entries.push(PmEntry {
                id,
                service,
                login,
                password: entry.password,
                notes,
                created: ts,
                updated: ts,
            });
        }
        write_vault(&u.salt, &u.key, &u.entries)?;
        Ok(metas(&u.entries))
    })
}

#[tauri::command]
pub fn cmd_pm_delete(state: State<'_, PmState>, id: i64) -> Result<Vec<PmMeta>, String> {
    with_unlocked(state.inner(), |u| {
        u.entries.retain(|e| e.id != id);
        write_vault(&u.salt, &u.key, &u.entries)?;
        Ok(metas(&u.entries))
    })
}

#[tauri::command]
pub async fn cmd_pm_reveal(id: i64, master: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || reveal_password(id, &master))
        .await
        .map_err(|e| format!("Ошибка расшифровки: {e}"))?
}

#[tauri::command]
pub async fn cmd_pm_copy(
    app_state: State<'_, Arc<AppState>>,
    id: i64,
    master: String,
    paste: Option<bool>,
) -> Result<(), String> {
    let clear_secs = app_state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .pm_clip_clear_secs;
    let pwd = tauri::async_runtime::spawn_blocking(move || reveal_password(id, &master))
        .await
        .map_err(|e| format!("Ошибка расшифровки: {e}"))??;
    copy_pwd(&pwd, paste.unwrap_or(false), clear_secs);
    crate::shell::seclog::log("passwords", "Пароль записи скопирован в буфер обмена");
    Ok(())
}

/// Быстрая вставка пароля из палитры (требует разблокированного сейфа).
#[tauri::command]
pub fn cmd_pm_use(
    state: State<'_, PmState>,
    app_state: State<'_, Arc<AppState>>,
    id: i64,
    paste: Option<bool>,
) -> Result<(), String> {
    let clear_secs = app_state
        .settings
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .pm_clip_clear_secs;
    let pwd = with_unlocked(state.inner(), |u| {
        u.entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.password.clone())
            .ok_or_else(|| "Запись не найдена".to_string())
    })?;
    copy_pwd(&pwd, paste.unwrap_or(false), clear_secs);
    crate::shell::seclog::log("passwords", "Пароль записи скопирован в буфер обмена");
    Ok(())
}

#[tauri::command]
pub fn cmd_pm_has_password(state: State<'_, PmState>, text: String) -> bool {
    with_unlocked(state.inner(), |u| Ok(u.entries.iter().any(|e| e.password == text))).unwrap_or(false)
}
