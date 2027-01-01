//! Сейф файлов DeskPilot: AES-256-GCM + Argon2id, зашифрованный индекс,
//! отдельное хранилище со случайными именами, автоблокировка и код восстановления.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::core::config::AppSettings;
use crate::data::AppState;

const B64: base64::engine::general_purpose::GeneralPurpose = base64::engine::general_purpose::STANDARD;
const KEY_AAD: &[u8] = b"deskpilot-safe-key-v1";
const INDEX_AAD: &[u8] = b"deskpilot-safe-index-v1";
const FILE_AAD: &[u8] = b"deskpilot-safe-file-v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SafeEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub folder: String,
    pub size: u64,
    pub added_at: i64,
}

#[derive(Clone, Serialize)]
pub struct SafeStatus {
    pub initialized: bool,
    pub unlocked: bool,
    pub count: usize,
    pub auto_lock_minutes: u32,
    pub hidden: bool,
    pub has_pin: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct SafeMeta {
    v: u32,
    password_salt: String,
    password_nonce: String,
    wrapped_key: String,
    recovery_salt: String,
    recovery_nonce: String,
    recovery_wrapped_key: String,
    index_nonce: String,
    index_data: String,
}

#[derive(Clone)]
struct Unlocked {
    key: [u8; 32],
    meta: SafeMeta,
    entries: Vec<SafeEntry>,
}

struct Inner {
    unlocked: Option<Unlocked>,
    failed: u32,
    locked_until: Option<Instant>,
}

pub struct SafeState {
    inner: Mutex<Inner>,
    /// Сериализует операции записи (добавление/удаление файлов), не блокируя
    /// чтение статуса и списка из UI на время шифрования большого файла.
    write_lock: Mutex<()>,
}

impl Default for SafeState {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                unlocked: None,
                failed: 0,
                locked_until: None,
            }),
            write_lock: Mutex::new(()),
        }
    }
}

fn now_unix() -> i64 {
    crate::core::license::now_unix()
}

pub fn safe_root(state: &AppState) -> PathBuf {
    PathBuf::from(&state.paths.data_directory).join("safe")
}

fn meta_path(state: &AppState) -> PathBuf {
    safe_root(state).join("meta.json")
}

fn blobs_dir(state: &AppState) -> PathBuf {
    safe_root(state).join("blobs")
}

fn norm_path(s: &str) -> String {
    s.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// Истинно, если путь относится к хранилищу сейфа (исключается из индекса/правил/истории).
pub fn path_is_safe(state: &AppState, path: &str) -> bool {
    let p = norm_path(path);
    let root = norm_path(&safe_root(state).to_string_lossy());
    if p.is_empty() || root.is_empty() {
        return false;
    }
    p == root || p.starts_with(&format!("{root}\\"))
}

fn derive_key(secret: &str, salt: &[u8; 16]) -> Result<[u8; 32], String> {
    let params = Params::new(19456, 2, 1, Some(32)).map_err(|e| format!("Ошибка параметров шифрования: {e}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon.hash_password_into(secret.as_bytes(), salt, &mut key).map_err(|e| format!("Ошибка ключа: {e}"))?;
    Ok(key)
}

fn aes_encrypt(key: &[u8; 32], plain: &[u8], aad: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "Ошибка шифра".to_string())?;
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let payload = aes_gcm::aead::Payload { msg: plain, aad };
    let ct = cipher.encrypt(Nonce::from_slice(&nonce), payload).map_err(|_| "Не удалось зашифровать данные".to_string())?;
    Ok((nonce.to_vec(), ct))
}

fn aes_decrypt(key: &[u8; 32], nonce: &[u8], ct: &[u8], aad: &[u8]) -> Result<Vec<u8>, String> {
    if nonce.len() != 12 {
        return Err("Повреждённые данные сейфа".into());
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "Ошибка шифра".to_string())?;
    let payload = aes_gcm::aead::Payload { msg: ct, aad };
    cipher
        .decrypt(Nonce::from_slice(nonce), payload)
        .map_err(|_| "Неверный пароль или повреждённые данные сейфа".to_string())
}

fn rand_salt() -> [u8; 16] {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    salt
}

fn rand_id(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn make_recovery_code() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
    let groups: Vec<String> = hex.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).to_string()).collect();
    format!("SAFE-{}", groups.join("-"))
}

