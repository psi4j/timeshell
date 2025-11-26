//! LD_PRELOAD library for timeshell.
//!
//! This library intercepts time-related libc calls and returns fake times
//! based on the shared state configured by the timeshell CLI.
//!
//! # Intercepted Functions
//!
//! - `time()` - seconds since epoch
//! - `gettimeofday()` - microsecond precision
//! - `clock_gettime()` - nanosecond precision (only CLOCK_REALTIME variants)

mod intercept;
mod state;

use libc::{c_int, clockid_t, time_t, timespec, timeval};
use state::get_time_state;
use ts_common::{calculate_fake_time, TimeSpec};

/// Intercept `time()` - returns seconds since epoch.
///
/// # Safety
/// This function is called by libc and must maintain C ABI compatibility.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn time(tloc: *mut time_t) -> time_t {
    let real_time = intercept::real_time();
    let result = unsafe { real_time(tloc) };

    if let Some(state) = get_time_state() {
        let current_mono = get_current_monotonic();
        let fake = calculate_fake_time(&current_mono, &state);
        let fake_time = fake.tv_sec as time_t;

        if !tloc.is_null() {
            unsafe { *tloc = fake_time };
        }
        return fake_time;
    }

    result
}

/// Intercept `gettimeofday()` - returns time with microsecond precision.
///
/// # Safety
/// This function is called by libc and must maintain C ABI compatibility.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gettimeofday(tv: *mut timeval, tz: *mut libc::c_void) -> c_int {
    let real_gettimeofday = intercept::real_gettimeofday();
    let result = unsafe { real_gettimeofday(tv, tz) };

    if result == 0 && !tv.is_null() && let Some(state) = get_time_state() {
        let current_mono = get_current_monotonic();
        let fake = calculate_fake_time(&current_mono, &state);

        unsafe {
            (*tv).tv_sec = fake.tv_sec as libc::time_t;
            (*tv).tv_usec = (fake.tv_nsec / 1000) as libc::suseconds_t;
        }
    }

    result
}

/// Intercept `clock_gettime()` - returns time with nanosecond precision.
///
/// Only fakes `CLOCK_REALTIME` and `CLOCK_REALTIME_COARSE`.
/// All other clocks pass through to the real implementation.
///
/// # Safety
/// This function is called by libc and must maintain C ABI compatibility.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn clock_gettime(clk_id: clockid_t, tp: *mut timespec) -> c_int {
    let real_clock_gettime = intercept::real_clock_gettime();
    let result = unsafe { real_clock_gettime(clk_id, tp) };

    if result == 0 && !tp.is_null() && should_fake_clock(clk_id)
        && let Some(state) = get_time_state()
    {
        let current_mono = get_current_monotonic();
        let fake = calculate_fake_time(&current_mono, &state);

        unsafe {
            (*tp).tv_sec = fake.tv_sec as libc::time_t;
            (*tp).tv_nsec = fake.tv_nsec as libc::c_long;
        }
    }

    result
}

/// Check if this clock ID should be faked.
#[inline]
fn should_fake_clock(clk_id: clockid_t) -> bool {
    clk_id == libc::CLOCK_REALTIME || clk_id == libc::CLOCK_REALTIME_COARSE
}

/// Get the current CLOCK_MONOTONIC time (unfaked) for elapsed time calculation.
fn get_current_monotonic() -> TimeSpec {
    let real_clock_gettime = intercept::real_clock_gettime();
    let mut tp = timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };

    unsafe {
        real_clock_gettime(libc::CLOCK_MONOTONIC, &mut tp);
    }

    TimeSpec::new(tp.tv_sec, tp.tv_nsec)
}
