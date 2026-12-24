;; Пример WASM-плагина DeskPilot.
;; На событие (file_found / rule_fired) читает путь из события, запрашивает
;; метаданные файла через host-API и пишет их в лог. Никакого доступа к ФС/сети
;; у плагина нет — только функции импорта "deskpilot".
(module
  (import "deskpilot" "event_path" (func $event_path (param i32 i32) (result i32)))
  (import "deskpilot" "read_metadata" (func $read_metadata (param i32 i32 i32 i32) (result i32)))
  (import "deskpilot" "log" (func $log (param i32 i32)))

  (memory (export "memory") 1)

  (func (export "on_event") (result i32)
    (local $n i32)

    ;; путь из события -> буфер 1024, вместимость 512
    (local.set $n (call $event_path (i32.const 1024) (i32.const 512)))
    (if (i32.lt_s (local.get $n) (i32.const 0))
      (then (return (i32.const -1))))

    ;; метаданные -> буфер 2048, вместимость 4096
    (local.set $n (call $read_metadata
      (i32.const 1024) (local.get $n)
      (i32.const 2048) (i32.const 4096)))
    (if (i32.lt_s (local.get $n) (i32.const 0))
      (then (return (i32.const -2))))

    ;; лог метаданных
    (call $log (i32.const 2048) (local.get $n))
    (i32.const 0)
  )
)