fn normalize_recovery(input: &str) -> String {
    let up = input.trim().to_uppercase();
    let body = up.strip_prefix("SAFE").unwrap_or(&up);
    body.chars().filter(|c| c.is_ascii_hexdigit()).collect::<String>().to_uppercase()
}

fn read_meta(state: &AppState) -> Result<SafeMeta, String> {
    let s = std::fs::read_to_string(meta_path(state)).map_err(|_| "Сейф ещё не создан".to_string())?;
    serde_json::from_str(&s).map_err(|_| "Файл сейфа повреждён".to_string())
}

fn write_meta_atomic(state: &AppState, meta: &SafeMeta) -> Result<(), String> {
    let dir = safe_root(state);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку сейфа: {e}"))?;
    let json = serde_json::to_string(meta).map_err(|e| e.to_string())?;
    let tmp = dir.join("meta.json.tmp");
    std::fs::write(&tmp, json.as_bytes()).map_err(|e| format!("Не удалось сохранить сейф: {e}"))?;
    let dst = dir.join("meta.json");
    if std::fs::rename(&tmp, &dst).is_err() {
        let _ = std::fs::remove_file(&dst);
        std::fs::rename(&tmp, &dst).map_err(|e| format!("Не удалось сохранить сейф: {e}"))?;
    }
    Ok(())
}

fn encrypt_index(meta: &mut SafeMeta, key: &[u8; 32], entries: &[SafeEntry]) -> Result<(), String> {
    let json = serde_json::to_vec(entries).map_err(|e| e.to_string())?;
    let (nonce, ct) = aes_encrypt(key, &json, INDEX_AAD)?;
    meta.index_nonce = B64.encode(nonce);
    meta.index_data = B64.encode(ct);
    Ok(())
}

fn save_entries(state: &AppState, meta: &mut SafeMeta, key: &[u8; 32], entries: &[SafeEntry]) -> Result<(), String> {
    encrypt_index(meta, key, entries)?;
    write_meta_atomic(state, meta)
}

