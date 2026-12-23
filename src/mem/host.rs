/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Cross-platform memory management wrappers using the host's system calls.

/// Cross-platform memory allocation using the host's system calls.
/// Returns an address aligned to the guest's 4KB page boundaries.
///
/// - The function returns a raw pointer to allocated memory.
///   The caller is responsible for managing that memory.
/// - The returned pointer must be freed using the corresponding
///   [`free_memory`] call.
#[cfg(windows)]
pub(super) unsafe fn allocate_memory(size: usize) -> std::io::Result<*mut core::ffi::c_void> {
    use windows_sys::Win32::System::Memory::{
        VirtualAlloc, MEM_COMMIT, MEM_RESERVE, PAGE_READWRITE,
    };

    let ptr = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            size,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        )
    };

    if ptr.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    Ok(ptr)
}

#[cfg(all(unix, feature = "cpu-dynarmic"))]
pub(super) unsafe fn allocate_memory(size: usize) -> std::io::Result<*mut core::ffi::c_void> {
    use libc::{mmap, sysconf, MAP_ANONYMOUS, MAP_PRIVATE, PROT_READ, PROT_WRITE};

    const PAGE_SIZE: usize = crate::mem::PAGE_SIZE as usize;
    let host_page_size = unsafe { sysconf(libc::_SC_PAGESIZE) as usize };

    assert!(
        host_page_size >= PAGE_SIZE,
        "Hosts with smaller than 4KiB pages are not supported."
    );

    let ptr = unsafe {
        mmap(
            std::ptr::null_mut(),
            size,
            PROT_READ | PROT_WRITE,
            MAP_PRIVATE | MAP_ANONYMOUS,
            -1,
            0,
        )
    };

    if ptr == libc::MAP_FAILED {
        return Err(std::io::Error::last_os_error());
    }
    Ok(ptr)
}

/// Cross-platform memory free using the host's system calls.
///
/// # Safety
/// - The address and size should match parameters and result of the
///   [`allocate_memory`] call.
#[cfg(windows)]
pub(super) unsafe fn free_memory(
    address: *mut core::ffi::c_void,
    _size: usize,
) -> std::io::Result<()> {
    use windows_sys::Win32::System::Memory::{VirtualFree, MEM_RELEASE};

    let res = unsafe { VirtualFree(address, 0, MEM_RELEASE) };

    if res == 0 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}

#[cfg(unix)]
pub(super) unsafe fn free_memory(
    address: *mut core::ffi::c_void,
    size: usize,
) -> std::io::Result<()> {
    use libc::munmap;

    let res = unsafe { munmap(address, size) };

    if res == -1 {
        return Err(std::io::Error::last_os_error());
    }

    Ok(())
}

