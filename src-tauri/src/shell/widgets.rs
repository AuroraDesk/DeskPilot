//! Виджеты рабочего стола DeskPilot: нагрузка системы и сети, медиаплеер
//! (SMTC + громкость самого плеера через WASAPI) и лента сообщений.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

// ===========================================================================
// Лента сообщений виджета «Сообщения»
// ===========================================================================

static FEED: OnceLock<Mutex<Vec<Value>>> = OnceLock::new();

fn feed_store() -> &'static Mutex<Vec<Value>> {
    FEED.get_or_init(|| Mutex::new(Vec::new()))
}

/// Добавляет сообщение в ленту (последние 60). Вызывается из мест, где
/// приложение показывает уведомление, вместе с источником.
pub fn feed_push(source: &str, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mut v = feed_store().lock().unwrap_or_else(|e| e.into_inner());
    v.push(json!({ "source": source, "text": text, "ts": ts }));
    if v.len() > 60 {
        let extra = v.len() - 60;
        v.drain(0..extra);
    }
}

/// Последние сообщения (сначала новые).
#[tauri::command]
pub fn cmd_desk_feed() -> Vec<Value> {
    let v = feed_store().lock().unwrap_or_else(|e| e.into_inner());
    let mut out = v.clone();
    out.reverse();
    out
}

// ===========================================================================
// Система: ЦП и ОЗУ
// ===========================================================================

static CPU_PREV: OnceLock<Mutex<Option<(u64, u64, u64)>>> = OnceLock::new();

#[tauri::command]
pub async fn cmd_widget_system() -> Value {
    tauri::async_runtime::spawn_blocking(system_stats)
        .await
        .unwrap_or_else(|_| json!({ "cpu": 0.0, "ram_pct": 0.0 }))
}

#[cfg(windows)]
fn sample_cpu_times() -> Option<(u64, u64, u64)> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetSystemTimes;
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return None;
    }
    let ft = |f: &FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    Some((ft(&idle), ft(&kernel), ft(&user)))
}

#[cfg(windows)]
fn system_stats() -> Value {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let lock = CPU_PREV.get_or_init(|| Mutex::new(None));
    let mut prev = lock.lock().unwrap_or_else(|e| e.into_inner());
    let now = sample_cpu_times();
    let mut cpu = 0.0f64;
    if let Some((i, k, u)) = now {
        if prev.is_none() {
            // Первый замер: снимаем базовую точку и через короткую паузу считаем дельту.
            drop(prev);
            std::thread::sleep(Duration::from_millis(120));
            prev = lock.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((i2, k2, u2)) = sample_cpu_times() {
                let total = (k2 - k) + (u2 - u);
                let idle_d = i2 - i;
                if total > 0 {
                    cpu = (1.0 - idle_d as f64 / total as f64) * 100.0;
                }
                *prev = Some((i2, k2, u2));
            } else {
                *prev = Some((i, k, u));
            }
        } else if let Some((pi, pk, pu)) = *prev {
            let total = k.saturating_sub(pk) + u.saturating_sub(pu);
            let idle_d = i.saturating_sub(pi);
            if total > 0 {
                cpu = (1.0 - idle_d as f64 / total as f64) * 100.0;
            }
            *prev = Some((i, k, u));
        }
    }
    drop(prev);

    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let (mut ram_pct, mut used_gb, mut total_gb) = (0.0f64, 0.0f64, 0.0f64);
    if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
        ram_pct = mem.dwMemoryLoad as f64;
        let total = mem.ullTotalPhys as f64;
        let avail = mem.ullAvailPhys as f64;
        if total > 0.0 {
            total_gb = total / 1024.0 / 1024.0 / 1024.0;
            used_gb = (total - avail) / 1024.0 / 1024.0 / 1024.0;
        }
    }
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    json!({
        "cpu": (cpu.clamp(0.0, 100.0) * 10.0).round() / 10.0,
        "ram_pct": ram_pct.round(),
        "ram_used_gb": (used_gb * 10.0).round() / 10.0,
        "ram_total_gb": (total_gb * 10.0).round() / 10.0,
        "cores": cores,
    })
}

#[cfg(not(windows))]
fn system_stats() -> Value {
    json!({ "cpu": 0.0, "ram_pct": 0.0, "ram_used_gb": 0.0, "ram_total_gb": 0.0, "cores": 0 })
}