fn decrypt_index(meta: &SafeMeta, key: &[u8; 32]) -> Result<Vec<SafeEntry>, String> {
    let nonce = B64.decode(meta.index_nonce.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let data = B64.decode(meta.index_data.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let plain = aes_decrypt(key, &nonce, &data, INDEX_AAD)?;
    serde_json::from_slice(&plain).map_err(|_| "Индекс сейфа повреждён".to_string())
}

fn wrap_with_password(password: &str, key_to_wrap: &[u8; 32], salt: &[u8; 16]) -> Result<(Vec<u8>, Vec<u8>), String> {
    let kek = derive_key(password, salt)?;
    aes_encrypt(&kek, key_to_wrap, KEY_AAD)
}

fn unwrap_with_secret(secret: &str, salt_b64: &str, nonce_b64: &str, data_b64: &str) -> Result<[u8; 32], String> {
    let salt_v = B64.decode(salt_b64.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let salt: [u8; 16] = salt_v.as_slice().try_into().map_err(|_| "Файл сейфа повреждён".to_string())?;
    let nonce = B64.decode(nonce_b64.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let data = B64.decode(data_b64.trim()).map_err(|_| "Файл сейфа повреждён".to_string())?;
    let kek = derive_key(secret, &salt)?;
    let plain = aes_decrypt(&kek, &nonce, &data, KEY_AAD).map_err(|_| "Неверный пароль".to_string())?;
    plain.as_slice().try_into().map_err(|_| "Файл сейфа повреждён".to_string())
}

fn check_lockout(inner: &Inner) -> Result<(), String> {
    if let Some(until) = inner.locked_until {
        let now = Instant::now();
        if now < until {
            let rem = (until - now).as_secs().max(1);
            return Err(format!("Слишком много попыток. Повторите через {rem} с."));
        }
    }
    Ok(())
}

fn note_failure(inner: &mut Inner) {
    inner.failed = inner.failed.saturating_add(1);
    let delay = match inner.failed {
        0..=2 => 0,
        3 => 5,
        4 => 15,
        5 => 60,
        _ => 300,
    };
    if delay > 0 {
        inner.locked_until = Some(Instant::now() + Duration::from_secs(delay));
    }
}

fn status(state: &AppState, safe: &SafeState) -> SafeStatus {
    let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
    let unlocked = guard.unlocked.as_ref();
    SafeStatus {
        initialized: meta_path(state).is_file(),
        unlocked: unlocked.is_some(),
        count: unlocked.map(|u| u.entries.len()).unwrap_or(0),
        auto_lock_minutes: settings.safe_auto_lock_minutes,
        hidden: settings.safe_hidden,
        has_pin: !settings.safe_pin_hash.trim().is_empty(),
    }
}

fn with_unlocked<T>(safe: &SafeState, f: impl FnOnce(&mut Unlocked) -> Result<T, String>) -> Result<T, String> {
    let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
    let Some(u) = guard.unlocked.as_mut() else {
        return Err("Сейф заблокирован".into());
    };
    f(u)
}

fn entries_view(entries: &[SafeEntry]) -> Vec<SafeEntry> {
    let mut v = entries.to_vec();
    v.sort_by(|a, b| a.folder.to_lowercase().cmp(&b.folder.to_lowercase()).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

#[tauri::command]
pub fn cmd_safe_status(state: State<'_, Arc<AppState>>, safe: State<'_, Arc<SafeState>>) -> SafeStatus {
    status(state.inner().as_ref(), safe.inner().as_ref())
}

#[derive(Serialize)]
pub struct SafeCreateResult {
    pub status: SafeStatus,
    pub recovery_code: String,
}

fn create_safe_blocking(state: &AppState, safe: &SafeState, password: &str) -> Result<SafeCreateResult, String> {
    if meta_path(state).is_file() {
        return Err("Сейф уже создан".into());
    }
    if password.chars().count() < 8 {
        return Err("Пароль сейфа должен быть не короче 8 символов".into());
    }
    let _write = safe.write_lock.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::create_dir_all(blobs_dir(state)).map_err(|e| format!("Не удалось создать хранилище сейфа: {e}"))?;
    let mut vault_key = [0u8; 32];
    OsRng.fill_bytes(&mut vault_key);
    let password_salt = rand_salt();
    let (p_nonce, p_ct) = wrap_with_password(password, &vault_key, &password_salt)?;
    let recovery_code = make_recovery_code();
    let recovery_salt = rand_salt();
    let (r_nonce, r_ct) = wrap_with_password(&normalize_recovery(&recovery_code), &vault_key, &recovery_salt)?;
    let mut meta = SafeMeta {
        v: 1,
        password_salt: B64.encode(password_salt),
        password_nonce: B64.encode(p_nonce),
        wrapped_key: B64.encode(p_ct),
        recovery_salt: B64.encode(recovery_salt),
        recovery_nonce: B64.encode(r_nonce),
        recovery_wrapped_key: B64.encode(r_ct),
        index_nonce: String::new(),
        index_data: String::new(),
    };
    encrypt_index(&mut meta, &vault_key, &[])?;
    write_meta_atomic(state, &meta)?;
    {
        let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.failed = 0;
        guard.locked_until = None;
        guard.unlocked = Some(Unlocked { key: vault_key, meta: meta.clone(), entries: Vec::new() });
    }
    Ok(SafeCreateResult { status: status(state, safe), recovery_code })
}

#[tauri::command]
pub async fn cmd_safe_create(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    password: String,
) -> Result<SafeCreateResult, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || create_safe_blocking(&st, &sf, &password))
        .await
        .map_err(|e| format!("Ошибка создания сейфа: {e}"))?
}

fn unlock_safe_blocking(state: &AppState, safe: &SafeState, password: &str) -> Result<SafeStatus, String> {
    {
        let guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        check_lockout(&guard)?;
    }
    let meta = read_meta(state)?;
    let res = (|| -> Result<([u8; 32], Vec<SafeEntry>), String> {
        let key = unwrap_with_secret(password, &meta.password_salt, &meta.password_nonce, &meta.wrapped_key)?;
        let entries = decrypt_index(&meta, &key)?;
        Ok((key, entries))
    })();
    let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
    match res {
        Ok((key, entries)) => {
            guard.failed = 0;
            guard.locked_until = None;
            guard.unlocked = Some(Unlocked { key, meta: meta.clone(), entries });
            drop(guard);
            crate::shell::seclog::log("safe", "Сейф открыт");
            Ok(status(state, safe))
        }
        Err(_) => {
            note_failure(&mut guard);
            crate::shell::seclog::log("safe", "Неудачная попытка открытия сейфа");
            Err("Неверный пароль".into())
        }
    }
}

#[tauri::command]
pub async fn cmd_safe_unlock(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    password: String,
) -> Result<SafeStatus, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || unlock_safe_blocking(&st, &sf, &password))
        .await
        .map_err(|e| format!("Ошибка открытия сейфа: {e}"))?
}

fn recover_safe_blocking(
    state: &AppState,
    safe: &SafeState,
    code: &str,
    password: &str,
) -> Result<SafeStatus, String> {
    if password.chars().count() < 8 {
        return Err("Новый пароль сейфа должен быть не короче 8 символов".into());
    }
    {
        let guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        check_lockout(&guard)?;
    }
    let _write = safe.write_lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut meta = read_meta(state)?;
    let norm = normalize_recovery(code);
    let key = match unwrap_with_secret(&norm, &meta.recovery_salt, &meta.recovery_nonce, &meta.recovery_wrapped_key) {
        Ok(k) => k,
        Err(_) => {
            let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
            note_failure(&mut guard);
            return Err("Неверный код восстановления".into());
        }
    };
    let entries = decrypt_index(&meta, &key)?;
    let new_salt = rand_salt();
    let (nonce, ct) = wrap_with_password(password, &key, &new_salt)?;
    meta.password_salt = B64.encode(new_salt);
    meta.password_nonce = B64.encode(nonce);
    meta.wrapped_key = B64.encode(ct);
    write_meta_atomic(state, &meta)?;
    let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
    guard.failed = 0;
    guard.locked_until = None;
    guard.unlocked = Some(Unlocked { key, meta, entries });
    drop(guard);
    Ok(status(state, safe))
}

#[tauri::command]
pub async fn cmd_safe_recover(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    code: String,
    password: String,
) -> Result<SafeStatus, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || recover_safe_blocking(&st, &sf, &code, &password))
        .await
        .map_err(|e| format!("Ошибка восстановления сейфа: {e}"))?
}

