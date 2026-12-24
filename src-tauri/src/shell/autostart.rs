//! Автозапуск через планировщик задач пользователя (Task Scheduler COM).
//! Запасной вариант — HKCU\Software\Microsoft\Windows\CurrentVersion\Run.

use serde::Serialize;
use winreg::enums::*;
use winreg::RegKey;

use windows::core::{Interface, BSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ILogonTrigger, ITaskService, TaskScheduler, TASK_ACTION_EXEC,
    TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TASK_TRIGGER_LOGON,
};
use windows::Win32::System::Variant::VARIANT;

const TASK_NAME: &str = "DeskPilot";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "DeskPilot";

#[derive(Serialize)]
pub struct AutoStartStatus {
    pub enabled: bool,
}

/// Командная строка автозапуска (с флагом --portable при необходимости).
pub fn build_command_line(is_portable: bool) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let exe = exe.to_string_lossy().to_string();
    if is_portable {
        Some(format!("\"{exe}\" --portable"))
    } else {
        Some(format!("\"{exe}\""))
    }
}

// ===================== Планировщик задач =====================

fn with_task_service<R>(f: impl FnOnce(&ITaskService) -> windows::core::Result<R>) -> Option<R> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        let result = (|| {
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None::<&windows::core::IUnknown>, CLSCTX_INPROC_SERVER)?;
            let v = VARIANT::default();
            service.Connect(&v, &v, &v, &v)?;
            f(&service)
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        result.ok()
    }
}

/// Есть ли задача автозапуска в планировщике.
pub fn task_is_enabled() -> bool {
    with_task_service(|svc| unsafe {
        let folder = svc.GetFolder(&BSTR::from("\\"))?;
        folder.GetTask(&BSTR::from(TASK_NAME)).map(|_| ())
    })
    .is_some()
}

/// Создаёт/удаляет задачу автозапуска при входе пользователя.
pub fn task_set_enabled(enabled: bool, is_portable: bool) -> bool {
    if !enabled {
        return with_task_service(|svc| unsafe {
            let folder = svc.GetFolder(&BSTR::from("\\"))?;
            // Нет задачи — тоже считаем выключенным.
            let _ = folder.DeleteTask(&BSTR::from(TASK_NAME), 0);
            Ok(())
        })
        .is_some();
    }

    let Some(exe) = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
    else {
        return false;
    };
    let args = if is_portable { "--portable" } else { "" };

    with_task_service(|svc| unsafe {
        let folder = svc.GetFolder(&BSTR::from("\\"))?;
        let def = svc.NewTask(0)?;

        let info = def.RegistrationInfo()?;
        let _ = info.SetAuthor(&BSTR::from("DeskPilot"));
        let _ = info.SetDescription(&BSTR::from("DeskPilot — автозапуск при входе пользователя"));

        let triggers = def.Triggers()?;
        let trig = triggers.Create(TASK_TRIGGER_LOGON)?;
        let logon: ILogonTrigger = trig.cast()?;
        if let Ok(user) = std::env::var("USERNAME") {
            if !user.is_empty() {
                let _ = logon.SetUserId(&BSTR::from(user));
            }
        }
        let _ = logon.SetDelay(&BSTR::from("PT10S"));

        let actions = def.Actions()?;
        let action = actions.Create(TASK_ACTION_EXEC)?;
        let exec: IExecAction = action.cast()?;
        exec.SetPath(&BSTR::from(exe.as_str()))?;
        if !args.is_empty() {
            let _ = exec.SetArguments(&BSTR::from(args));
        }

        let v = VARIANT::default();
        folder.RegisterTaskDefinition(
            &BSTR::from(TASK_NAME),
            &def,
            TASK_CREATE_OR_UPDATE.0,
            &v,
            &v,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &v,
        )?;
        Ok(())
    })
    .is_some()
}

// ===================== Реестр (запасной вариант) =====================

pub fn registry_is_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        Ok(k) => k.get_value::<String, _>(VALUE_NAME).is_ok(),
        Err(_) => false,
    }
}

pub fn registry_set_enabled(enabled: bool, is_portable: bool) -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let run_key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_WRITE | KEY_READ) {
        Ok(k) => k,
        Err(_) => hkcu.create_subkey(RUN_KEY).map(|(k, _)| k).unwrap_or(hkcu),
    };

    let result = if enabled {
        match build_command_line(is_portable) {
            Some(cmd) => run_key.set_value(VALUE_NAME, &cmd),
            None => return false,
        }
    } else {
        run_key.delete_value(VALUE_NAME)
    };

    result.is_ok()
}

// ===================== Общие команды =====================

/// Включён ли автозапуск (задача в планировщике или запись Run).
pub fn is_enabled() -> bool {
    task_is_enabled() || registry_is_enabled()
}

/// Включает/выключает автозапуск: сначала планировщик задач, иначе — реестр.
pub fn set_enabled(enabled: bool, is_portable: bool) -> bool {
    if enabled {
        if task_set_enabled(true, is_portable) {
            // Чистим старую запись Run, чтобы не было двух автозапусков.
            let _ = registry_set_enabled(false, is_portable);
            return true;
        }
        return registry_set_enabled(true, is_portable);
    }

    let _ = task_set_enabled(false, is_portable);
    let _ = registry_set_enabled(false, is_portable);
    !is_enabled()
}

#[tauri::command]
pub fn cmd_autostart_get() -> AutoStartStatus {
    AutoStartStatus {
        enabled: is_enabled(),
    }
}

#[tauri::command]
pub fn cmd_autostart_set(enabled: bool, is_portable: bool) -> AutoStartStatus {
    let ok = set_enabled(enabled, is_portable);
    AutoStartStatus {
        enabled: ok && is_enabled(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn task_scheduler_roundtrip() {
        // ������� ������� � ������������ ����� ������������; ����������� �������:
        // cargo test -p deskpilot task_scheduler_roundtrip -- --ignored --nocapture
        let _ = task_set_enabled(false, false);
        assert!(task_set_enabled(true, false), "�� ������� ������� ������");
        assert!(task_is_enabled(), "������ �� �������");
        assert!(task_set_enabled(false, false), "�� ������� ������� ������");
        assert!(!task_is_enabled(), "������ ��������");
    }
}