// ===========================================================================
// Сеть: приём/отдача и пинг
// ===========================================================================

static NET_PREV: OnceLock<Mutex<Option<(Instant, u64, u64)>>> = OnceLock::new();
static PING_CACHE: OnceLock<Mutex<(Instant, Option<u32>)>> = OnceLock::new();
static PING_ERR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
pub async fn cmd_widget_net() -> Value {
    tauri::async_runtime::spawn_blocking(net_stats)
        .await
        .unwrap_or_else(|_| json!({ "rx_bps": 0.0, "tx_bps": 0.0, "online": false, "ping_ms": null }))
}

fn ping_once() -> Option<u32> {
    use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
    let targets = ["1.1.1.1:443", "8.8.8.8:53", "ya.ru:443"];
    for t in targets {
        let addrs: Vec<SocketAddr> = match t.to_socket_addrs() {
            Ok(a) => a.collect(),
            Err(_) => continue,
        };
        let Some(addr) = addrs.into_iter().next() else { continue };
        let start = Instant::now();
        if TcpStream::connect_timeout(&addr, Duration::from_millis(700)).is_ok() {
            return Some(start.elapsed().as_millis().min(9999) as u32);
        }
    }
    None
}

fn ping_cached() -> Value {
    let cache = PING_CACHE.get_or_init(|| Mutex::new((Instant::now() - Duration::from_secs(60), None)));
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    if c.0.elapsed() < Duration::from_millis(2500) {
        return match c.1 {
            Some(ms) => json!(ms),
            None => Value::Null,
        };
    }
    drop(c);
    let _ = &PING_ERR;
    let res = ping_once();
    let mut c = cache.lock().unwrap_or_else(|e| e.into_inner());
    *c = (Instant::now(), res);
    match res {
        Some(ms) => json!(ms),
        None => Value::Null,
    }
}

#[cfg(windows)]
fn net_stats() -> Value {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};

    let mut total_in: u64 = 0;
    let mut total_out: u64 = 0;
    let mut best_traffic: u64 = 0;
    let mut iface = String::new();
    let mut online = false;
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let err = GetIfTable2(&mut table);
        if !table.is_null() && err.0 == 0 {
            let n = (*table).NumEntries as usize;
            let rows = (*table).Table.as_ptr();
            for i in 0..n {
                let row = &*rows.add(i);
                // IfOperStatusUp = 1; пропускаем loopback (24) и tunnel (131)
                if row.OperStatus.0 != 1 || row.Type == 24 || row.Type == 131 {
                    continue;
                }
                let traffic = row.InOctets.saturating_add(row.OutOctets);
                if traffic == 0 && row.TransmitLinkSpeed == 0 {
                    continue;
                }
                total_in = total_in.saturating_add(row.InOctets);
                total_out = total_out.saturating_add(row.OutOctets);
                online = true;
                if iface.is_empty() || traffic > best_traffic {
                    best_traffic = traffic;
                    let alias = String::from_utf16_lossy(&row.Alias);
                    let alias = alias.trim_matches('\0').trim().to_string();
                    let desc = String::from_utf16_lossy(&row.Description);
                    let desc = desc.trim_matches('\0').trim().to_string();
                    iface = if !alias.is_empty() { alias } else { desc };
                }
            }
            FreeMibTable(table as *const core::ffi::c_void);
        }
    }
    let now = Instant::now();
    let lock = NET_PREV.get_or_init(|| Mutex::new(None));
    let mut prev = lock.lock().unwrap_or_else(|e| e.into_inner());
    let mut rx = 0.0f64;
    let mut tx = 0.0f64;
    let mut first = false;
    if let Some((pt, pin, pout)) = *prev {
        let dt = now.duration_since(pt).as_secs_f64();
        if dt > 0.05 {
            rx = total_in.saturating_sub(pin) as f64 / dt;
            tx = total_out.saturating_sub(pout) as f64 / dt;
        }
    } else {
        first = true;
    }
    *prev = Some((now, total_in, total_out));
    drop(prev);
    let ping = ping_cached();
    let iface: String = iface.chars().take(22).collect();
    json!({
        "rx_bps": rx,
        "tx_bps": tx,
        "online": online,
        "iface": iface,
        "ping_ms": ping,
        "first": first,
    })
}