pub fn lock_from_app(app: &AppHandle) -> bool {
    let safe = app.state::<Arc<SafeState>>();
    let changed = {
        let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.unlocked.take().is_some()
    };
    if changed {
        let _ = app.emit("safe-locked", ());
    }
    changed
}

#[tauri::command]
pub fn cmd_safe_lock(app: AppHandle, state: State<'_, Arc<AppState>>, safe: State<'_, Arc<SafeState>>) -> SafeStatus {
    lock_from_app(&app);
    status(state.inner().as_ref(), safe.inner().as_ref())
}

#[tauri::command]
pub fn cmd_safe_list(safe: State<'_, Arc<SafeState>>) -> Result<Vec<SafeEntry>, String> {
    with_unlocked(safe.inner().as_ref(), |u| Ok(entries_view(&u.entries)))
}

fn sanitize_folder(input: &str) -> Result<String, String> {
    let s = input.trim().replace('\\', "/");
    let parts: Vec<&str> = s
        .split('/')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .collect();
    let out = parts.join("/");
    if out.len() > 512 {
        return Err("Слишком длинный путь папки".into());
    }
    Ok(out)
}

fn sanitize_filename(input: &str) -> Option<String> {
    let base = Path::new(input).file_name()?.to_string_lossy().trim().trim_matches('.').to_string();
    if base.is_empty() || base.len() > 240 || base.contains('\0') {
        None
    } else {
        Some(base)
    }
}

