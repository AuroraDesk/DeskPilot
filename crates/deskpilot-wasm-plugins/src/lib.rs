//! Песочница WASM-плагинов DeskPilot на wasmtime.
//!
//! Плагин — wasm-модуль **без WASI**: нет доступа к файловой системе и сети.
//! Всё, что доступно плагину — host-функции модуля импорта `deskpilot`:
//!
//! | Импорт | Назначение |
//! |---|---|
//! | `event_kind(ptr, cap) -> i32` | скопировать вид события (`file_found` / `rule_fired`) |
//! | `event_path(ptr, cap) -> i32` | скопировать путь из события |
//! | `event_destination(ptr, cap) -> i32` | скопировать путь назначения (если есть) |
//! | `event_rule(ptr, cap) -> i32` | скопировать имя правила (если есть) |
//! | `log(ptr, len)` | записать сообщение в лог хоста |
//! | `read_metadata(path_ptr, path_len, out_ptr, out_cap) -> i32` | JSON метаданных файла |
//! | `rename(src_ptr, src_len, dst_ptr, dst_len) -> i32` | переименовать (0 = успех) |
//! | `move(src_ptr, src_len, dst_ptr, dst_len) -> i32` | переместить (0 = успех) |
//!
//! Экспорт плагина: `memory` и `on_event() -> i32`.
//!
//! Лимиты на один запуск: линейная память (`Limits::memory_bytes`), топливо
//! инструкций (`Limits::fuel`) и время (`Limits::time`, через epoch-прерывание).

use std::path::Path;
use std::time::Duration;

use wasmtime::{
    Caller, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, Trap,
};

/// Максимальная длина строки, которую хост готов прочитать из памяти плагина.
const MAX_STRING_LEN: i32 = 64 * 1024;

/// Событие, доставляемое плагину в `on_event`.
#[derive(Clone, Debug)]
pub struct PluginEvent {
    /// `file_found` — файл найден; `rule_fired` — правило сработало.
    pub kind: String,
    pub path: String,
    pub destination: Option<String>,
    pub rule: Option<String>,
}

impl PluginEvent {
    /// Событие «файл найден».
    pub fn file_found(path: impl Into<String>) -> Self {
        Self {
            kind: "file_found".into(),
            path: path.into(),
            destination: None,
            rule: None,
        }
    }

    /// Событие «правило сработало».
    pub fn rule_fired(
        rule: impl Into<String>,
        path: impl Into<String>,
        destination: impl Into<String>,
    ) -> Self {
        Self {
            kind: "rule_fired".into(),
            path: path.into(),
            destination: Some(destination.into()),
            rule: Some(rule.into()),
        }
    }
}

/// Лимиты на один запуск плагина.
#[derive(Clone, Debug)]
pub struct Limits {
    /// Максимальный размер линейной памяти плагина в байтах.
    pub memory_bytes: usize,
    /// Бюджет инструкций (wasmtime fuel).
    pub fuel: u64,
    /// Предельное время выполнения.
    pub time: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_bytes: 16 * 1024 * 1024,
            fuel: 2_000_000,
            time: Duration::from_millis(250),
        }
    }
}

/// Ограниченный набор операций, доступных плагину.
/// В DeskPilot реализуется через `PathGuard` и реальную ФС; в тестах — мок.
pub trait PluginOps {
    fn log(&mut self, message: &str);
    /// Вернуть метаданные файла как JSON-строку.
    fn read_metadata(&mut self, path: &str) -> Result<String, String>;
    fn rename(&mut self, src: &str, dst: &str) -> Result<(), String>;
    fn move_item(&mut self, src: &str, dst: &str) -> Result<(), String>;
}

/// Ошибка загрузки/выполнения плагина.
#[derive(Debug)]
pub enum PluginError {
    /// Не удалось скомпилировать wasm-модуль.
    Compile(String),
    /// Не удалось создать экземпляр (например, плагин запросил недоступный импорт).
    Instantiate(String),
    /// Плагин упал во время выполнения.
    Trap(String),
    /// Исчерпан бюджет инструкций.
    FuelExhausted,
    /// Превышен лимит времени.
    Timeout,
    /// Нет обязательного экспорта (`on_event`).
    MissingExport(String),
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginError::Compile(e) => write!(f, "ошибка компиляции плагина: {e}"),
            PluginError::Instantiate(e) => write!(f, "ошибка загрузки плагина: {e}"),
            PluginError::Trap(e) => write!(f, "плагин аварийно завершился: {e}"),
            PluginError::FuelExhausted => write!(f, "плагин исчерпал лимит инструкций"),
            PluginError::Timeout => write!(f, "плагин превысил лимит времени"),
            PluginError::MissingExport(e) => write!(f, "нет обязательного экспорта: {e}"),
        }
    }
}

