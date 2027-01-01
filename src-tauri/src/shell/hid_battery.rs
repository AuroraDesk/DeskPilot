//! Чтение заряда устройств, подключённых через USB-донглы Logitech:
//! * приёмники Logitech с HID++ 2.0 (клавиатуры/мыши, например C539) —
//!   фичи 0x1004 (Unified battery), 0x1000 (Battery level status),
//!   0x1001 (Battery voltage), имя устройства 0x0005;
//! * гарнитура Logitech G435 LIGHTSPEED (046d:0acb и 046d:0adf) — фирменный
//!   протокол через vendor-коллекцию донгла. Чтение G435 на ~0.6 с прерывает
//!   звук (так работает прошивка донгла), поэтому результат кэшируется и
//!   автоматически перечитывается не чаще раза в 10 минут (или по кнопке
//!   «Обновить сейчас»).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::battery::BatteryDevice;

pub fn scan(force_g435: bool) -> Vec<BatteryDevice> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        imp::scan_impl(force_g435, &mut out);
    }
    let _ = force_g435;
    out
}

/// Диагностика HID-устройств Logitech (для CLI `hid-debug`).
pub fn debug_scan() -> Vec<String> {
    let mut lines = Vec::new();
    #[cfg(windows)]
    {
        imp::debug_impl(&mut lines);
    }
    lines
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;

    use windows::core::PCWSTR;
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
        SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
        SETUP_DI_GET_CLASS_DEVS_FLAGS, SP_DEVICE_INTERFACE_DATA,
        SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid,
        HidD_GetPreparsedData, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_STATUS_SUCCESS,
        PHIDP_PREPARSED_DATA,
    };
    use windows::Win32::Foundation::{
        CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED,
        FILE_SHARE_MODE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_FLAGS_AND_ATTRIBUTES,
        OPEN_EXISTING,
    };
    use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    const VID_LOGITECH: u16 = 0x046d;
    const PID_G435_ACB: u16 = 0x0acb;
    const PID_G435_ADF: u16 = 0x0adf;
    const HR_IO_PENDING: u32 = 0x8007_03E5;

    struct HidHandle {
        handle: HANDLE,
        vid: u16,
        pid: u16,
        usage_page: u16,
        usage: u16,
        input_len: usize,
        output_len: usize,
        feature_len: usize,
    }

    impl Drop for HidHandle {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }

    impl HidHandle {
        fn read_timeout(&self, buf: &mut [u8], timeout_ms: u32) -> Option<usize> {
            unsafe {
                let ev = CreateEventW(None, true, false, PCWSTR::null()).ok()?;
                let mut ov = OVERLAPPED::default();
                ov.hEvent = ev;
                let mut n = 0u32;
                let res = ReadFile(self.handle, Some(buf), Some(&mut n), Some(&mut ov));
                let out = match res {
                    Ok(()) => Some(n as usize),
                    Err(e) if e.code().0 as u32 == HR_IO_PENDING => {
                        if WaitForSingleObject(ev, timeout_ms) == WAIT_OBJECT_0 {
                            let mut tr = 0u32;
                            if GetOverlappedResult(self.handle, &ov, &mut tr, false).is_ok() {
                                Some(tr as usize)
                            } else {
                                None
                            }
                        } else {
                            let _ = CancelIoEx(self.handle, Some(&ov));
                            let mut tr = 0u32;
                            let _ = GetOverlappedResult(self.handle, &ov, &mut tr, true);
                            None
                        }
                    }
                    Err(_) => None,
                };
                let _ = CloseHandle(ev);
                out
            }
        }

        fn write_timeout(&self, buf: &[u8], timeout_ms: u32) -> bool {
            unsafe {
                let Ok(ev) = CreateEventW(None, true, false, PCWSTR::null()) else {
                    return false;
                };
                let mut ov = OVERLAPPED::default();
                ov.hEvent = ev;
                let mut n = 0u32;
                let res = WriteFile(self.handle, Some(buf), Some(&mut n), Some(&mut ov));
                let ok = match res {
                    Ok(()) => true,
                    Err(e) if e.code().0 as u32 == HR_IO_PENDING => {
                        if WaitForSingleObject(ev, timeout_ms) == WAIT_OBJECT_0 {
                            let mut tr = 0u32;
                            GetOverlappedResult(self.handle, &ov, &mut tr, false).is_ok()
                        } else {
                            let _ = CancelIoEx(self.handle, Some(&ov));
                            let mut tr = 0u32;
                            let _ = GetOverlappedResult(self.handle, &ov, &mut tr, true);
                            false
                        }
                    }
                    Err(_) => false,
                };
                let _ = CloseHandle(ev);
                ok
            }
        }

        fn get_feature(&self, buf: &mut [u8]) -> bool {
            unsafe {
                HidD_GetFeature(
                    self.handle,
                    buf.as_mut_ptr() as *mut c_void,
                    buf.len() as u32,
                )
            }
        }

        // ---------- HID++ 2.0 (приёмники Logitech) ----------

        fn hidpp_request(
            &self,
            dev_idx: u8,
            feat: u8,
            func: u8,
            params: &[u8],
            timeout_ms: u32,
        ) -> Reply {
            if self.output_len < 20 || self.input_len < 7 {
                return Reply::None;
            }
            let funcbyte = ((func & 0x0f) << 4) | 0x01; // Software ID = 1
            let mut req = vec![0u8; self.output_len];
            req[0] = 0x11; // long report
            req[1] = dev_idx;
            req[2] = feat;
            req[3] = funcbyte;
            let n = params.len().min(req.len().saturating_sub(4));
            req[4..4 + n].copy_from_slice(&params[..n]);
            if !self.write_timeout(&req, 500) {
                return Reply::None;
            }
            let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
            loop {
                let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                    return Reply::None;
                };
                let wait = (left.as_millis() as u32).clamp(1, 120);
                let mut buf = vec![0u8; self.input_len];
                let Some(n) = self.read_timeout(&mut buf, wait) else {
                    std::thread::sleep(Duration::from_millis(4));
                    continue;
                };
                if n < 4 {
                    continue;
                }
                if buf[0] != 0x11 && buf[0] != 0x10 {
                    continue;
                }
                if buf[1] != dev_idx {
                    continue;
                }
                if buf[2] == 0xff && buf[3] == feat && n >= 5 && buf[4] == funcbyte {
                    return Reply::Error(if n >= 6 { buf[5] } else { 0xff });
                }
                if buf[2] == feat && buf[3] == funcbyte {
                    return Reply::Data(buf[4..n].to_vec());
                }
            }
        }

        /// Возвращает индекс фичи; Ok(None) — устройство ответило, но фичи нет;
        /// Err(()) — устройство не отвечает (канал свободен).
        fn root_get_feature(&self, dev_idx: u8, feature: u16) -> Result<Option<u8>, ()> {
            let params = [(feature >> 8) as u8, (feature & 0xff) as u8];
            match self.hidpp_request(dev_idx, 0x00, 0x00, &params, 350) {
                Reply::Data(p) => {
                    if p.is_empty() || p[0] == 0 {
                        Ok(None)
                    } else {
                        Ok(Some(p[0]))
                    }
                }
                Reply::Error(_) => Ok(None),
                Reply::None => Err(()),
            }
        }

        fn hidpp_device_name(&self, dev_idx: u8) -> Option<String> {
            let fi = match self.root_get_feature(dev_idx, 0x0005) {
                Ok(Some(fi)) => fi,
                _ => return None,
            };
            let count = match self.hidpp_request(dev_idx, fi, 0x00, &[], 350) {
                Reply::Data(p) if !p.is_empty() => p[0] as usize,
                _ => return None,
            };
            if count == 0 || count > 64 {
                return None;
            }
            let mut name = Vec::new();
            let mut index = 0usize;
            while index < count {
                let p = match self.hidpp_request(dev_idx, fi, 0x01, &[index as u8], 350) {
                    Reply::Data(p) => p,
                    _ => break,
                };
                if p.is_empty() {
                    break;
                }
                let take = p.len().min(count - index);
                let mut added = 0usize;
                for b in &p[..take] {
                    if *b == 0 {
                        break;
                    }
                    if (0x20..=0x7e).contains(b) {
                        name.push(*b);
                        added += 1;
                    }
                }
                if added == 0 {
                    break;
                }
                index += take;
            }
            if name.is_empty() {
                return None;
            }
            let mut s = String::from_utf8_lossy(&name).trim().to_string();
            if s.is_empty() {
                return None;
            }
            if !s.to_lowercase().starts_with("logitech") {
                s = format!("Logitech {s}");
            }
            Some(s)
        }

        fn read_unified_battery(&self, dev_idx: u8, fi: u8) -> Option<(Option<u8>, Option<bool>)> {
            let _ = self.hidpp_request(dev_idx, fi, 0x00, &[], 350); // capabilities
            match self.hidpp_request(dev_idx, fi, 0x01, &[], 350) {
                Reply::Data(p) if p.len() >= 3 => {
                    let level = p[0].min(100);
                    let charging = match p[2] {
                        1 | 2 => Some(true),
                        0 | 3 | 4 => Some(false),
                        _ => None,
                    };
                    Some((Some(level), charging))
                }
                _ => None,
            }
        }

        fn read_level_status(&self, dev_idx: u8, fi: u8) -> Option<(Option<u8>, Option<bool>)> {
            match self.hidpp_request(dev_idx, fi, 0x00, &[], 350) {
                Reply::Data(p) if p.len() >= 3 => {
                    let cap = p[0].min(100);
                    match p[2] {
                        3 => Some((Some(100), Some(false))),
                        0 => Some((Some(cap), Some(false))),
                        1 | 2 | 4 => Some((if cap > 0 { Some(cap) } else { None }, Some(true))),
                        _ => Some((if cap > 0 { Some(cap) } else { None }, None)),
                    }
                }
                _ => None,
            }
        }

        fn read_voltage(&self, dev_idx: u8, fi: u8) -> Option<(Option<u8>, Option<bool>)> {
            match self.hidpp_request(dev_idx, fi, 0x00, &[], 350) {
                Reply::Data(p) if p.len() >= 3 => {
                    let mv = u16::from_be_bytes([p[0], p[1]]);
                    let flags = p[2];
                    let charging = if flags & 0x80 != 0 {
                        match flags & 0x07 {
                            0 => Some(true),
                            1 | 2 => Some(false),
                            _ => None,
                        }
                    } else {
                        Some(false)
                    };
                    let pct = hidpp_voltage_percent(mv);
                    if pct.is_some() || charging.is_some() {
                        Some((pct, charging))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }

        // ---------- G435 LIGHTSPEED ----------

        fn g435_bridge(&self, op: &[u8; 2], body: &[u8]) -> Option<u8> {
            if self.output_len < 3 + body.len() || self.input_len < 2 {
                return None;
            }
            let mut report = vec![0u8; self.output_len];
            report[0] = 6;
            report[1] = op[0];
            report[2] = op[1];
            report[3..3 + body.len()].copy_from_slice(body);
            if !self.write_timeout(&report, 800) {
                return None;
            }
            let deadline = Instant::now() + Duration::from_millis(800);
            while Instant::now() < deadline {
                let left = deadline.saturating_duration_since(Instant::now());
                let wait = (left.as_millis() as u32).clamp(1, 100);
                let mut buf = vec![0u8; self.input_len];
                if let Some(n) = self.read_timeout(&mut buf, wait) {
                    if n >= 2 && buf[0] == 6 {
                        return Some(buf[1]);
                    }
                }
            }
            None
        }

        fn g435_query<T>(
            &self,
            seq: &mut u8,
            category: u8,
            len: u8,
            payload: &[u8],
            parse: &dyn Fn(&[u8]) -> Option<T>,
        ) -> Option<T> {
            let mut cmd = vec![0x50, 0x41, category, *seq, len];
            cmd.extend_from_slice(payload);
            *seq = (*seq % 127) + 1;
            let mut msg = (cmd.len() as u16).to_le_bytes().to_vec();
            msg.extend_from_slice(&cmd);
            self.g435_bridge(&[0x04, 0x03], &msg)?;
            let deadline = Instant::now() + Duration::from_millis(1500);
            while Instant::now() < deadline {
                let mut buf = vec![0u8; self.feature_len.max(64)];
                buf[0] = 6;
                if self.get_feature(&mut buf) {
                    if buf.len() > 1 && buf[1] != 0xff {
                        if let Some(v) = parse(&buf) {
                            return Some(v);
                        }
                        continue;
                    }
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            None
        }
    }

    #[allow(dead_code)]
    enum Reply {
        Data(Vec<u8>),
        Error(u8),
        None,
    }

    #[derive(Clone, Copy)]
    struct G435Cached {
        at: Instant,
        value: Option<(u8, u16)>,
    }

    static G435_CACHE: Mutex<Option<G435Cached>> = Mutex::new(None);
    /// Последние успешные показания устройств через HID++-приёмники:
    /// мыши/клавиатуры Logitech засыпают и перестают отвечать на опрос,
    /// поэтому держим последнее известное значение, пока приёмник подключён.
    static HIDPP_CACHE: Mutex<Vec<BatteryDevice>> = Mutex::new(Vec::new());

    fn open_hid(path: &str) -> Option<HidHandle> {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0),
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(FILE_FLAG_OVERLAPPED.0 | FILE_ATTRIBUTE_NORMAL.0),
                None,
            )
        }
        .ok()?;
        // Владелец хендла — структура dev: при любом раннем выходе ниже
        // Drop корректно закроет её, а при успехе хендл остаётся живым.
        let mut dev = HidHandle {
            handle,
            vid: 0,
            pid: 0,
            usage_page: 0,
            usage: 0,
            input_len: 0,
            output_len: 0,
            feature_len: 0,
        };
        let mut attrs = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            VendorID: 0,
            ProductID: 0,
            VersionNumber: 0,
        };
        if !unsafe { HidD_GetAttributes(dev.handle, &mut attrs) } {
            return None;
        }
        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        if !unsafe { HidD_GetPreparsedData(dev.handle, &mut preparsed) } {
            return None;
        }
        let mut caps = HIDP_CAPS::default();
        let status = unsafe { HidP_GetCaps(preparsed, &mut caps) };
        let _ = unsafe { HidD_FreePreparsedData(preparsed) };
        if status != HIDP_STATUS_SUCCESS {
            return None;
        }
        dev.vid = attrs.VendorID;
        dev.pid = attrs.ProductID;
        dev.usage_page = caps.UsagePage;
        dev.usage = caps.Usage;
        dev.input_len = caps.InputReportByteLength as usize;
        dev.output_len = caps.OutputReportByteLength as usize;
        dev.feature_len = caps.FeatureReportByteLength as usize;
        Some(dev)
    }

    fn hid_paths() -> Vec<String> {
        let mut out = Vec::new();
        unsafe {
            let guid = HidD_GetHidGuid();
            let flags = SETUP_DI_GET_CLASS_DEVS_FLAGS(DIGCF_PRESENT.0 | DIGCF_DEVICEINTERFACE.0);
            let Ok(hdev) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, flags) else {
                return out;
            };
            let mut idx = 0u32;
            loop {
                let mut did = SP_DEVICE_INTERFACE_DATA {
                    cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                    InterfaceClassGuid: windows::core::GUID::zeroed(),
                    Flags: 0,
                    Reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(hdev, None, &guid, idx, &mut did).is_err() {
                    break;
                }
                idx += 1;
                let mut required = 0u32;
                let _ = SetupDiGetDeviceInterfaceDetailW(
                    hdev,
                    &did,
                    None,
                    0,
                    Some(&mut required),
                    None,
                );
                if required == 0 {
                    continue;
                }
                let mut buf = vec![0u32; (required as usize + 3) / 4];
                let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize =
                    std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(
                    hdev,
                    &did,
                    Some(detail),
                    required,
                    None,
                    None,
                )
                .is_err()
                {
                    continue;
                }
                let base = buf.as_ptr() as *const u8;
                let path_ptr = base.add(4) as *const u16;
                let units = (buf.len() * 4).saturating_sub(4) / 2;
                let slice = std::slice::from_raw_parts(path_ptr, units);
                let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
                if let Ok(path) = String::from_utf16(&slice[..end]) {
                    if path.to_ascii_lowercase().contains("vid_046d") {
                        out.push(path);
                    }
                }
            }
            let _ = SetupDiDestroyDeviceInfoList(hdev);
        }
        out
    }

    fn hidpp_voltage_percent(mv: u16) -> Option<u8> {
        const VOLTAGES: [u16; 100] = [
            4186, 4156, 4143, 4133, 4122, 4113, 4103, 4094, 4086, 4075, 4067, 4059, 4051, 4043,
            4035, 4027, 4019, 4011, 4003, 3997, 3989, 3983, 3976, 3969, 3961, 3955, 3949, 3942,
            3935, 3929, 3922, 3916, 3909, 3902, 3896, 3890, 3883, 3877, 3870, 3865, 3859, 3853,
            3848, 3842, 3837, 3833, 3828, 3824, 3819, 3815, 3811, 3808, 3804, 3800, 3797, 3793,
            3790, 3787, 3784, 3781, 3778, 3775, 3772, 3770, 3767, 3764, 3762, 3759, 3757, 3754,
            3751, 3748, 3744, 3741, 3737, 3734, 3730, 3726, 3724, 3720, 3717, 3714, 3710, 3706,
            3702, 3697, 3693, 3688, 3683, 3677, 3671, 3666, 3662, 3658, 3654, 3646, 3633, 3612,
            3579, 3537,
        ];
        if mv == 0 {
            return None;
        }
        for (i, &v) in VOLTAGES.iter().enumerate() {
            if mv >= v {
                return Some((100 - i) as u8);
            }
        }
        Some(0)
    }

    fn g435_parse_battery_raw(buf: &[u8]) -> Option<u16> {
        buf.windows(7).find_map(|w| {
            (w[0] == 0x07
                && w[1] == 0x00
                && w[2] == 0x06
                && (w[3] & 0x80) != 0
                && w[4] == 0x00)
                .then_some(u16::from_le_bytes([w[5], w[6]]))
        })
    }

    fn g435_parse_remote(buf: &[u8], cmd: u8) -> Option<u8> {
        buf.windows(4)
            .find_map(|w| (w[0] == 0x02 && w[1] == 0x00 && w[2] == cmd).then_some(w[3]))
    }

    fn g435_percent(mv: u16) -> u8 {
        const CURVE: [(u16, u8); 16] = [
            (4200, 100),
            (4150, 95),
            (4100, 90),
            (4050, 85),
            (4000, 80),
            (3950, 75),
            (3900, 70),
            (3850, 62),
            (3800, 55),
            (3750, 45),
            (3700, 35),
            (3650, 25),
            (3600, 15),
            (3550, 10),
            (3500, 5),
            (3400, 0),
        ];
        if mv >= CURVE[0].0 {
            return 100;
        }
        for pair in CURVE.windows(2) {
            let (hi_mv, hi_pct) = pair[0];
            let (lo_mv, lo_pct) = pair[1];
            if mv >= lo_mv {
                let t = (mv - lo_mv) as f32 / (hi_mv - lo_mv) as f32;
                return (lo_pct as f32 + t * (hi_pct as f32 - lo_pct as f32)).round() as u8;
            }
        }
        0
    }

    fn g435_read(dev: &HidHandle) -> Option<(u8, u16)> {
        let _ack = dev.g435_bridge(&[0x01, 0x03], &[])?;
        struct ExitGuard<'a>(&'a HidHandle);
        impl Drop for ExitGuard<'_> {
            fn drop(&mut self) {
                let _ = self.0.g435_bridge(&[0x08, 0x03], &[]);
            }
        }
        let _guard = ExitGuard(dev);

        // Опустошаем очередь feature-отчётов перед началом сессии.
        for _ in 0..16 {
            let mut buf = vec![0u8; dev.feature_len.max(64)];
            buf[0] = 6;
            if !dev.get_feature(&mut buf) {
                break;
            }
            if buf.len() < 2 || buf[1] == 0xff {
                break;
            }
        }

        let mut seq = 1u8;
        let connected = dev.g435_query(&mut seq, 0x0e, 1, &[0xe3], &|b| {
            g435_parse_remote(b, 0xe3)
        });
        if connected == Some(0) {
            return None;
        }

        let raw = dev.g435_query(&mut seq, 0x06, 1, &[0x00, 0x31], &|b| {
            g435_parse_battery_raw(b)
        });
        let mv = if let Some(mv) = raw.filter(|mv| (2500..=4600).contains(mv)) {
            mv
        } else {
            let _ = dev.g435_query(&mut seq, 0x0e, 2, &[0xe1, 0x01], &|_| Some(1u8));
            dev.g435_query(&mut seq, 0x06, 1, &[0x00, 0x31], &|b| {
                g435_parse_battery_raw(b)
            })
            .filter(|mv| (2500..=4600).contains(mv))?
        };
        Some((g435_percent(mv), mv))
    }

    // ---------- G435 046d:0adf (64-байтные кадры с CRC-16) ----------

    fn crc16_xmodem(data: &[u8]) -> u16 {
        let mut crc: u16 = 0;
        for &byte in data {
            crc ^= (byte as u16) << 8;
            for _ in 0..8 {
                crc = if crc & 0x8000 != 0 {
                    (crc << 1) ^ 0x1021
                } else {
                    crc << 1
                };
            }
        }
        crc
    }

    fn adf_frame(cmd: u8, body: &[u8]) -> [u8; 64] {
        let mut frame = [0u8; 64];
        frame[0] = cmd;
        let len = body.len().min(60);
        frame[1] = len as u8;
        frame[4..4 + len].copy_from_slice(&body[..len]);
        let crc = crc16_xmodem(&frame);
        frame[2..4].copy_from_slice(&crc.to_le_bytes());
        frame
    }

    fn adf_transact(dev: &HidHandle, frame: &[u8; 64], wait_ms: u64) -> Vec<u8> {
        if dev.output_len < 64 {
            return Vec::new();
        }
        let mut out = vec![0u8; 65];
        out[1..65].copy_from_slice(frame);
        if !dev.write_timeout(&out, 500) {
            return Vec::new();
        }
        let deadline = Instant::now() + Duration::from_millis(wait_ms);
        let mut replies = Vec::new();
        while Instant::now() < deadline {
            let left = deadline.saturating_duration_since(Instant::now());
            let wait = (left.as_millis() as u32).clamp(1, 50);
            let mut buf = vec![0u8; dev.input_len.max(65)];
            if let Some(n) = dev.read_timeout(&mut buf, wait) {
                replies.extend_from_slice(&buf[..n]);
            }
        }
        replies
    }

    fn adf_pa(seq: &mut u8, category: u8, len: u8, payload: &[u8]) -> [u8; 64] {
        let mut body = vec![0x50u8, 0x41, category, *seq, len];
        body.extend_from_slice(payload);
        let frame = adf_frame(0x80, &body);
        *seq = (*seq % 127) + 1;
        frame
    }

    fn g435_adf_read(dev: &HidHandle) -> Option<u8> {
        const SESSION_INIT: [u8; 19] = [
            0x50, 0x41, 0x06, 0x01, 0x0d, 0x00, 0x25, 0x34, 0x12, 0x5a, 0x5a, 0x01, 0x00, 0x00,
            0x00, 0xf0, 0x00, 0x00, 0x00,
        ];
        let _ = adf_transact(dev, &adf_frame(0x84, &[0x01]), 50);
        let _ = adf_transact(dev, &adf_frame(0x85, &[0x01]), 50);
        let _ = adf_transact(dev, &adf_frame(0x80, &SESSION_INIT), 450);
        let mut seq = 2u8;
        let _ = adf_transact(dev, &adf_pa(&mut seq, 0x0e, 1, &[0xe0]), 120);
        let _ = adf_transact(dev, &adf_pa(&mut seq, 0x0e, 2, &[0xe1, 0x01]), 120);
        let _ = adf_transact(dev, &adf_pa(&mut seq, 0x0e, 1, &[0xe0]), 120);
        let replies = adf_transact(dev, &adf_pa(&mut seq, 0x06, 1, &[0x00, 0x31]), 250);
        let _ = adf_transact(dev, &adf_frame(0x85, &[0x02]), 50);
        let mv = g435_parse_battery_raw(&replies).filter(|mv| (2500..=4600).contains(mv))?;
        Some(g435_percent(mv))
    }

    fn scan_hidpp_receiver(dev: &HidHandle) -> Vec<BatteryDevice> {
        let mut out = Vec::new();
        for idx in 1u8..=6 {
            let (fi, feature) = match dev.root_get_feature(idx, 0x1004) {
                Ok(Some(fi)) => (fi, 0x1004u16),
                Ok(None) => match dev.root_get_feature(idx, 0x1000) {
                    Ok(Some(fi)) => (fi, 0x1000u16),
                    Ok(None) => match dev.root_get_feature(idx, 0x1001) {
                        Ok(Some(fi)) => (fi, 0x1001u16),
                        _ => continue,
                    },
                    Err(_) => continue,
                },
                Err(_) => continue,
            };
            let reading = match feature {
                0x1004 => dev.read_unified_battery(idx, fi),
                0x1000 => dev.read_level_status(idx, fi),
                _ => dev.read_voltage(idx, fi),
            };
            let Some((level, charging)) = reading else {
                continue;
            };
            if level.is_none() && charging.is_none() {
                continue;
            }
            let name = dev
                .hidpp_device_name(idx)
                .unwrap_or_else(|| format!("Logitech (устройство {idx})"));
            out.push(BatteryDevice {
                id: format!("hidpp:{:04x}:{:04x}:{}", dev.vid, dev.pid, idx),
                kind: super::super::battery::classify(&name),
                name,
                level,
                charging,
                source: "hidpp".into(),
            });
        }
        out
    }

    pub fn debug_impl(lines: &mut Vec<String>) {
        let paths = hid_paths();
        lines.push(format!("HID-путей Logitech найдено: {}", paths.len()));
        for path in paths {
            match open_hid(&path) {
                Some(dev) => {
                    lines.push(format!(
                        "OPEN pid={:04x} up={:04x} u={:04x} in={} out={} feat={} path={}",
                        dev.pid, dev.usage_page, dev.usage, dev.input_len, dev.output_len, dev.feature_len, path
                    ));
                    if dev.usage_page == 0xff00 && dev.usage == 0x0002 {
                        for idx in 1u8..=6 {
                            match dev.root_get_feature(idx, 0x1004) {
                                Ok(Some(fi)) => lines.push(format!("  idx {idx} 0x1004 fi={fi}")),
                                Ok(None) => lines.push(format!("  idx {idx} no feature 0x1004")),
                                Err(()) => lines.push(format!("  idx {idx} no reply")),
                            }
                        }
                    }
                }
                None => lines.push(format!("FAIL open {path}")),
            }
        }
    }

    pub fn scan_impl(force_g435: bool, out: &mut Vec<BatteryDevice>) {
        let mut g435_dev: Option<HidHandle> = None;
        let mut adf_dev: Option<HidHandle> = None;
        let mut receivers: Vec<HidHandle> = Vec::new();
        for path in hid_paths() {
            let Some(dev) = open_hid(&path) else {
                continue;
            };
            if dev.vid != VID_LOGITECH {
                continue;
            }
            if dev.pid == PID_G435_ACB
                && dev.usage_page == 0xffc0
                && dev.feature_len >= 64
                && dev.output_len >= 3
                && dev.input_len >= 2
            {
                if g435_dev.is_none() {
                    g435_dev = Some(dev);
                }
            } else if dev.pid == PID_G435_ADF
                && dev.usage_page == 0xff00
                && dev.usage == 0x0001
                && dev.output_len >= 64
                && dev.input_len >= 64
            {
                if adf_dev.is_none() {
                    adf_dev = Some(dev);
                }
            } else if dev.usage_page == 0xff00
                && dev.usage == 0x0002
                && dev.input_len >= 20
                && dev.output_len >= 20
            {
                receivers.push(dev);
            }
        }

        if receivers.is_empty() {
            if let Ok(mut guard) = HIDPP_CACHE.lock() {
                guard.clear();
            }
        } else {
            let mut found: Vec<BatteryDevice> = Vec::new();
            for rec in &receivers {
                found.extend(scan_hidpp_receiver(rec));
            }
            // Если устройство в слоте приёмника сейчас спит и не ответило,
            // показываем последнее успешное показание (пока приёмник на месте).
            if let Ok(mut guard) = HIDPP_CACHE.lock() {
                for old in guard.iter() {
                    if !found.iter().any(|d| d.id == old.id) {
                        found.push(old.clone());
                    }
                }
                *guard = found.clone();
            }
            out.extend(found);
        }

        if let Some(dev) = &g435_dev {
            let now = Instant::now();
            let cached = G435_CACHE
                .lock()
                .map(|g| *g)
                .unwrap_or_else(|e| *e.into_inner());
            let valid = !force_g435
                && cached
                    .map(|c| {
                        let ttl = if c.value.is_some() { 600 } else { 120 };
                        now.duration_since(c.at).as_secs() < ttl
                    })
                    .unwrap_or(false);
            let value = if valid {
                cached.and_then(|c| c.value)
            } else {
                let v = g435_read(dev);
                if let Ok(mut guard) = G435_CACHE.lock() {
                    *guard = Some(G435Cached { at: now, value: v });
                }
                v
            };
            if let Some((level, _mv)) = value {
                out.push(BatteryDevice {
                    id: "hid:g435:0acb".into(),
                    name: "Logitech G435 LIGHTSPEED".into(),
                    kind: "headphones".into(),
                    level: Some(level),
                    charging: None,
                    source: "g435".into(),
                });
            }
        } else if let Ok(mut guard) = G435_CACHE.lock() {
            *guard = None;
        }

        if let Some(dev) = &adf_dev {
            if let Some(level) = g435_adf_read(dev) {
                out.push(BatteryDevice {
                    id: "hid:g435:0adf".into(),
                    name: "Logitech G435 LIGHTSPEED".into(),
                    kind: "headphones".into(),
                    level: Some(level),
                    charging: None,
                    source: "g435".into(),
                });
            }
        }
    }
}