/// Добавление файла: шифрование и запись идут в фоновом потоке, а мьютекс
/// состояния сейфа не удерживается во время чтения/шифрования большого файла.
fn add_file_blocking(state: &AppState, safe: &SafeState, path: &str, folder: Option<&str>) -> Result<Vec<SafeEntry>, String> {
    let src = PathBuf::from(path.trim());
    if !src.is_file() {
        return Err("Указанный файл не найден".into());
    }
    let src_str = src.to_string_lossy().to_string();
    if path_is_safe(state, &src_str) {
        return Err("Нельзя добавить файл из хранилища сейфа".into());
    }
    let name = sanitize_filename(&src_str).ok_or_else(|| "Некорректное имя файла".to_string())?;
    let folder = sanitize_folder(folder.unwrap_or(""))?;

    let _write = safe.write_lock.lock().unwrap_or_else(|e| e.into_inner());
    let (key, orig_meta, orig_entries) = {
        let guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(u) = guard.unlocked.as_ref() else {
            return Err("Сейф заблокирован".into());
        };
        (u.key, u.meta.clone(), u.entries.clone())
    };

    let data = std::fs::read(&src).map_err(|e| format!("Не удалось прочитать файл: {e}"))?;
    let size = data.len() as u64;
    let id = rand_id(16);
    let (nonce, ct) = aes_encrypt(&key, &data, FILE_AAD)?;
    let dir = blobs_dir(state);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать хранилище сейфа: {e}"))?;
    let blob = dir.join(format!("{id}.bin"));
    let mut blob_bytes = nonce;
    blob_bytes.extend_from_slice(&ct);
    std::fs::write(&blob, &blob_bytes).map_err(|e| format!("Не удалось записать файл в сейф: {e}"))?;

    let entry = SafeEntry { id: id.clone(), name: name.clone(), folder, size, added_at: now_unix() };
    let mut entries = orig_entries.clone();
    let mut meta = orig_meta.clone();
    entries.push(entry);
    if let Err(e) = save_entries(state, &mut meta, &key, &entries) {
        let _ = std::fs::remove_file(&blob);
        return Err(e);
    }
    if let Err(e) = std::fs::remove_file(&src) {
        let _ = std::fs::remove_file(&blob);
        let mut rollback_meta = orig_meta;
        let _ = save_entries(state, &mut rollback_meta, &key, &orig_entries);
        return Err(format!("Файл зашифрован, но не удалось удалить оригинал (файл используется?): {e}"));
    }

    {
        let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(u) = guard.unlocked.as_mut() else {
            return Err("Сейф был заблокирован во время добавления. Файл сохранён — откройте сейф заново.".into());
        };
        if u.key != key {
            return Err("Сейф был переоткрыт во время добавления. Файл сохранён.".into());
        }
        u.meta = meta;
        u.entries = entries.clone();
    }
    Ok(entries_view(&entries))
}

#[tauri::command]
pub async fn cmd_safe_add(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    path: String,
    folder: Option<String>,
) -> Result<Vec<SafeEntry>, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        add_file_blocking(&st, &sf, &path, folder.as_deref())
    })
    .await
    .map_err(|e| format!("Ошибка добавления файла: {e}"))?
}

