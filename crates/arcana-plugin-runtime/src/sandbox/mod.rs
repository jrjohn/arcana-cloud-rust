//! The WebAssembly sandbox: what a plugin can and cannot do is decided here.
//!
//! - **No host access.** Modules with imports are refused, so there is no
//!   function a plugin could call to reach files, sockets, environment
//!   variables, clocks or randomness, and no way to grant one.
//! - **CPU.** Every call gets a fuel budget (instructions) and a wall-clock
//!   deadline. Fuel alone is not enough: one bulk-memory instruction costs one
//!   unit however many bytes it moves.
//! - **Memory.** Linear memory, table size and native stack are capped.
//! - **Isolation.** Every call runs in a fresh store, so nothing leaks from one
//!   request to the next.

use arcana_core::{ArcanaError, ArcanaResult};
use arcana_plugin_api::abi;
use std::time::Duration;
use wasmtime::{
    Config, Engine, Instance, Memory, Module, Store, StoreLimits, StoreLimitsBuilder, Trap,
};

/// Largest module file that is compiled. Compilation is not metered.
pub const MAX_MODULE_BYTES: usize = 16 * 1024 * 1024;
/// Largest request or reply crossing the sandbox boundary.
pub const MAX_PAYLOAD_BYTES: usize = 1024 * 1024;

const MAX_TABLE_ELEMENTS: usize = 10_000;
const MAX_STACK_BYTES: usize = 512 * 1024;
const EPOCH_TICK: Duration = Duration::from_millis(20);

/// Resource limits applied to every plugin call.
#[derive(Debug, Clone, Copy)]
pub struct SandboxLimits {
    /// Fuel per call; one unit is roughly one WebAssembly instruction.
    pub fuel: u64,
    /// Wall-clock limit per call.
    pub timeout: Duration,
    /// Linear memory cap in bytes.
    pub max_memory_bytes: usize,
}

/// Compiles modules and runs them under [`SandboxLimits`].
///
/// All methods block; call them from a blocking thread.
pub struct Sandbox {
    engine: Engine,
    limits: SandboxLimits,
}

/// Why a call into a plugin did not produce a result.
type GuestError = String;

impl Sandbox {
    /// Creates the engine and starts the clock that enforces time limits.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if Wasmtime does not support this
    /// host or the clock thread cannot be started.
    pub fn new(limits: SandboxLimits) -> ArcanaResult<Self> {
        let mut config = Config::new();
        config
            .consume_fuel(true)
            .epoch_interruption(true)
            .max_wasm_stack(MAX_STACK_BYTES)
            .wasm_multi_memory(false)
            .wasm_memory64(false);
        let engine = Engine::new(&config)
            .map_err(|e| ArcanaError::Configuration(format!("plugin engine: {e}")))?;

        // Ends by itself once the sandbox and its modules are dropped.
        let clock = engine.weak();
        std::thread::Builder::new()
            .name("plugin-clock".to_string())
            .spawn(move || {
                while let Some(engine) = clock.upgrade() {
                    engine.increment_epoch();
                    drop(engine);
                    std::thread::sleep(EPOCH_TICK);
                }
            })
            .map_err(|e| ArcanaError::Configuration(format!("plugin clock thread: {e}")))?;

        Ok(Self { engine, limits })
    }

    /// Compiles a binary module, refusing one that wants anything from the host.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginLoading`] if the module is too large, is not
    /// a valid WebAssembly binary, or declares imports.
    pub fn compile(&self, bytes: &[u8]) -> ArcanaResult<Module> {
        if bytes.len() > MAX_MODULE_BYTES {
            return Err(ArcanaError::PluginLoading(format!(
                "module is {} bytes, the limit is {MAX_MODULE_BYTES}",
                bytes.len()
            )));
        }
        let module = Module::from_binary(&self.engine, bytes)
            .map_err(|e| ArcanaError::PluginLoading(format!("not a valid WebAssembly module: {e}")))?;
        if let Some(import) = module.imports().next() {
            return Err(ArcanaError::PluginLoading(format!(
                "module imports `{}.{}`, but plugins get no host functions",
                import.module(),
                import.name()
            )));
        }
        Ok(module)
    }

    /// Instantiates the module once, checks the types of the ABI exports it
    /// has, and returns the bytes of its descriptor.
    ///
    /// # Errors
    ///
    /// Returns a description of what is missing, mistyped or went wrong.
    pub fn read_descriptor(&self, module: &Module) -> Result<Vec<u8>, GuestError> {
        let mut guest = self.instantiate(module)?;
        for hook in [abi::ON_ENABLE, abi::ON_DISABLE] {
            if module.get_export(hook).is_some() {
                guest.check::<(), i32>(hook)?;
            }
        }
        if module.get_export(abi::SERVICE_INVOKE).is_some() {
            guest.check::<(i32, i32), i64>(abi::SERVICE_INVOKE)?;
            guest.check::<i32, i32>(abi::ALLOC)?;
        }
        let ptr = guest.call::<(), i32>(abi::DESCRIPTOR_PTR, ())?;
        let len = guest.call::<(), i32>(abi::DESCRIPTOR_LEN, ())?;
        guest.read(ptr.cast_unsigned(), len.cast_unsigned())
    }

