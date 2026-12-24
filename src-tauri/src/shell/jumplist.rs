//! Jump List (панель задач Windows): задачи «Открыть DeskPilot» и «Палитра поиска».
//! Использует ICustomDestinationList + IShellLinkW; нужен явный AppUserModelID.

use windows::core::{GUID, Interface, IUnknown, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
    SetCurrentProcessExplicitAppUserModelID, ShellLink,
};

pub const APP_USER_MODEL_ID: &str = "Dev.DeskPilot.Desktop";

/// System.Title (PKEY_Title) — обязательное отображаемое имя задачи Jump List.
const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9),
    pid: 2,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Устанавливает явный AppUserModelID процесса (нужен для Jump List и toast).
pub fn set_app_user_model_id() {
    let w = wide(APP_USER_MODEL_ID);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(w.as_ptr()));
    }
}

/// Задачи Jump List: (название, описание, аргументы запуска).
fn tasks() -> [(&'static str, &'static str, &'static str); 2] {
    [
        ("Открыть DeskPilot", "Открыть главное окно DeskPilot", ""),
        (
            "Палитра поиска",
            "Открыть командную палитру",
            "--url deskpilot://",
        ),
    ]
}

/// Строит/обновляет Jump List для текущего пользователя. Возвращает true при успехе.
pub fn setup() -> bool {
    match setup_inner() {
        Ok(()) => true,
        Err(e) => {
            eprintln!("[jumplist] {e}");
            false
        }
    }
}

fn setup_inner() -> Result<(), String> {
    let Some(exe) = std::env::current_exe().ok() else {
        return Err("не удалось определить путь к exe".into());
    };
    let exe = exe.to_string_lossy().to_string();

    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> Result<(), String> {
            let cdl: ICustomDestinationList =
                CoCreateInstance(&DestinationList, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("CoCreateInstance(DestinationList): {e}"))?;

            let app_id = wide(APP_USER_MODEL_ID);
            cdl.SetAppID(PCWSTR(app_id.as_ptr()))
                .map_err(|e| format!("SetAppID: {e}"))?;

            let mut removed: u32 = 0;
            let _removed_list: IObjectArray = cdl
                .BeginList(&mut removed)
                .map_err(|e| format!("BeginList: {e}"))?;

            let col: IObjectCollection = CoCreateInstance(
                &EnumerableObjectCollection,
                None::<&IUnknown>,
                CLSCTX_INPROC_SERVER,
            )
            .map_err(|e| format!("CoCreateInstance(EnumerableObjectCollection): {e}"))?;

            let exe_w = wide(&exe);
            for (name, desc, args) in tasks() {
                let link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None::<&IUnknown>, CLSCTX_INPROC_SERVER)
                        .map_err(|e| format!("CoCreateInstance(ShellLink): {e}"))?;
                link.SetPath(PCWSTR(exe_w.as_ptr()))
                    .map_err(|e| format!("SetPath: {e}"))?;
                link.SetDescription(PCWSTR(wide(desc).as_ptr()))
                    .map_err(|e| format!("SetDescription: {e}"))?;
                link.SetIconLocation(PCWSTR(exe_w.as_ptr()), 0)
                    .map_err(|e| format!("SetIconLocation: {e}"))?;
                let _ = link.SetWorkingDirectory(PCWSTR(exe_w.as_ptr()));
                // Аргументы обязательны даже пустые (требование AddUserTasks).
                link.SetArguments(PCWSTR(wide(args).as_ptr()))
                    .map_err(|e| format!("SetArguments: {e}"))?;

                // Отображаемое имя задачи — через PKEY_Title (System.Title).
                let store: IPropertyStore = link
                    .cast()
                    .map_err(|e| format!("cast(IPropertyStore): {e}"))?;
                let title = PROPVARIANT::from(name);
                store
                    .SetValue(&PKEY_TITLE, &title)
                    .map_err(|e| format!("SetValue(PKEY_Title): {e}"))?;
                store
                    .Commit()
                    .map_err(|e| format!("IPropertyStore::Commit: {e}"))?;

                col.AddObject(&link)
                    .map_err(|e| format!("AddObject: {e}"))?;
            }

            let arr: IObjectArray = col.cast().map_err(|e| format!("cast(IObjectArray): {e}"))?;
            cdl.AddUserTasks(&arr)
                .map_err(|e| format!("AddUserTasks: {e}"))?;
            cdl.CommitList().map_err(|e| format!("CommitList: {e}"))?;
            Ok(())
        })();

        if init.is_ok() {
            CoUninitialize();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn jump_list_setup_roundtrip() {
        // Требует панель задач/пользовательскую сессию; запускается вручную:
        // cargo test -p deskpilot jump_list_setup_roundtrip -- --ignored --nocapture
        set_app_user_model_id();
        assert!(setup(), "не удалось построить Jump List");
    }
}
