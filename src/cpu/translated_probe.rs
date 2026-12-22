/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Bounded Unicorn 2.0 smoke test for Android devices with native address conflicts.

use crate::{abi::GuestFunction, mem::Mem};
use libc::{c_char, c_int, c_uint, c_void};
use std::ffi::{CStr, CString};
use std::os::unix::ffi::OsStrExt;
use std::{path::Path, ptr};

// From the Unicorn 2.0 C headers.
const UC_ARCH_ARM: c_int = 1;
const UC_MODE_ARM: c_int = 0;
const UC_CPU_ARM_1176: c_int = 5;
const UC_CTL_SET_CPU_MODEL: c_uint = 0x4400_0007;
const UC_ARM_REG_FPEXC: c_int = 4;
const UC_ARM_REG_LR: c_int = 10;
const UC_ARM_REG_PC: c_int = 11;
const UC_ARM_REG_SP: c_int = 12;
const UC_HOOK_INTR: c_int = 1;
const UC_HOOK_CODE: c_int = 4;
const UC_PROT_ALL: c_uint = 7;
const INSTRUCTION_LIMIT: usize = 2048;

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
                "Translated CPU test could not load Unicorn at {}: {detail}",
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

struct Cpu {
    engine: Engine,
    close: unsafe extern "C" fn(Engine) -> c_int,
}

impl Drop for Cpu {
    fn drop(&mut self) {
        unsafe { (self.close)(self.engine) };
    }
}

struct Trace {
    stop: Stop,
    interrupt: Option<u32>,
    instructions: usize,
    last_address: u64,
}

extern "C" fn trace_code(_: Engine, address: u64, _: u32, data: *mut c_void) {
    let trace = unsafe { &mut *data.cast::<Trace>() };
    trace.instructions += 1;
    trace.last_address = address;
}

extern "C" fn trace_interrupt(engine: Engine, interrupt: u32, data: *mut c_void) {
    let trace = unsafe { &mut *data.cast::<Trace>() };
    trace.interrupt = Some(interrupt);
    unsafe { (trace.stop)(engine) };
}

pub(crate) fn run(
    mem: &mut Mem,
    entry: GuestFunction,
    sp: u32,
    lr: GuestFunction,
) -> Result<String, String> {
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
            "Translated CPU test requires Unicorn 2.0, found {major}.{minor}"
        ));
    }

    let open = function!(
        c"uc_open",
        unsafe extern "C" fn(c_int, c_int, *mut Engine) -> c_int
    );
    let close = function!(c"uc_close", unsafe extern "C" fn(Engine) -> c_int);
    let strerror = function!(c"uc_strerror", unsafe extern "C" fn(c_int) -> *const c_char);
    let ctl = function!(
        c"uc_ctl",
        unsafe extern "C" fn(Engine, c_uint, ...) -> c_int
    );
    let map = function!(
        c"uc_mem_map_ptr",
        unsafe extern "C" fn(Engine, u64, usize, c_uint, *mut c_void) -> c_int
    );
    let write = function!(
        c"uc_reg_write",
        unsafe extern "C" fn(Engine, c_int, *const u32) -> c_int
    );
    let read = function!(
        c"uc_reg_read",
        unsafe extern "C" fn(Engine, c_int, *mut u32) -> c_int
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
    let start = function!(
        c"uc_emu_start",
        unsafe extern "C" fn(Engine, u64, u64, u64, usize) -> c_int
    );
    let stop = function!(c"uc_emu_stop", Stop);

    let describe_error = |code| unsafe { CStr::from_ptr(strerror(code)).to_string_lossy() };
    let check = |operation, code| {
        if code == 0 {
            Ok(())
        } else {
            Err(format!("Unicorn {operation}: {}", describe_error(code)))
        }
    };

    let mut trace = Trace {
        stop,
        interrupt: None,
        instructions: 0,
        last_address: 0,
    };
    let (guest_base, bytes) = mem.translated_cpu_bytes();
    let mut engine = ptr::null_mut();
    check("open", unsafe {
        open(UC_ARCH_ARM, UC_MODE_ARM, &mut engine)
    })?;
    let _cpu = Cpu { engine, close };
    check("set ARM1176 model", unsafe {
        ctl(engine, UC_CTL_SET_CPU_MODEL, UC_CPU_ARM_1176)
    })?;
    check("map guest memory", unsafe {
        map(
            engine,
            guest_base.into(),
            bytes.len(),
            UC_PROT_ALL,
            bytes.as_mut_ptr().cast(),
        )
    })?;
    for (reg, value) in [
        (UC_ARM_REG_SP, sp),
        (UC_ARM_REG_LR, lr.addr_with_thumb_bit()),
        (UC_ARM_REG_FPEXC, 1 << 30),
    ] {
        check("write register", unsafe { write(engine, reg, &value) })?;
    }

    let data = ptr::from_mut(&mut trace).cast();
    for (kind, callback) in [
        (UC_HOOK_CODE, trace_code as *const c_void),
        (UC_HOOK_INTR, trace_interrupt as *const c_void),
    ] {
        let mut hook = 0;
        check("install trace hook", unsafe {
            add_hook(engine, &mut hook, kind, callback, data, 1, 0)
        })?;
    }

    let entry = entry.addr_with_thumb_bit();
    log!("Starting Unicorn translated CPU test at {entry:#x}");
    let result = unsafe { start(engine, entry.into(), 0, 0, INSTRUCTION_LIMIT) };
    let mut pc = 0;
    check("read PC", unsafe { read(engine, UC_ARM_REG_PC, &mut pc) })?;
    let reason = match trace.interrupt {
        Some(2) => "first guest SVC".to_string(),
        Some(code) => format!("guest interrupt {code}"),
        None if result != 0 => describe_error(result).into_owned(),
        None if trace.instructions == INSTRUCTION_LIMIT => "instruction limit".to_string(),
        None => "execution ended".to_string(),
    };
    let summary = format!(
        "Translated CPU test stopped at PC {pc:#x} after {} instruction hooks (last {:#x}): {reason}",
        trace.instructions, trace.last_address,
    );
    log!("{summary}");
    Ok(summary)
}
