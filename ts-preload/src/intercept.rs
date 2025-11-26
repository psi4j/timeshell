//! dlsym wrappers for accessing real libc functions.
//!
//! Uses RTLD_NEXT to find the next symbol in the load order,
//! which will be the original libc implementation.

use libc::{c_int, clockid_t, time_t, timespec, timeval};
use std::sync::OnceLock;

type TimeFn = unsafe extern "C" fn(*mut time_t) -> time_t;
type GettimeofdayFn = unsafe extern "C" fn(*mut timeval, *mut libc::c_void) -> c_int;
type ClockGettimeFn = unsafe extern "C" fn(clockid_t, *mut timespec) -> c_int;

static REAL_TIME: OnceLock<TimeFn> = OnceLock::new();
static REAL_GETTIMEOFDAY: OnceLock<GettimeofdayFn> = OnceLock::new();
static REAL_CLOCK_GETTIME: OnceLock<ClockGettimeFn> = OnceLock::new();

/// Get the real `time()` function from libc.
pub fn real_time() -> TimeFn {
    *REAL_TIME.get_or_init(|| unsafe { resolve_symbol(b"time\0") })
}

/// Get the real `gettimeofday()` function from libc.
pub fn real_gettimeofday() -> GettimeofdayFn {
    *REAL_GETTIMEOFDAY.get_or_init(|| unsafe { resolve_symbol(b"gettimeofday\0") })
}

/// Get the real `clock_gettime()` function from libc.
pub fn real_clock_gettime() -> ClockGettimeFn {
    *REAL_CLOCK_GETTIME.get_or_init(|| unsafe { resolve_symbol(b"clock_gettime\0") })
}

/// Resolve a symbol using dlsym with RTLD_NEXT.
///
/// # Safety
/// The symbol name must be a valid null-terminated C string.
/// The returned function pointer must match the expected signature.
///
/// # Panics
/// Panics if the symbol cannot be found (should never happen for libc symbols).
unsafe fn resolve_symbol<T>(name: &[u8]) -> T {
    let ptr = unsafe { libc::dlsym(libc::RTLD_NEXT, name.as_ptr() as *const libc::c_char) };
    if ptr.is_null() {
        let name_str = std::str::from_utf8(&name[..name.len() - 1]).unwrap_or("unknown");
        panic!("timeshell: failed to resolve symbol '{}'", name_str);
    }
    unsafe { std::mem::transmute_copy(&ptr) }
}
