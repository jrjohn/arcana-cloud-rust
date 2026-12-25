;; Example plugin: a service extension that answers with the request it got.
;;
;; Build:  wasm-tools parse plugins/examples/echo.wat -o plugins/echo.wasm
;; The host-side ABI is documented in crates/arcana-plugin-api/src/lib.rs (mod abi).
(module
  (memory (export "memory") 1)

  ;; Descriptor (JSON) at address 0.
  (data (i32.const 0) "{\"key\":\"echo\",\"name\":\"Echo\",\"version\":\"1.0.0\",\"description\":\"Returns what it is called with\",\"author\":\"Arcana Team\",\"min_platform_version\":\"1.0.0\"}")
  (func (export "arcana_descriptor_ptr") (result i32) (i32.const 0))
  (func (export "arcana_descriptor_len") (result i32) (i32.const 147))

  ;; Optional lifecycle hooks: 0 = success.
  (func (export "arcana_on_enable") (result i32) (i32.const 0))
  (func (export "arcana_on_disable") (result i32) (i32.const 0))

  ;; The reply {"ok":<request>} is built around the request: the prefix sits at
  ;; 1024, the host writes the request right behind it at 1030.
  (data (i32.const 1024) "{\"ok\":")

  ;; Room for `len` request bytes plus the closing brace; grows memory if needed.
  (func (export "arcana_alloc") (param $len i32) (result i32)
    (local $missing i32)
    (local.set $missing
      (i32.sub
        (i32.shr_u (i32.add (local.get $len) (i32.const 66566)) (i32.const 16))
        (memory.size)))
    (if (i32.gt_s (local.get $missing) (i32.const 0))
      (then
        (if (i32.eq (memory.grow (local.get $missing)) (i32.const -1))
          (then (unreachable)))))
    (i32.const 1030))

  ;; Returns the reply's address in the high and its length in the low 32 bits.
  (func (export "arcana_service_invoke") (param $ptr i32) (param $len i32) (result i64)
    (i32.store8 (i32.add (local.get $ptr) (local.get $len)) (i32.const 125))
    (i64.or
      (i64.shl (i64.const 1024) (i64.const 32))
      (i64.extend_i32_u (i32.add (local.get $len) (i32.const 7))))))