    /// Runs an optional lifecycle hook.
    ///
    /// # Errors
    ///
    /// Returns a description if the hook traps, exceeds a limit or returns a
    /// non-zero status.
    pub fn run_hook(&self, module: &Module, hook: &str) -> Result<(), GuestError> {
        if module.get_export(hook).is_none() {
            return Ok(());
        }
        match self.instantiate(module)?.call::<(), i32>(hook, ())? {
            0 => Ok(()),
            status => Err(format!("`{hook}` returned status {status}")),
        }
    }

    /// Passes `request` to the service extension and returns its raw reply.
    ///
    /// # Errors
    ///
    /// Returns a description if the plugin traps, exceeds a limit, or hands
    /// back addresses outside its own memory.
    pub fn exchange(&self, module: &Module, request: &[u8]) -> Result<Vec<u8>, GuestError> {
        let len = i32::try_from(request.len()).map_err(|_| "request too large".to_string())?;
        let mut guest = self.instantiate(module)?;
        let ptr = guest.call::<i32, i32>(abi::ALLOC, len)?;
        guest.write(ptr.cast_unsigned(), request)?;
        let packed = guest
            .call::<(i32, i32), i64>(abi::SERVICE_INVOKE, (ptr, len))?
            .cast_unsigned();
        let [p0, p1, p2, p3, l0, l1, l2, l3] = packed.to_be_bytes();
        guest.read(
            u32::from_be_bytes([p0, p1, p2, p3]),
            u32::from_be_bytes([l0, l1, l2, l3]),
        )
    }

    /// A fresh instance; the limits cover its start function as well.
    fn instantiate(&self, module: &Module) -> Result<Guest, GuestError> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(self.limits.max_memory_bytes)
            .table_elements(MAX_TABLE_ELEMENTS)
            .instances(1)
            .memories(1)
            .tables(4)
            .build();
        let mut store = Store::new(&self.engine, limits);
        store.limiter(|limits| limits);
        store.set_fuel(self.limits.fuel).map_err(|e| describe(&e))?;
        let ticks = self.limits.timeout.as_millis().div_ceil(EPOCH_TICK.as_millis());
        store.set_epoch_deadline(u64::try_from(ticks).unwrap_or(u64::MAX / 2).saturating_add(1));
        let instance = Instance::new(&mut store, module, &[]).map_err(|e| describe(&e))?;
        let memory = instance
            .get_memory(&mut store, abi::MEMORY)
            .ok_or_else(|| format!("module does not export `{}`", abi::MEMORY))?;
        Ok(Guest { store, instance, memory })
    }
}

/// One instance of a plugin, used for a single operation.
struct Guest {
    store: Store<StoreLimits>,
    instance: Instance,
    memory: Memory,
}

impl Guest {
    fn check<P: wasmtime::WasmParams, R: wasmtime::WasmResults>(&mut self, export: &str) -> Result<(), GuestError> {
        self.instance
            .get_typed_func::<P, R>(&mut self.store, export)
            .map(|_| ())
            .map_err(|e| format!("export `{export}`: {e}"))
    }

    fn call<P: wasmtime::WasmParams, R: wasmtime::WasmResults>(
        &mut self,
        export: &str,
        params: P,
    ) -> Result<R, GuestError> {
        self.instance
            .get_typed_func::<P, R>(&mut self.store, export)
            .and_then(|f| f.call(&mut self.store, params))
            .map_err(|e| format!("export `{export}`: {}", describe(&e)))
    }

    /// Copies `len` bytes out. Both numbers come from the plugin.
    fn read(&self, ptr: u32, len: u32) -> Result<Vec<u8>, GuestError> {
        let (ptr, len) = (ptr as usize, len as usize);
        if len > MAX_PAYLOAD_BYTES {
            return Err(format!("plugin returned {len} bytes, the limit is {MAX_PAYLOAD_BYTES}"));
        }
        self.memory
            .data(&self.store)
            .get(ptr..ptr.saturating_add(len))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| "plugin returned an address outside its memory".to_string())
    }

    fn write(&mut self, ptr: u32, bytes: &[u8]) -> Result<(), GuestError> {
        self.memory
            .write(&mut self.store, ptr as usize, bytes)
            .map_err(|_| format!("`{}` returned an address outside plugin memory", abi::ALLOC))
    }
}

fn describe(error: &wasmtime::Error) -> GuestError {
    match error.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => "CPU budget exhausted".to_string(),
        Some(Trap::Interrupt) => "time limit exceeded".to_string(),
        Some(trap) => format!("trapped: {trap}"),
        None => error.to_string(),
    }
}