fn extract_blocking(state: &AppState, safe: &SafeState, id: &str, dest: &str) -> Result<String, String> {
    let (key, entry) = {
        let guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(u) = guard.unlocked.as_ref() else {
            return Err("Сейф заблокирован".into());
        };
        let Some(entry) = u.entries.iter().find(|e| e.id == id).cloned() else {
            return Err("Файл не найден в сейфе".into());
        };
        (u.key, entry)
    };
    let blob = blobs_dir(state).join(format!("{}.bin", entry.id));
    let raw = std::fs::read(&blob).map_err(|_| "Зашифрованный файл сейфа не найден".to_string())?;
    if raw.len() < 12 {
        return Err("Файл сейфа повреждён".into());
    }
    let (nonce, ct) = raw.split_at(12);
    let plain = aes_decrypt(&key, nonce, ct, FILE_AAD)?;
    let dest_dir = PathBuf::from(dest.trim());
    if dest.trim().is_empty() {
        return Err("Не выбрана папка для извлечения".into());
    }
    std::fs::create_dir_all(&dest_dir).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    let safe_name = sanitize_filename(&entry.name).unwrap_or_else(|| "file.bin".into());
    let mut target = dest_dir.join(&safe_name);
    if target.exists() {
        let stem = Path::new(&safe_name).file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        let ext = Path::new(&safe_name).extension().and_then(|s| s.to_str()).unwrap_or("");
        for n in 1..1000 {
            let candidate = if ext.is_empty() { dest_dir.join(format!("{stem} ({n})")) } else { dest_dir.join(format!("{stem} ({n}).{ext}")) };
            if !candidate.exists() {
                target = candidate;
                break;
            }
        }
    }
    std::fs::write(&target, &plain).map_err(|e| format!("Не удалось записать извлечённый файл: {e}"))?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn cmd_safe_extract(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    id: String,
    dest: String,
) -> Result<String, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || extract_blocking(&st, &sf, &id, &dest))
        .await
        .map_err(|e| format!("Ошибка извлечения файла: {e}"))?
}

fn delete_blocking(state: &AppState, safe: &SafeState, id: &str) -> Result<Vec<SafeEntry>, String> {
    let _write = safe.write_lock.lock().unwrap_or_else(|e| e.into_inner());
    let (key, mut meta, mut entries) = {
        let guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(u) = guard.unlocked.as_ref() else {
            return Err("Сейф заблокирован".into());
        };
        (u.key, u.meta.clone(), u.entries.clone())
    };
    let Some(pos) = entries.iter().position(|e| e.id == id) else {
        return Err("Файл не найден в сейфе".into());
    };
    let removed = entries.remove(pos);
    save_entries(state, &mut meta, &key, &entries)?;
    let _ = std::fs::remove_file(blobs_dir(state).join(format!("{}.bin", removed.id)));
    {
        let mut guard = safe.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(u) = guard.unlocked.as_mut() {
            if u.key == key {
                u.meta = meta;
                u.entries = entries.clone();
            }
        }
    }
    Ok(entries_view(&entries))
}

#[tauri::command]
pub async fn cmd_safe_delete(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    id: String,
) -> Result<Vec<SafeEntry>, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || delete_blocking(&st, &sf, &id))
        .await
        .map_err(|e| format!("Ошибка удаления файла: {e}"))?
}

fn persist_settings(state: &AppState, mutate: impl FnOnce(&mut AppSettings)) -> Result<(), String> {
    let mut settings = {
        let guard = state.settings.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    };
    mutate(&mut settings);
    let settings = settings.sanitized();
    let conn = state.conn.lock().unwrap_or_else(|e| e.into_inner());
    crate::data::repos::save_settings(&conn, &settings).map_err(|e| format!("Не удалось сохранить настройки: {e}"))?;
    drop(conn);
    *state.settings.lock().unwrap_or_else(|e| e.into_inner()) = settings;
    Ok(())
}

fn hash_pin(pin: &str) -> Result<String, String> {
    let salt = rand_salt();
    let hash = derive_key(pin, &salt)?;
    Ok(format!("argon2id${}${}", B64.encode(salt), B64.encode(hash)))
}