#[cfg(not(windows))]
fn net_stats() -> Value {
    json!({ "rx_bps": 0.0, "tx_bps": 0.0, "online": false, "iface": "", "ping_ms": null, "first": false })
}

// ===========================================================================
// Медиаплеер: SMTC (что играет) + управление + громкость самого плеера
// ===========================================================================

static MEDIA_PID: OnceLock<Mutex<Option<u32>>> = OnceLock::new();
static MEDIA_ART: OnceLock<Mutex<Option<(String, String)>>> = OnceLock::new();

#[cfg(windows)]
fn com_init_mta() -> bool {
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    hr.is_ok()
}

#[cfg(windows)]
fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    struct Noop;
    impl Wake for Noop {
        fn wake(self: Arc<Self>) {}
    }
    let waker = Waker::from(Arc::new(Noop));
    let mut cx = Context::from_waker(&waker);
    let mut fut = Box::pin(fut);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::sleep(Duration::from_millis(4)),
        }
    }
}

/// Синхронно ждёт завершения WinRT-операции.
#[cfg(windows)]
fn wait_winrt<T: windows::core::RuntimeType + Clone + 'static>(
    op: windows::core::Result<windows_future::IAsyncOperation<T>>,
) -> Option<T> {
    use std::future::IntoFuture;
    let op = op.ok()?;
    block_on(op.into_future()).ok()
}

#[cfg(windows)]
struct ComGuard(bool);
#[cfg(windows)]
impl ComGuard {
    fn new() -> Self {
        Self(com_init_mta())
    }
}
#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

#[cfg(windows)]
fn process_exe_name(pid: u32) -> String {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

/// Общая громкость активной медиа-сессии (не системная): находит сессию
/// процесса-плеера и при необходимости меняет её громкость.
#[cfg(windows)]
fn player_volume(target_exe: &str, set_to: Option<f32>) -> Option<f32> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{
        AudioSessionStateActive, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
        eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    let target_exe = target_exe.to_lowercase();
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        let mgr: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None::<*const windows::Win32::System::Com::StructuredStorage::PROPVARIANT>).ok()?;
        let list = mgr.GetSessionEnumerator().ok()?;
        let count = list.GetCount().ok()?;
        let my_pid = std::process::id();
        let mut candidate: Option<(bool, String, ISimpleAudioVolume, f32)> = None;
        for i in 0..count {
            let Ok(ctrl) = list.GetSession(i) else { continue };
            let Ok(ctrl2) = ctrl.cast::<windows::Win32::Media::Audio::IAudioSessionControl2>() else { continue };
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            if pid == my_pid || pid == 0 {
                continue;
            }
            let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
            let cur = vol.GetMasterVolume().unwrap_or(1.0);
            let active = ctrl2.GetState().map(|s| s == AudioSessionStateActive).unwrap_or(false);
            let exe = process_exe_name(pid).to_lowercase();
            let matches = !target_exe.is_empty() && exe == target_exe;
            let better = match &candidate {
                None => true,
                Some((best_match, _, _, _)) => (matches && !*best_match) || (!*best_match && !matches && active),
            };
            if better && (matches || active) {
                candidate = Some((matches, exe, vol, cur));
                if matches {
                    break;
                }
            }
        }
        let (_, _, vol, cur) = candidate?;
        if let Some(v) = set_to {
            let v = v.clamp(0.0, 1.0);
            let _ = vol.SetMasterVolume(v, std::ptr::null());
            return Some(v);
        }
        Some(cur)
    }
}

