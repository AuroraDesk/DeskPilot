//! COM shell extension DeskPilot: пункт «Отправить в DeskPilot» в контекстном меню.
//!
//! Реализует `IExplorerCommand` (Windows 11) и экспортирует `DllGetClassObject`
//! и `DllCanUnloadNow`. Регистрируется в HKCU основным приложением
//! (без прав администратора).

#![cfg(windows)]

use std::ffi::c_void;
use std::process::Command;

use windows::core::{implement, Interface, Ref, Result, BOOL, GUID, HRESULT, IUnknown, PWSTR};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_NOTIMPL, E_POINTER,
};
use windows::Win32::System::Com::{
    CoTaskMemAlloc, IClassFactory, IClassFactory_Impl, IBindCtx,
};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray,
    SIGDN_FILESYSPATH,
};

/// CLSID расширения — должен совпадать с константой в основном приложении.
pub const CLSID_DESKPILOT_COMMAND: GUID =
    GUID::from_u128(0x8f2e7c31_51a4_4b0d_9d3e_2b6a7c1f4e90);

const TITLE: &str = "Отправить в DeskPilot";
const TOOLTIP: &str = "Открыть DeskPilot для выбранных файлов";

/// Строка в памяти COM-задачи (освобождается оболочкой через CoTaskMemFree).
fn alloc_string(s: &str) -> PWSTR {
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let p = CoTaskMemAlloc(wide.len() * 2) as *mut u16;
        if p.is_null() {
            return PWSTR::null();
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
        PWSTR(p)
    }
}

/// Путь к deskpilot.exe из HKCU\Software\DeskPilot\ExePath (пишет интеграция).
fn deskpilot_exe() -> Option<String> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let key = hkcu.open_subkey("Software\\DeskPilot").ok()?;
    key.get_value::<String, _>("ExePath")
        .ok()
        .filter(|s| !s.is_empty())
}

fn selected_paths(items: &Ref<'_, IShellItemArray>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(arr) = items.as_ref() else {
        return out;
    };
    unsafe {
        let Ok(count) = arr.GetCount() else {
            return out;
        };
        for i in 0..count {
            let Ok(item) = arr.GetItemAt(i) else {
                continue;
            };
            let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
                continue;
            };
            if let Ok(s) = name.to_string() {
                if !s.is_empty() {
                    out.push(s);
                }
            }
        }
    }
    out
}

#[implement(IExplorerCommand)]
pub struct DeskPilotCommand;

impl IExplorerCommand_Impl for DeskPilotCommand_Impl {
    fn GetTitle(&self, _psxi: Ref<'_, IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_string(TITLE))
    }

    fn GetIcon(&self, _psxi: Ref<'_, IShellItemArray>) -> Result<PWSTR> {
        Ok(PWSTR::null())
    }

    fn GetToolTip(&self, _psxi: Ref<'_, IShellItemArray>) -> Result<PWSTR> {
        Ok(alloc_string(TOOLTIP))
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(CLSID_DESKPILOT_COMMAND)
    }

    fn GetState(&self, _psxi: Ref<'_, IShellItemArray>, _slow: BOOL) -> Result<u32> {
        Ok(0) // ECS_ENABLED
    }

    fn Invoke(&self, psxi: Ref<'_, IShellItemArray>, _pbc: Ref<'_, IBindCtx>) -> Result<()> {
        let paths = selected_paths(&psxi);
        if let Some(exe) = deskpilot_exe() {
            let mut cmd = Command::new(exe);
            cmd.arg("--url").arg("deskpilot://");
            for p in &paths {
                cmd.arg(p);
            }
            let _ = cmd.spawn();
        }
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(0) // ECF_DEFAULT
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IClassFactory)]
struct DeskPilotFactory;

impl IClassFactory_Impl for DeskPilotFactory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> Result<()> {
        unsafe {
            if !outer.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            let unknown: IUnknown = DeskPilotCommand.into();
            unknown.query(riid, ppv).ok()?;
            Ok(())
        }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

/// Точка входа COM: оболочка вызывает её после загрузки DLL.
#[no_mangle]
pub extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    unsafe {
        if rclsid.is_null() || riid.is_null() || ppv.is_null() {
            return E_POINTER;
        }
        if *rclsid != CLSID_DESKPILOT_COMMAND {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = DeskPilotFactory.into();
        factory.query(riid, ppv)
    }
}

/// Не выгружаем DLL, пока её держит проводник.
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    HRESULT(1) // S_FALSE
}