/// n72 fork, native CPU backend: reserve the guest arena at its fixed place
/// ([crate::cpu::ARENA_BASE]..[crate::cpu::ARENA_END], readable, writable
/// and executable, with no swap reservation) and return its base.
///
/// 0x1000 is only mappable with the N72 kernel's CONFIG_ARM_LOW_USER_MAPPINGS;
/// without it ARM Linux refuses anything below 0x2000, and then apps whose
/// code starts below 0x2000 cannot run.
#[cfg(feature = "cpu-native")]
pub(super) unsafe fn reserve_guest_arena() -> Result<(u32, Option<(u32, u32)>), String> {
    use crate::cpu::{ARENA_BASE, ARENA_BASE_FALLBACK, ARENA_END};
    use libc::{
        mmap, MAP_ANONYMOUS, MAP_FAILED, MAP_NORESERVE, MAP_PRIVATE,
        PROT_EXEC, PROT_READ, PROT_WRITE,
    };

    // Older Android kernels ignore this Linux flag. Check the returned
    // address below, since MAP_FIXED would destroy overlapping VMAs.
    const MAP_FIXED_NOREPLACE: libc::c_int = 0x100000;
    for base in [ARENA_BASE, ARENA_BASE_FALLBACK, 0x8000, 0x10000] {
        let ptr = unsafe {
            mmap(
                base as usize as *mut core::ffi::c_void,
                (ARENA_END - base) as usize,
                PROT_READ | PROT_WRITE | PROT_EXEC,
                MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED_NOREPLACE,
                -1,
                0,
            )
        };
        if ptr != MAP_FAILED && ptr as usize == base as usize {
            if base != ARENA_BASE {
                log!(
                    "Warning: guest memory starts at {:#x}, not {:#x} (kernel without \
                     CONFIG_ARM_LOW_USER_MAPPINGS). Checking low executable pages below {:#x}.",
                    base,
                    ARENA_BASE,
                    base
                );
            }
            return Ok((base, None));
        }
        if ptr != MAP_FAILED {
            // An old kernel that ignores MAP_FIXED_NOREPLACE put it elsewhere.
            unsafe { libc::munmap(ptr, (ARENA_END - base) as usize) };
        }
    }
    // Non-PIE Android app_process occupies 0x8000 and places its brk
    // heap inside the guest range. Leave room for brk growth. Treat maps
    // as a hint only and verify both mmap results even on old kernels.
    #[cfg(target_os = "android")]
    {
        let base = 0x10000;
        let high = crate::cpu::TEXT_OFFSET;
        let maps = std::fs::read_to_string("/proc/self/maps").map_err(|e| e.to_string())?;
        let low_end = maps.lines()
            .filter_map(|line| u32::from_str_radix(line.split_once('-')?.0, 16).ok())
            .filter(|&start| start >= base && start < high)
            .min().unwrap_or(high);
        let reserve = |start: u32, end: u32| {
            let size = (end - start) as usize;
            let ptr = unsafe {
                mmap(start as usize as *mut _, size, PROT_READ | PROT_WRITE | PROT_EXEC,
                     MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED_NOREPLACE, -1, 0)
            };
            if ptr == MAP_FAILED { return false; }
            if ptr as usize == start as usize { return true; }
            unsafe { libc::munmap(ptr, size); }
            false
        };
        if low_end > base && low_end < high && reserve(base, low_end) {
            if reserve(high, ARENA_END) {
                log!("Native guest memory excludes Android heap {low_end:#x}..{high:#x}");
                return Ok((base, Some((low_end, high))));
            }
            unsafe { libc::munmap(base as *mut _, (low_end-base) as usize); }
        }
        // Some early kernels place brk immediately after app_process.
        // The picker and guests linked above that region can still run.
        if reserve(high, ARENA_END) {
            log!("Low guest addresses occupied by Android, starting at {high:#x}");
            return Ok((high, None));
        }
        return Err("Android occupies the guest arena, including its upper region".into());
    }
    #[cfg(not(target_os = "android"))]
    Err(format!(
        "Could not reserve guest memory at {:#x}..{:#x}: {} (is the host linked above it?)",
        ARENA_BASE,
        ARENA_END,
        std::io::Error::last_os_error()
    ))
}

/// n72 fork, native CPU backend: make guest pages inaccessible (for the part
/// of __PAGEZERO that lies inside the arena).
#[cfg(feature = "cpu-native")]
pub(super) unsafe fn protect_none(base: crate::mem::VAddr, size: crate::mem::GuestUSize) {
    let res = unsafe { libc::mprotect(base as usize as *mut _, size as usize, libc::PROT_NONE) };
    assert!(
        res == 0,
        "mprotect failed: {}",
        std::io::Error::last_os_error()
    );
}

/// A guest arena backed by the Android kernel at an arbitrary host address.
/// The guest address is the offset into this mapping.
#[cfg(all(feature = "cpu-native", target_os = "android"))]
pub(super) struct TranslatedArena {
    base: std::ptr::NonNull<u8>,
    size: usize,
}

#[cfg(all(feature = "cpu-native", target_os = "android"))]
impl TranslatedArena {
    pub(super) fn new(size: usize) -> std::io::Result<Self> {
        let address = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE,
                -1,
                0,
            )
        };
        if address == libc::MAP_FAILED {
            return Err(std::io::Error::last_os_error());
        }
        let Some(base) = std::ptr::NonNull::new(address.cast()) else {
            unsafe { libc::munmap(address, size) };
            return Err(std::io::Error::other("guest backing mapped at null"));
        };
        Ok(Self { base, size })
    }

    pub(super) fn ptr(&self, addr: u32, count: u32) -> Option<*mut u8> {
        let offset = addr as usize;
        if offset >= self.size || count as usize > self.size - offset {
            return None;
        }
        Some(unsafe { self.base.as_ptr().add(offset) })
    }

    pub(super) fn size(&self) -> usize {
        self.size
    }

    pub(super) fn offset(&self, ptr: *const u8) -> Option<u32> {
        let offset = (ptr as usize).checked_sub(self.base.as_ptr() as usize)?;
        (offset < self.size).then_some(offset as u32)
    }
}

#[cfg(all(feature = "cpu-native", target_os = "android"))]
impl Drop for TranslatedArena {
    fn drop(&mut self) {
        unsafe { free_memory(self.base.as_ptr().cast(), self.size) }.unwrap();
    }
}
