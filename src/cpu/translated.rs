/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Unicorn 2.0 CPU backend for Android devices with native address conflicts.

use super::{Cpu, CpuContext, CpuError, CpuState};
use crate::mem::{GuestUSize, Mem, Ptr, VAddr};
use libc::{c_char, c_int, c_uint, c_void};
use std::cell::UnsafeCell;
use std::ffi::{CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::{path::Path, ptr};

// From the Unicorn 2.0 C headers.
const UC_ARCH_ARM: c_int = 1;
const UC_MODE_ARM: c_int = 0;
const UC_CPU_ARM_1176: c_int = 5;
const UC_CPU_ARM_CORTEX_A8: c_int = 15;
const UC_CTL_SET_CPU_MODEL: c_uint = 0x4400_0007;
const UC_ARM_REG_FPEXC: c_int = 4;
const UC_ARM_REG_CPSR: c_int = 3;
const UC_ARM_REG_FPSCR: c_int = 6;
const UC_ARM_REG_LR: c_int = 10;
const UC_ARM_REG_PC: c_int = 11;
const UC_ARM_REG_SP: c_int = 12;
const UC_HOOK_INTR: c_int = 1;
const UC_HOOK_CODE: c_int = 4;
const UC_PROT_ALL: c_uint = 7;
const UC_ARM_REG_D0: c_int = 14;
const UC_ARM_REG_R0: c_int = 66;
const UC_CTL_REMOVE_CACHE: c_uint = 0x4800_0009;

type Engine = *mut c_void;
type Stop = unsafe extern "C" fn(Engine) -> c_int;

struct Library(*mut c_void);

impl Library {
    fn open() -> Result<Self, String> {
        // Gingerbread's dladdr can return only the library basename, and
        // native dlopen needs the full path to libraries extracted from the APK.
        let directory = unsafe { sdl2_sys::SDL_getenv(c"TOUCHHLE_NATIVE_LIBRARY_DIR".as_ptr()) };
        if directory.is_null() {
            return Err("Android did not supply the native library directory".into());
        }
        let directory = unsafe { CStr::from_ptr(directory) };
        let directory = Path::new(std::ffi::OsStr::from_bytes(directory.to_bytes()));
        if !directory.is_absolute() {
            return Err("Android's native library directory is not an absolute path".into());
        }
        let path = directory.join("libunicorn.so");
        let path = CString::new(path.as_os_str().as_bytes()).unwrap();
        let handle = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if handle.is_null() {
            let error = unsafe { libc::dlerror() };
            let detail = if error.is_null() {
                path.to_string_lossy()
            } else {
                unsafe { CStr::from_ptr(error) }.to_string_lossy()
            };
            return Err(format!(
                "Translated CPU could not load Unicorn at {}: {detail}",
                path.to_string_lossy()
            ));
        }
        Ok(Self(handle))
    }

    fn symbol(&self, name: &CStr) -> Result<*mut c_void, String> {
        let addr = unsafe { libc::dlsym(self.0, name.as_ptr()) };
        if addr.is_null() {
            return Err(format!("Unicorn is missing {}", name.to_string_lossy()));
        }
        Ok(addr)
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        unsafe { libc::dlclose(self.0) };
    }
}

type Control = unsafe extern "C" fn(Engine, c_uint, ...) -> c_int;
type Registers = unsafe extern "C" fn(Engine, *mut c_int, *mut *mut c_void, c_int) -> c_int;
type Start = unsafe extern "C" fn(Engine, u64, u64, u64, usize) -> c_int;
type StrError = unsafe extern "C" fn(c_int) -> *const c_char;

struct Unicorn {
    engine: Engine,
    close: unsafe extern "C" fn(Engine) -> c_int,
}

impl Drop for Unicorn {
    fn drop(&mut self) {
        unsafe { (self.close)(self.engine) };
    }
}

struct Trace {
    stop: Stop,
    interrupt: Option<u32>,
    instructions: usize,
    last_address: u32,
}

extern "C" fn trace_code(_: Engine, address: u64, _: u32, data: *mut c_void) {
    let trace = unsafe { &mut *data.cast::<Trace>() };
    trace.instructions += 1;
    trace.last_address = address as u32;
}

extern "C" fn trace_interrupt(engine: Engine, interrupt: u32, data: *mut c_void) {
    let trace = unsafe { &mut *data.cast::<Trace>() };
    trace.interrupt = Some(interrupt);
    unsafe { (trace.stop)(engine) };
}

pub(super) struct TranslatedCpu {
    // Close the engine before releasing its hook data or unloading its code.
    unicorn: Unicorn,
    trace: Box<UnsafeCell<Trace>>,
    _library: Library,
    ctl: Control,
    read: Registers,
    write: Registers,
    start: Start,
    strerror: StrError,
    has_extended_vfp: bool,
}

impl TranslatedCpu {
    pub(super) fn new(mem: &mut Mem, needs_armv7: bool) -> Result<Self, String> {
        let library = Library::open()?;
        macro_rules! function {
            ($name:literal, $signature:ty) => {{
                let symbol = library.symbol($name)?;
                // The signature must match the corresponding Unicorn C declaration.
                unsafe { std::mem::transmute::<*mut c_void, $signature>(symbol) }
            }};
        }

        let version = function!(
            c"uc_version",
            unsafe extern "C" fn(*mut c_uint, *mut c_uint) -> c_uint
        );
        let (mut major, mut minor) = (0, 0);
        unsafe { version(&mut major, &mut minor) };
        if (major, minor) != (2, 0) {
            return Err(format!(
                "Translated CPU requires Unicorn 2.0, found {major}.{minor}"
            ));
        }

        let open = function!(
            c"uc_open",
            unsafe extern "C" fn(c_int, c_int, *mut Engine) -> c_int
        );
        let close = function!(c"uc_close", unsafe extern "C" fn(Engine) -> c_int);
        let strerror = function!(c"uc_strerror", StrError);
        let ctl = function!(c"uc_ctl", Control);
        let map = function!(
            c"uc_mem_map_ptr",
            unsafe extern "C" fn(Engine, u64, usize, c_uint, *mut c_void) -> c_int
        );
        let write_reg = function!(
            c"uc_reg_write",
            unsafe extern "C" fn(Engine, c_int, *const u32) -> c_int
        );
        let add_hook = function!(
            c"uc_hook_add",
            unsafe extern "C" fn(
                Engine,
                *mut usize,
                c_int,
                *const c_void,
                *mut c_void,
                u64,
                u64,
                ...
            ) -> c_int
        );
        let start = function!(c"uc_emu_start", Start);
        let stop = function!(c"uc_emu_stop", Stop);
        let read = function!(c"uc_reg_read_batch", Registers);
        let write = function!(c"uc_reg_write_batch", Registers);

        let check = |operation, code| {
            if code == 0 {
                Ok(())
            } else {
                let detail = unsafe { CStr::from_ptr(strerror(code)).to_string_lossy() };
                Err(format!("Unicorn {operation}: {detail}"))
            }
        };

        let trace = Box::new(UnsafeCell::new(Trace {
            stop,
            interrupt: None,
            instructions: 0,
            last_address: 0,
        }));
        let mut engine = ptr::null_mut();
        check("open", unsafe {
            open(UC_ARCH_ARM, UC_MODE_ARM, &mut engine)
        })?;
        let unicorn = Unicorn { engine, close };
        let (cpu_model, cpu_name) = if needs_armv7 {
            (UC_CPU_ARM_CORTEX_A8, "Cortex-A8")
        } else {
            (UC_CPU_ARM_1176, "ARM1176")
        };
        check("set CPU model", unsafe {
            ctl(engine, UC_CTL_SET_CPU_MODEL, cpu_model)
        })?;
        for (guest_base, host_base, size) in mem.translated_cpu_regions() {
            check("map guest memory", unsafe {
                map(engine, guest_base.into(), size, UC_PROT_ALL, host_base.cast())
            })?;
        }
        check("enable VFP", unsafe {
            write_reg(engine, UC_ARM_REG_FPEXC, &(1 << 30))
        })?;

        for (kind, callback) in [
            (UC_HOOK_CODE, trace_code as *const c_void),
            (UC_HOOK_INTR, trace_interrupt as *const c_void),
        ] {
            let mut hook = 0;
            check("install CPU hook", unsafe {
                add_hook(engine, &mut hook, kind, callback, trace.get().cast(), 1, 0)
            })?;
        }

        log!("Using Unicorn {cpu_name} CPU for translated guest memory");
        Ok(Self {
            unicorn,
            trace,
            _library: library,
            ctl,
            read,
            write,
            start,
            strerror,
            has_extended_vfp: needs_armv7,
        })
    }

    pub(super) fn invalidate_cache_range(&mut self, base: VAddr, size: GuestUSize) {
        if size == 0 {
            return;
        }
        let start = u64::from(base);
        let result = unsafe {
            (self.ctl)(
                self.unicorn.engine,
                UC_CTL_REMOVE_CACHE,
                start,
                start + u64::from(size),
            )
        };
        assert_eq!(
            result, 0,
            "could not invalidate Unicorn's translation cache"
        );
    }

    fn transfer_registers(&self, ctx: &mut CpuContext, read: bool) {
        // PC is restored by uc_emu_start, including its Thumb bit. A PC
        // write through uc_reg_write_batch would reset the Thumb state.
        let mut ids = [0; 50];
        ids[..2].copy_from_slice(&[UC_ARM_REG_CPSR, UC_ARM_REG_FPSCR]);
        for (i, id) in ids[2..15].iter_mut().enumerate() {
            *id = UC_ARM_REG_R0 + i as c_int;
        }
        ids[15..17].copy_from_slice(&[UC_ARM_REG_SP, UC_ARM_REG_LR]);
        let pc_index = if self.has_extended_vfp { 49 } else { 33 };
        for (i, id) in ids[17..pc_index].iter_mut().enumerate() {
            *id = UC_ARM_REG_D0 + i as c_int;
        }
        ids[pc_index] = UC_ARM_REG_PC;
        let mut values: [*mut c_void; 50] = [ptr::null_mut(); 50];
        values[0] = ptr::from_mut(&mut ctx.cpsr).cast();
        values[1] = ptr::from_mut(&mut ctx.fpscr).cast();
        for (value, reg) in values[2..17].iter_mut().zip(ctx.regs.iter_mut()) {
            *value = ptr::from_mut(reg).cast();
        }
        let vfp_regs = ctx.vfp.iter_mut().chain(ctx.vfp_upper.iter_mut());
        for (value, reg) in values[17..pc_index].iter_mut().zip(vfp_regs) {
            *value = ptr::from_mut(reg).cast();
        }
        values[pc_index] = ptr::from_mut(&mut ctx.regs[Cpu::PC]).cast();

        let (transfer, count) = if read {
            (self.read, pc_index + 1)
        } else {
            (self.write, pc_index)
        };
        let result = unsafe {
            transfer(
                self.unicorn.engine,
                ids.as_mut_ptr(),
                values.as_mut_ptr(),
                count as c_int,
            )
        };
        assert_eq!(result, 0, "could not transfer Unicorn registers");
    }

    pub(super) fn run_or_step(
        &mut self,
        ctx: &mut CpuContext,
        mem: &mut Mem,
        ticks: Option<&mut u64>,
    ) -> CpuState {
        // The native context starts with a zero CPSR. It only stores the
        // guest-visible status flags, so initialize the Unicorn CPU mode.
        ctx.cpsr = (ctx.cpsr & !0x1f) | Cpu::CPSR_USER_MODE;
        let thumb = ctx.cpsr & Cpu::CPSR_THUMB != 0;
        let begin = u64::from(ctx.regs[Cpu::PC] | u32::from(thumb));
        let count = ticks.as_deref().map_or(1, |n| usize::try_from(*n).unwrap());
        let trace = self.trace.get_mut();
        trace.interrupt = None;
        trace.instructions = 0;
        trace.last_address = begin as u32 & !1;
        self.transfer_registers(ctx, false);
        let result = unsafe { (self.start)(self.unicorn.engine, begin, 0, 0, count) };
        self.transfer_registers(ctx, true);

        let trace = self.trace.get_mut();
        if let Some(ticks) = ticks {
            *ticks = ticks.saturating_sub(trace.instructions as u64);
        }

        match (trace.interrupt, result) {
            (Some(2), 0) if ctx.cpsr & Cpu::CPSR_THUMB == 0 => {
                let word = mem.read(Ptr::<u32, false>::from_bits(trace.last_address));
                CpuState::Svc(word & 0x00ff_ffff)
            }
            (Some(7), _) => {
                ctx.regs[Cpu::PC] = trace.last_address + if thumb { 2 } else { 4 };
                CpuState::Error(CpuError::Breakpoint)
            }
            (None, 0) => CpuState::Normal,
            (None, 6..=8 | 12..=14 | 16..=18) => {
                let detail = unsafe { CStr::from_ptr((self.strerror)(result)) };
                log!(
                    "Unicorn memory fault at {:#x}: {}",
                    ctx.regs[Cpu::PC],
                    detail.to_string_lossy()
                );
                CpuState::Error(CpuError::MemoryError)
            }
            (interrupt, result) => {
                let detail = unsafe { CStr::from_ptr((self.strerror)(result)) };
                log!(
                    "Unicorn at {:#x}: interrupt {interrupt:?}, {}",
                    trace.last_address,
                    detail.to_string_lossy()
                );
                let size = if ctx.cpsr & Cpu::CPSR_THUMB != 0 {
                    2
                } else {
                    4
                };
                ctx.regs[Cpu::PC] = trace.last_address.wrapping_add(size);
                CpuState::Error(CpuError::UndefinedInstruction)
            }
        }
    }
}
