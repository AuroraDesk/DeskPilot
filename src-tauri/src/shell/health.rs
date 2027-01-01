//! Дашборд «Здоровье ПК»: загрузка процессора, память, диск, аптайм и
//! системная батарея. Всё читается напрямую через WinAPI — без PowerShell.

use serde_json::{json, Value};

#[cfg(windows)]
mod win {
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct FileTime {
        pub low: u32,
        pub high: u32,
    }
    impl FileTime {
        pub fn as_u64(self) -> u64 {
            ((self.high as u64) << 32) | (self.low as u64)
        }
    }

    #[repr(C)]
    pub struct MemoryStatusEx {
        pub dw_length: u32,
        pub dw_memory_load: u32,
        pub ull_total_phys: u64,
        pub ull_avail_phys: u64,
        pub ull_total_page_file: u64,
        pub ull_avail_page_file: u64,
        pub ull_total_virtual: u64,
        pub ull_avail_virtual: u64,
        pub ull_avail_extended_virtual: u64,
    }
    impl Default for MemoryStatusEx {
        fn default() -> Self {
            Self {
                dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
                dw_memory_load: 0,
                ull_total_phys: 0,
                ull_avail_phys: 0,
                ull_total_page_file: 0,
                ull_avail_page_file: 0,
                ull_total_virtual: 0,
                ull_avail_virtual: 0,
                ull_avail_extended_virtual: 0,
            }
        }
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct SystemPowerStatus {
        pub ac_line_status: u8,
        pub battery_flag: u8,
        pub battery_life_percent: u8,
        pub system_status_flag: u8,
        pub battery_life_time: u32,
        pub battery_full_life_time: u32,
        pub reserved1: u8,
        pub reserved2: u8,
        pub reserved3: u8,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        pub fn GetTickCount64() -> u64;
        pub fn GlobalMemoryStatusEx(buf: *mut MemoryStatusEx) -> i32;
        pub fn GetDiskFreeSpaceExW(
            dir: *const u16,
            free_avail: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
        pub fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }
}

#[cfg(windows)]
fn cpu_percent() -> f64 {
    use win::*;
    let (mut i1, mut k1, mut u1) = (FileTime::default(), FileTime::default(), FileTime::default());
    let (mut i2, mut k2, mut u2) = (FileTime::default(), FileTime::default(), FileTime::default());
    unsafe {
        if GetSystemTimes(&mut i1, &mut k1, &mut u1) == 0 {
            return 0.0;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(200));
    unsafe {
        if GetSystemTimes(&mut i2, &mut k2, &mut u2) == 0 {
            return 0.0;
        }
    }
    let idle = i2.as_u64().saturating_sub(i1.as_u64());
    let kernel = k2.as_u64().saturating_sub(k1.as_u64());
    let user = u2.as_u64().saturating_sub(u1.as_u64());
    // Время ядра уже включает простой — вычитаем его из общего времени.
    let total = kernel + user;
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(idle);
    (busy as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
}

#[cfg(windows)]
fn mem_stats() -> (u64, u64) {
    use win::*;
    let mut ms = MemoryStatusEx::default();
    unsafe {
        if GlobalMemoryStatusEx(&mut ms) == 0 {
            return (0, 0);
        }
    }
    (ms.ull_total_phys, ms.ull_avail_phys)
}

#[cfg(windows)]
fn disk_stats() -> (u64, u64) {
    use win::*;
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let mut root: Vec<u16> = drive.encode_utf16().collect();
    if !root.ends_with(&[b'\\' as u16]) {
        root.push(b'\\' as u16);
    }
    root.push(0);
    let (mut free_avail, mut total, mut total_free) = (0u64, 0u64, 0u64);
    unsafe {
        if GetDiskFreeSpaceExW(root.as_ptr(), &mut free_avail, &mut total, &mut total_free) == 0 {
            return (0, 0);
        }
    }
    (total, total_free)
}

#[cfg(windows)]
fn uptime_secs() -> u64 {
    (unsafe { win::GetTickCount64() }) / 1000
}

#[cfg(windows)]
fn battery_stats() -> Option<(u8, bool)> {
    use win::*;
    let mut st = SystemPowerStatus::default();
    unsafe {
        if GetSystemPowerStatus(&mut st) == 0 {
            return None;
        }
    }
    let no_battery = (st.battery_flag & 128) != 0;
    if no_battery || st.battery_life_percent > 100 {
        return None;
    }
    let charging = st.ac_line_status == 1 || (st.battery_flag & 8) != 0;
    Some((st.battery_life_percent.min(100), charging))
}

/// Показатели «Здоровья ПК» одним вызовом.
#[tauri::command]
pub fn cmd_health_dashboard() -> Value {
    #[cfg(windows)]
    {
        let cpu = cpu_percent();
        let (ram_total, ram_avail) = mem_stats();
        let ram_used = ram_total.saturating_sub(ram_avail);
        let ram_percent = if ram_total > 0 {
            (ram_used as f64 / ram_total as f64 * 100.0).round() as u32
        } else {
            0
        };
        let (disk_total, disk_free) = disk_stats();
        let disk_used = disk_total.saturating_sub(disk_free);
        let disk_percent = if disk_total > 0 {
            (disk_used as f64 / disk_total as f64 * 100.0).round() as u32
        } else {
            0
        };
        let uptime = uptime_secs();
        let battery = battery_stats();

        let mut score: i32 = 100;
        if ram_percent > 90 {
            score -= 25;
        } else if ram_percent > 80 {
            score -= 15;
        } else if ram_percent > 70 {
            score -= 8;
        }
        if disk_percent > 90 {
            score -= 25;
        } else if disk_percent > 80 {
            score -= 12;
        } else if disk_percent > 70 {
            score -= 5;
        }
        if cpu > 90.0 {
            score -= 15;
        } else if cpu > 75.0 {
            score -= 8;
        }
        if let Some((pct, charging)) = battery {
            if !charging && pct <= 10 {
                score -= 10;
            } else if !charging && pct <= 20 {
                score -= 5;
            }
        }
        let score = score.clamp(0, 100) as u32;
        let verdict = if score >= 85 {
            "Отлично"
        } else if score >= 65 {
            "Хорошо"
        } else if score >= 45 {
            "Стоит внимания"
        } else {
            "Требует внимания"
        };

        json!({
            "cpu_percent": (cpu * 10.0).round() / 10.0,
            "ram_total_mb": ram_total / (1024 * 1024),
            "ram_used_mb": ram_used / (1024 * 1024),
            "ram_percent": ram_percent,
            "disk_total_gb": (disk_total as f64 / 1_073_741_824.0 * 10.0).round() / 10.0,
            "disk_free_gb": (disk_free as f64 / 1_073_741_824.0 * 10.0).round() / 10.0,
            "disk_percent": disk_percent,
            "uptime_secs": uptime,
            "battery_percent": battery.map(|b| b.0),
            "battery_charging": battery.map(|b| b.1),
            "score": score,
            "verdict": verdict,
        })
    }
    #[cfg(not(windows))]
    {
        json!({ "score": 0, "verdict": "Недоступно" })
    }
}