#[cfg(windows)]
fn media_info() -> Value {
    use windows::core::Interface;
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as PS;
    use windows::Storage::Streams::DataReader;

    let _com = ComGuard::new();
    let mgr = match wait_winrt(GlobalSystemMediaTransportControlsSessionManager::RequestAsync()) {
        Some(r) => r,
        None => return json!({ "found": false }),
    };
    let session = match mgr.GetCurrentSession() {
        Ok(s) => s,
        Err(_) => return json!({ "found": false }),
    };
    let mut title = String::new();
    let mut artist = String::new();
    let mut album = String::new();
    let mut art = String::new();
    if let Some(props) = wait_winrt(session.TryGetMediaPropertiesAsync()) {
        title = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
        artist = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
        album = props.AlbumTitle().map(|s| s.to_string_lossy()).unwrap_or_default();
        if let Ok(thumb) = props.Thumbnail() {
            let key = format!("{title}|{artist}|{album}");
            let cache = MEDIA_ART.get_or_init(|| Mutex::new(None));
            let cached = cache.lock().ok().and_then(|c| c.clone());
            if let Some((k, url)) = cached {
                if k == key {
                    art = url;
                }
            }
            if art.is_empty() {
                if let Some(stream) = wait_winrt(thumb.OpenReadAsync()) {
                    if let Ok(input) = stream.GetInputStreamAt(0) {
                        if let Ok(reader) = DataReader::CreateDataReader(&input) {
                            if let Ok(size) = stream.Size() {
                                let take = size.min(2 * 1024 * 1024) as u32;
                                // DataReader отдаёт байты только после LoadAsync (инициализация буфера).
                                if take > 0 {
                                    if let Some(loaded) = wait_winrt(reader.LoadAsync(take)) {
                                        let n = loaded.min(take) as usize;
                                        let mut bytes = vec![0u8; n];
                                        if n > 0 && reader.ReadBytes(&mut bytes).is_ok() {
                                            use base64::Engine;
                                            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                                            let ct = stream
                                                .ContentType()
                                                .map(|s| s.to_string_lossy().to_lowercase())
                                                .unwrap_or_default();
                                            let mime = if ct.starts_with("image/") {
                                                ct.as_str()
                                            } else if bytes.starts_with(&[0xFF, 0xD8]) {
                                                "image/jpeg"
                                            } else if bytes.starts_with(b"\x89PNG") {
                                                "image/png"
                                            } else if bytes.len() > 11 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
                                                "image/webp"
                                            } else {
                                                "image/png"
                                            };
                                            art = format!("data:{mime};base64,{b64}");
                                            if let Ok(mut c) = cache.lock() {
                                                *c = Some((key, art.clone()));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let playing = session
        .GetPlaybackInfo()
        .and_then(|i| i.PlaybackStatus())
        .map(|s| s == PS::Playing)
        .unwrap_or(false);
    let (mut pos_ms, mut dur_ms) = (0i64, 0i64);
    if let Ok(tl) = session.GetTimelineProperties() {
        let pos = tl.Position().map(|t| t.Duration).unwrap_or(0);
        let start = tl.StartTime().map(|t| t.Duration).unwrap_or(0);
        let end = tl.EndTime().map(|t| t.Duration).unwrap_or(0);
        pos_ms = ((pos - start) / 10_000).max(0);
        dur_ms = ((end - start) / 10_000).max(0);
    }
    let app_id = session.SourceAppUserModelId().map(|s| s.to_string_lossy()).unwrap_or_default();
    let exe = app_id.rsplit(['\\', '/', '!']).next().unwrap_or(&app_id).to_string();
    let exe_clean = exe.trim_end_matches(".exe").to_string();
    // Определяем процесс плеера по имени exe из AUMID (для громкости сессии).
    let mut pid_found: Option<u32> = None;
    {
        use windows::Win32::Media::Audio::{
            AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
            MMDeviceEnumerator, eConsole, eRender,
        };
        use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
        unsafe {
            if let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) {
                if let Ok(dev) = en.GetDefaultAudioEndpoint(eRender, eConsole) {
                    if let Ok(m) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None::<*const windows::Win32::System::Com::StructuredStorage::PROPVARIANT>) {
                        if let Ok(list) = m.GetSessionEnumerator() {
                            if let Ok(count) = list.GetCount() {
                                for i in 0..count {
                                    if let Ok(c) = list.GetSession(i) {
                                        if let Ok(c2) = c.cast::<IAudioSessionControl2>() {
                                            let pid = c2.GetProcessId().unwrap_or(0);
                                            if pid == std::process::id() || pid == 0 {
                                                continue;
                                            }
                                            let name = process_exe_name(pid).to_lowercase();
                                            let active = c2.GetState().map(|s| s == AudioSessionStateActive).unwrap_or(false);
                                            let matches = !exe.is_empty()
                                                && (name == format!("{}.exe", exe_clean.to_lowercase())
                                                    || name.starts_with(&exe_clean.to_lowercase()));
                                            if matches && (active || pid_found.is_none()) {
                                                pid_found = Some(pid);
                                                if active {
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(pid) = pid_found {
        if let Ok(mut g) = MEDIA_PID.get_or_init(|| Mutex::new(None)).lock() {
            *g = Some(pid);
        }
    }
    let exe_for_vol = if exe.is_empty() { String::new() } else { format!("{}.exe", exe_clean) };
    let vol = player_volume(&exe_for_vol, None);
    json!({
        "found": !title.is_empty() || !artist.is_empty() || !app_id.is_empty(),
        "title": title,
        "artist": artist,
        "album": album,
        "art": art,
        "playing": playing,
        "position_ms": pos_ms,
        "duration_ms": dur_ms,
        "app": exe_clean,
        "app_id": app_id,
        "volume": vol,
    })
}

#[cfg(not(windows))]
fn media_info() -> Value {
    json!({ "found": false })
}

#[tauri::command]
pub async fn cmd_widget_media() -> Value {
    tauri::async_runtime::spawn_blocking(media_info)
        .await
        .unwrap_or_else(|_| json!({ "found": false }))
}

/// Отправляет медиа-клавишу (prev / toggle / next) текущему плееру.
#[tauri::command]
pub fn cmd_widget_media_action(action: String) -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_MEDIA_NEXT_TRACK,
            VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
        };
        let vk: VIRTUAL_KEY = match action.as_str() {
            "next" => VK_MEDIA_NEXT_TRACK,
            "prev" => VK_MEDIA_PREV_TRACK,
            _ => VK_MEDIA_PLAY_PAUSE,
        };
        let mk = |up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: windows::Win32::UI::Input::KeyboardAndMouse::INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(&[mk(false)], std::mem::size_of::<INPUT>() as i32);
            std::thread::sleep(Duration::from_millis(30));
            SendInput(&[mk(true)], std::mem::size_of::<INPUT>() as i32);
        }
        true
    }
    #[cfg(not(windows))]
    {
        let _ = action;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_keeps_newest_first() {
        feed_push("Тест", "первое");
        feed_push("Тест", "второе");
        let items = cmd_desk_feed();
        assert!(items.len() >= 2);
        assert_eq!(items[0]["text"], "второе");
        assert_eq!(items[0]["source"], "Тест");
    }

    #[test]
    fn system_and_net_stats_have_fields() {
        let s = system_stats();
        assert!(s.get("cpu").is_some());
        assert!(s.get("ram_pct").is_some());
        assert!(s.get("ram_total_gb").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0);
        let n = net_stats();
        assert!(n.get("rx_bps").is_some());
        assert!(n.get("online").is_some());
        let n2 = net_stats();
        assert!(n2.get("rx_bps").is_some());
    }

    #[test]
    fn media_info_returns_object() {
        let m = media_info();
        assert!(m.get("found").is_some());
    }
}

/// Громкость самого плеера (0..1 или дельта). Возвращает новое значение.
#[tauri::command]
pub async fn cmd_widget_media_volume(app_id: Option<String>, volume: Option<f32>, delta: Option<i32>) -> Value {
    #[cfg(windows)]
    {
        let r = tauri::async_runtime::spawn_blocking(move || {
            let _com = ComGuard::new();
            let exe = {
                let id = app_id.unwrap_or_default();
                let last = id.rsplit(['\\', '/', '!']).next().unwrap_or(&id).to_string();
                let clean = last.trim_end_matches(".exe").to_lowercase();
                if clean.is_empty() { String::new() } else { format!("{clean}.exe") }
            };
            let cur = player_volume(&exe, None);
            let target = if let Some(v) = volume {
                Some(v)
            } else if let Some(d) = delta {
                Some(cur.unwrap_or(1.0) + d as f32 / 100.0)
            } else {
                None
            };
            let now = player_volume(&exe, target);
            json!({ "ok": now.is_some(), "volume": now })
        })
        .await
        .unwrap_or_else(|_| json!({ "ok": false, "volume": null }));
        r
    }
    #[cfg(not(windows))]
    {
        let _ = (app_id, volume, delta);
        json!({ "ok": false, "volume": null })
    }
}