fn verify_pin_hash(pin: &str, stored: &str) -> bool {
    let mut parts = stored.trim().splitn(3, '$');
    if parts.next() != Some("argon2id") {
        return false;
    }
    let Some(salt_b64) = parts.next() else { return false };
    let Some(hash_b64) = parts.next() else { return false };
    let Ok(salt_v) = B64.decode(salt_b64) else { return false };
    let Ok(salt) = <[u8; 16]>::try_from(salt_v.as_slice()) else { return false };
    let Ok(hash_v) = B64.decode(hash_b64) else { return false };
    let Ok(expected) = derive_key(pin, &salt) else { return false };
    if expected.len() != hash_v.len() {
        return false;
    }
    expected.iter().zip(hash_v.iter()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

#[tauri::command]
pub fn cmd_safe_set_auto_lock(state: State<'_, Arc<AppState>>, safe: State<'_, Arc<SafeState>>, minutes: u32) -> Result<SafeStatus, String> {
    persist_settings(state.inner().as_ref(), |s| s.safe_auto_lock_minutes = minutes.clamp(1, 240))?;
    Ok(status(state.inner().as_ref(), safe.inner().as_ref()))
}

fn pin_set_blocking(
    state: &AppState,
    safe: &SafeState,
    current: Option<String>,
    next: String,
) -> Result<SafeStatus, String> {
    let current_hash = state.settings.lock().unwrap_or_else(|e| e.into_inner()).safe_pin_hash.clone();
    if !current_hash.trim().is_empty() {
        let c = current.unwrap_or_default();
        if !verify_pin_hash(&c, &current_hash) {
            return Err("Неверный текущий PIN".into());
        }
    }
    let next_trim = next.trim();
    if !next_trim.is_empty() {
        if next_trim.len() < 4 || next_trim.len() > 12 || !next_trim.chars().all(|c| c.is_ascii_digit()) {
            return Err("PIN должен состоять из 4–12 цифр".into());
        }
    } else if state.settings.lock().unwrap_or_else(|e| e.into_inner()).safe_hidden {
        return Err("Нельзя удалить PIN, пока раздел Сейф скрыт".into());
    }
    let hash = if next_trim.is_empty() { String::new() } else { hash_pin(next_trim)? };
    persist_settings(state, |s| s.safe_pin_hash = hash)?;
    Ok(status(state, safe))
}

#[tauri::command]
pub async fn cmd_safe_pin_set(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    current: Option<String>,
    next: String,
) -> Result<SafeStatus, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || pin_set_blocking(&st, &sf, current, next))
        .await
        .map_err(|e| format!("Ошибка установки PIN: {e}"))?
}

#[tauri::command]
pub async fn cmd_safe_verify_pin(state: State<'_, Arc<AppState>>, pin: String) -> Result<bool, String> {
    let st = state.inner().clone();
    let ok = tauri::async_runtime::spawn_blocking(move || {
        let hash = st.settings.lock().unwrap_or_else(|e| e.into_inner()).safe_pin_hash.clone();
        if hash.trim().is_empty() {
            return false;
        }
        verify_pin_hash(pin.trim(), &hash)
    })
    .await
    .map_err(|e| format!("Ошибка проверки PIN: {e}"))?;
    Ok(ok)
}

fn set_hidden_blocking(
    state: &AppState,
    safe: &SafeState,
    hidden: bool,
    pin: Option<String>,
) -> Result<SafeStatus, String> {
    let settings = state.settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let hash = settings.safe_pin_hash.trim().to_string();
    if hidden {
        if hash.is_empty() {
            return Err("Сначала установите PIN для скрытого раздела".into());
        }
    } else if !hash.is_empty() {
        let p = pin.unwrap_or_default();
        if !verify_pin_hash(p.trim(), &hash) {
            return Err("Неверный PIN".into());
        }
    }
    persist_settings(state, |s| s.safe_hidden = hidden)?;
    Ok(status(state, safe))
}

#[tauri::command]
pub async fn cmd_safe_set_hidden(
    state: State<'_, Arc<AppState>>,
    safe: State<'_, Arc<SafeState>>,
    hidden: bool,
    pin: Option<String>,
) -> Result<SafeStatus, String> {
    let st = state.inner().clone();
    let sf = safe.inner().clone();
    tauri::async_runtime::spawn_blocking(move || set_hidden_blocking(&st, &sf, hidden, pin))
        .await
        .map_err(|e| format!("Ошибка изменения видимости сейфа: {e}"))?
}