impl std::error::Error for PluginError {}

/// Состояние Store на время одного вызова `on_event`.
struct HostState<O: PluginOps> {
    ops: O,
    kind: String,
    path: String,
    destination: String,
    rule: String,
    limits: StoreLimits,
}

/// Скомпилированный WASM-плагин с лимитами.
pub struct WasmPlugin {
    engine: Engine,
    module: Module,
    limits: Limits,
}

impl WasmPlugin {
    /// Компилирует wasm-модуль и проверяет его.
    pub fn new(wasm: &[u8], limits: Limits) -> Result<Self, PluginError> {
        let mut config = Config::new();
        config.consume_fuel(true);
        config.epoch_interruption(true);

        let engine = Engine::new(&config).map_err(|e| PluginError::Compile(e.to_string()))?;
        let module =
            Module::new(&engine, wasm).map_err(|e| PluginError::Compile(e.to_string()))?;
        Ok(Self {
            engine,
            module,
            limits,
        })
    }

    /// Загружает плагин из .wasm/.wat файла.
    pub fn from_file(path: &Path, limits: Limits) -> Result<Self, PluginError> {
        let bytes = std::fs::read(path)
            .map_err(|e| PluginError::Compile(format!("{}: {e}", path.display())))?;
        Self::new(&bytes, limits)
    }

    /// Выполняет `on_event` для одного события.
    /// Возвращает код, который вернул плагин, и обратно `ops` (для проверки).
    pub fn run_event<O: PluginOps + 'static>(
        &self,
        event: &PluginEvent,
        ops: O,
    ) -> Result<(i32, O), PluginError> {
        let limits = &self.limits;

        let state = HostState {
            ops,
            kind: event.kind.clone(),
            path: event.path.clone(),
            destination: event.destination.clone().unwrap_or_default(),
            rule: event.rule.clone().unwrap_or_default(),
            limits: StoreLimitsBuilder::new()
                .memory_size(limits.memory_bytes)
                .build(),
        };

        let mut store = Store::new(&self.engine, state);
        store.limiter(|s| &mut s.limits);
        store
            .set_fuel(limits.fuel)
            .map_err(|e| PluginError::Instantiate(e.to_string()))?;
        store.set_epoch_deadline(1);

        // Таймер на время выполнения: по истечении срока увеличиваем epoch.
        let engine = self.engine.clone();
        let time = limits.time;
        std::thread::spawn(move || {
            std::thread::sleep(time);
            engine.increment_epoch();
        });

        let linker = build_linker(&self.engine)?;

        let instance = linker
            .instantiate(&mut store, &self.module)
            .map_err(|e| PluginError::Instantiate(e.to_string()))?;

        let func = instance
            .get_typed_func::<(), i32>(&mut store, "on_event")
            .map_err(|e| PluginError::MissingExport(format!("on_event: {e}")))?;

        match func.call(&mut store, ()) {
            Ok(code) => {
                let ops = store.into_data().ops;
                Ok((code, ops))
            }
            Err(e) => {
                if let Some(trap) = e.downcast_ref::<Trap>() {
                    match trap {
                        Trap::OutOfFuel => Err(PluginError::FuelExhausted),
                        Trap::Interrupt => Err(PluginError::Timeout),
                        other => Err(PluginError::Trap(other.to_string())),
                    }
                } else {
                    Err(PluginError::Trap(e.to_string()))
                }
            }
        }
    }
}

/// Удобная обёртка: скомпилировать и выполнить событие.
pub fn run_event<O: PluginOps + 'static>(
    wasm: &[u8],
    event: &PluginEvent,
    limits: &Limits,
    ops: O,
) -> Result<(i32, O), PluginError> {
    let plugin = WasmPlugin::new(wasm, limits.clone())?;
    plugin.run_event(event, ops)
}