#[cfg(windows)]
fn pick_dialog(kind: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let script = if kind == "folder" {
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description='Выберите папку для извлечения'; if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){[Console]::Out.Write($d.SelectedPath)}"
    } else {
        "Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.OpenFileDialog; $d.Title='Выберите файл для сейфа'; if($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK){[Console]::Out.Write($d.FileName)}"
    };
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-STA", "-Command", script]).creation_flags(0x08000000);
    let out = cmd.output().map_err(|e| format!("Не удалось открыть диалог выбора: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() { Err("Выбор отменён".into()) } else { Ok(text) }
}

#[tauri::command]
pub async fn cmd_safe_pick_file() -> Result<String, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| pick_dialog("file"))
            .await
            .map_err(|e| format!("Ошибка диалога выбора: {e}"))?
    }
    #[cfg(not(windows))]
    { Err("Выбор файла пока поддерживается только в Windows".into()) }
}

#[tauri::command]
pub async fn cmd_safe_pick_folder() -> Result<String, String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| pick_dialog("folder"))
            .await
            .map_err(|e| format!("Ошибка диалога выбора: {e}"))?
    }
    #[cfg(not(windows))]
    { Err("Выбор папки пока поддерживается только в Windows".into()) }
}

#[cfg(windows)]
fn user_idle_secs() -> u64 {
    #[repr(C)]
    struct LastInputInfo {
        cb_size: u32,
        dw_time: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetLastInputInfo(plii: *mut LastInputInfo) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTickCount() -> u32;
    }
    unsafe {
        let mut lii = LastInputInfo { cb_size: std::mem::size_of::<LastInputInfo>() as u32, dw_time: 0 };
        if GetLastInputInfo(&mut lii) == 0 {
            return 0;
        }
        let idle = GetTickCount().wrapping_sub(lii.dw_time);
        (idle / 1000) as u64
    }
}

#[cfg(not(windows))]
fn user_idle_secs() -> u64 {
    0
}

#[cfg(windows)]
fn session_locked() -> bool {
    use std::ffi::c_void;
    const UOI_NAME: i32 = 2;
    const DESKTOP_READOBJECTS: u32 = 0x0001;
    #[link(name = "user32")]
    extern "system" {
        fn OpenInputDesktop(dw_flags: u32, f_inherit: i32, dw_desired_access: u32) -> isize;
        fn CloseDesktop(h_desktop: isize) -> i32;
        fn GetUserObjectInformationW(h_obj: isize, n_index: i32, pv_info: *mut c_void, n_length: u32, lpn_needed: *mut u32) -> i32;
    }
    unsafe {
        let h = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if h == 0 {
            return true;
        }
        let mut buf = [0u16; 256];
        let mut needed = 0u32;
        let ok = GetUserObjectInformationW(
            h,
            UOI_NAME,
            buf.as_mut_ptr() as *mut c_void,
            (buf.len() * 2) as u32,
            &mut needed,
        );
        CloseDesktop(h);
        if ok == 0 {
            return true;
        }
        let len = ((needed as usize) / 2).min(buf.len());
        let name = String::from_utf16_lossy(&buf[..len.saturating_sub(1)]);
        !name.eq_ignore_ascii_case("Default")
    }
}

#[cfg(not(windows))]
fn session_locked() -> bool {
    false
}

/// Фоновый сторож: блокирует сейф по бездействию, при блокировке экрана и после сна.
pub fn start_guard(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_wall = now_unix();
        let mut last_instant = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let now_wall = now_unix();
            let now_instant = Instant::now();
            let wall_delta = (now_wall - last_wall).max(0) as u64;
            let inst_delta = now_instant.duration_since(last_instant).as_secs();
            last_wall = now_wall;
            last_instant = now_instant;
            let slept = wall_delta > inst_delta + 3;
            let safe = app.state::<Arc<SafeState>>();
            let unlocked = safe.inner.lock().unwrap_or_else(|e| e.into_inner()).unlocked.is_some();
            if !unlocked {
                continue;
            }
            let auto_min = app
                .state::<Arc<AppState>>()
                .settings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .safe_auto_lock_minutes as u64;
            let locked_screen = session_locked();
            let idle = user_idle_secs();
            if slept || locked_screen || (auto_min > 0 && idle >= auto_min * 60) {
                lock_from_app(&app);
            }
        }
    });
}