/// Строит linker с единственным разрешённым модулем импорта `deskpilot`.
/// Любые другие импорты (WASI, env, ...) не найдут реализации и плагин не загрузится.
fn build_linker<O: PluginOps + 'static>(engine: &Engine) -> Result<Linker<HostState<O>>, PluginError> {
    let mut linker: Linker<HostState<O>> = Linker::new(engine);
    let map_err = |e: wasmtime::Error| PluginError::Instantiate(e.to_string());

    linker
        .func_wrap(
            "deskpilot",
            "event_kind",
            |mut caller: Caller<'_, HostState<O>>, ptr: i32, cap: i32| -> i32 {
                let v = caller.data().kind.clone();
                write_guest(&mut caller, ptr, cap, v.as_bytes())
            },
        )
        .map_err(map_err)?;

    linker
        .func_wrap(
            "deskpilot",
            "event_path",
            |mut caller: Caller<'_, HostState<O>>, ptr: i32, cap: i32| -> i32 {
                let v = caller.data().path.clone();
                write_guest(&mut caller, ptr, cap, v.as_bytes())
            },
        )
        .map_err(map_err)?;

    linker
        .func_wrap(
            "deskpilot",
            "event_destination",
            |mut caller: Caller<'_, HostState<O>>, ptr: i32, cap: i32| -> i32 {
                let v = caller.data().destination.clone();
                write_guest(&mut caller, ptr, cap, v.as_bytes())
            },
        )
        .map_err(map_err)?;

    linker
        .func_wrap(
            "deskpilot",
            "event_rule",
            |mut caller: Caller<'_, HostState<O>>, ptr: i32, cap: i32| -> i32 {
                let v = caller.data().rule.clone();
                write_guest(&mut caller, ptr, cap, v.as_bytes())
            },
        )
        .map_err(map_err)?;

    linker
        .func_wrap(
            "deskpilot",
            "log",
            |mut caller: Caller<'_, HostState<O>>, ptr: i32, len: i32| {
                if let Some(s) = read_guest(&mut caller, ptr, len) {
                    caller.data_mut().ops.log(&s);
                }
            },
        )
        .map_err(map_err)?;

    linker
        .func_wrap(
            "deskpilot",
            "read_metadata",
            |mut caller: Caller<'_, HostState<O>>,
             path_ptr: i32,
             path_len: i32,
             out_ptr: i32,
             out_cap: i32|
             -> i32 {
                let Some(path) = read_guest(&mut caller, path_ptr, path_len) else {
                    return -1;
                };
                match caller.data_mut().ops.read_metadata(&path) {
                    Ok(json) => write_guest(&mut caller, out_ptr, out_cap, json.as_bytes()),
                    Err(_) => -1,
                }
            },
        )
        .map_err(map_err)?;

    linker
        .func_wrap(
            "deskpilot",
            "rename",
            |mut caller: Caller<'_, HostState<O>>,
             src_ptr: i32,
             src_len: i32,
             dst_ptr: i32,
             dst_len: i32|
             -> i32 {
                let Some(src) = read_guest(&mut caller, src_ptr, src_len) else {
                    return -1;
                };
                let Some(dst) = read_guest(&mut caller, dst_ptr, dst_len) else {
                    return -1;
                };
                match caller.data_mut().ops.rename(&src, &dst) {
                    Ok(()) => 0,
                    Err(_) => -1,
                }
            },
        )
        .map_err(map_err)?;

    linker
        .func_wrap(
            "deskpilot",
            "move",
            |mut caller: Caller<'_, HostState<O>>,
             src_ptr: i32,
             src_len: i32,
             dst_ptr: i32,
             dst_len: i32|
             -> i32 {
                let Some(src) = read_guest(&mut caller, src_ptr, src_len) else {
                    return -1;
                };
                let Some(dst) = read_guest(&mut caller, dst_ptr, dst_len) else {
                    return -1;
                };
                match caller.data_mut().ops.move_item(&src, &dst) {
                    Ok(()) => 0,
                    Err(_) => -1,
                }
            },
        )
        .map_err(map_err)?;

    Ok(linker)
}

/// Читает строку из памяти плагина с проверкой границ.
fn read_guest<O: PluginOps>(
    caller: &mut Caller<'_, HostState<O>>,
    ptr: i32,
    len: i32,
) -> Option<String> {
    if ptr < 0 || len < 0 || len > MAX_STRING_LEN {
        return None;
    }
    let mem = caller.get_export("memory")?.into_memory()?;
    let start = ptr as usize;
    let end = start.checked_add(len as usize)?;
    let bytes = {
        let data = mem.data(&*caller);
        data.get(start..end)?.to_vec()
    };
    String::from_utf8(bytes).ok()
}

/// Пишет байты в память плагина с проверкой границ. Возвращает число записанных
/// байт или -1, если буфер слишком мал/вне памяти.
fn write_guest<O: PluginOps>(
    caller: &mut Caller<'_, HostState<O>>,
    ptr: i32,
    cap: i32,
    bytes: &[u8],
) -> i32 {
    if ptr < 0 || cap < 0 {
        return -1;
    }
    let Some(mem) = caller.get_export("memory").and_then(|e| e.into_memory()) else {
        return -1;
    };
    let start = ptr as usize;
    let cap = cap as usize;
    let Some(end) = start.checked_add(cap) else {
        return -1;
    };
    let data = mem.data_mut(&mut *caller);
    if start > data.len() {
        return -1;
    }
    let end = end.min(data.len());
    let slice = &mut data[start..end];
    if bytes.len() > slice.len() {
        return -1;
    }
    slice[..bytes.len()].copy_from_slice(bytes);
    bytes.len() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingOps {
        logs: Vec<String>,
        metadata_calls: Vec<String>,
        renames: Vec<(String, String)>,
        moves: Vec<(String, String)>,
        metadata: Option<String>,
        rename_ok: bool,
    }

    impl RecordingOps {
        fn new() -> Self {
            Self {
                metadata: Some("{\"name\":\"a.txt\",\"size\":1}".to_string()),
                rename_ok: true,
                ..Default::default()
            }
        }
    }

    impl PluginOps for RecordingOps {
        fn log(&mut self, message: &str) {
            self.logs.push(message.to_string());
        }
        fn read_metadata(&mut self, path: &str) -> Result<String, String> {
            self.metadata_calls.push(path.to_string());
            self.metadata
                .clone()
                .ok_or_else(|| "no metadata".to_string())
        }
        fn rename(&mut self, src: &str, dst: &str) -> Result<(), String> {
            self.renames.push((src.to_string(), dst.to_string()));
            if self.rename_ok {
                Ok(())
            } else {
                Err("denied".into())
            }
        }
        fn move_item(&mut self, src: &str, dst: &str) -> Result<(), String> {
            self.moves.push((src.to_string(), dst.to_string()));
            Ok(())
        }
    }

    /// Пример-плагин из examples/example_metadata.wat.
    const EXAMPLE_WAT: &str = include_str!("../examples/example_metadata.wat");

    fn compile(wat: &str) -> Result<WasmPlugin, PluginError> {
        WasmPlugin::new(wat.as_bytes(), Limits::default())
    }

    #[test]
    fn example_plugin_reads_metadata_and_logs() {
        let plugin = compile(EXAMPLE_WAT).expect("пример-плагин должен компилироваться");
        let event = PluginEvent::file_found("C:\\Users\\test\\note.txt");
        let (code, ops) = plugin
            .run_event(&event, RecordingOps::new())
            .expect("пример-плагин должен выполниться");

        assert_eq!(code, 0);
        assert_eq!(ops.metadata_calls, vec!["C:\\Users\\test\\note.txt".to_string()]);
        assert_eq!(ops.logs, vec!["{\"name\":\"a.txt\",\"size\":1}".to_string()]);
    }

    #[test]
    fn plugin_cannot_import_wasi_or_unknown_functions() {
        // Плагин пытается импортировать WASI fd_write (выход в ОС).
        let wasi = r#"
        (module
          (import "wasi_snapshot_preview1" "fd_write"
            (func $fd_write (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "on_event") (result i32)
            (call $fd_write (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0))))
        "#;
        let plugin = compile(wasi).expect("модуль компилируется, но не инстанцируется");
        let err = plugin
            .run_event(&PluginEvent::file_found("x"), RecordingOps::new())
            .expect_err("WASI-импорт не должен быть доступен");
        assert!(matches!(err, PluginError::Instantiate(_)), "got: {err}");

        // Плагин пытается вызвать произвольную host-функцию env::open.
        let env_open = r#"
        (module
          (import "env" "open" (func $open (param i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "on_event") (result i32)
            (call $open (i32.const 0) (i32.const 1))))
        "#;
        let plugin = compile(env_open).expect("модуль компилируется, но не инстанцируется");
        let err = plugin
            .run_event(&PluginEvent::file_found("x"), RecordingOps::new())
            .expect_err("неизвестный импорт не должен быть доступен");
        assert!(matches!(err, PluginError::Instantiate(_)), "got: {err}");
    }

    #[test]
    fn out_of_bounds_pointer_does_not_escape_api() {
        // Плагин передаёт указатели за пределы своей памяти (1 страница = 64 КБ).
        let wat = r#"
        (module
          (import "deskpilot" "rename"
            (func $rename (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (func (export "on_event") (result i32)
            (call $rename (i32.const 70000) (i32.const 10) (i32.const 70000) (i32.const 10))))
        "#;
        let plugin = compile(wat).unwrap();
        let (code, ops) = plugin
            .run_event(&PluginEvent::file_found("x"), RecordingOps::new())
            .expect("плагин не должен паниковать хост");
        assert_eq!(code, -1);
        assert!(ops.renames.is_empty());
    }

    #[test]
    fn rename_goes_through_host_api() {
        let wat = r#"
        (module
          (import "deskpilot" "rename"
            (func $rename (param i32 i32 i32 i32) (result i32)))
          (memory (export "memory") 1)
          (data (i32.const 0) "C:\\tmp\\a.txt")
          (data (i32.const 64) "C:\\tmp\\b.txt")
          (func (export "on_event") (result i32)
            (call $rename (i32.const 0) (i32.const 12) (i32.const 64) (i32.const 12))))
        "#;
        let plugin = compile(wat).unwrap();
        let event = PluginEvent::rule_fired("r", "C:\\tmp\\a.txt", "C:\\tmp\\b.txt");
        let (code, ops) = plugin
            .run_event(&event, RecordingOps::new())
            .expect("rename должен пройти через API");
        assert_eq!(code, 0);
        assert_eq!(
            ops.renames,
            vec![("C:\\tmp\\a.txt".to_string(), "C:\\tmp\\b.txt".to_string())]
        );
    }

    #[test]
    fn memory_limit_is_enforced() {
        // Пытаемся вырастить память сверх лимита в 1 МиБ (memory.grow вернёт -1).
        let wat = r#"
        (module
          (memory (export "memory") 1)
          (func (export "on_event") (result i32)
            (memory.grow (i32.const 100))))
        "#;
        let limits = Limits {
            memory_bytes: 1024 * 1024,
            ..Limits::default()
        };
        let plugin = WasmPlugin::new(wat.as_bytes(), limits).unwrap();
        let (code, _) = plugin
            .run_event(&PluginEvent::file_found("x"), RecordingOps::new())
            .unwrap();
        assert!(code < 0, "memory.grow должен быть отклонён лимитером, получено {code}");
    }

    #[test]
    fn fuel_limit_stops_infinite_loop() {
        let wat = r#"
        (module
          (memory (export "memory") 1)
          (func (export "on_event") (result i32)
            (loop $l (br $l))
            (i32.const 0)))
        "#;
        let limits = Limits {
            fuel: 10_000,
            ..Limits::default()
        };
        let plugin = WasmPlugin::new(wat.as_bytes(), limits).unwrap();
        let err = plugin
            .run_event(&PluginEvent::file_found("x"), RecordingOps::new())
            .expect_err("бесконечный цикл должен прерваться по fuel");
        assert!(matches!(err, PluginError::FuelExhausted), "got: {err}");
    }

    #[test]
    fn time_limit_stops_infinite_loop() {
        let wat = r#"
        (module
          (memory (export "memory") 1)
          (func (export "on_event") (result i32)
            (loop $l (br $l))
            (i32.const 0)))
        "#;
        let limits = Limits {
            fuel: u64::MAX / 2,
            time: Duration::from_millis(80),
            ..Limits::default()
        };
        let plugin = WasmPlugin::new(wat.as_bytes(), limits).unwrap();
        let started = std::time::Instant::now();
        let err = plugin
            .run_event(&PluginEvent::file_found("x"), RecordingOps::new())
            .expect_err("бесконечный цикл должен прерваться по времени");
        assert!(matches!(err, PluginError::Timeout), "got: {err}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
