//! Time calculation utilities for timeshell.

use crate::state::TimeState;

/// A simple timespec representation matching libc::timespec layout.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TimeSpec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

impl TimeSpec {
    pub const NSEC_PER_SEC: i64 = 1_000_000_000;

    pub fn new(sec: i64, nsec: i64) -> Self {
        Self { tv_sec: sec, tv_nsec: nsec }
    }

    /// Normalize the timespec so nsec is in range [0, 999_999_999].
    pub fn normalize(&mut self) {
        while self.tv_nsec >= Self::NSEC_PER_SEC {
            self.tv_sec += 1;
            self.tv_nsec -= Self::NSEC_PER_SEC;
        }
        while self.tv_nsec < 0 {
            self.tv_sec -= 1;
            self.tv_nsec += Self::NSEC_PER_SEC;
        }
    }

    /// Subtract other from self, returning the difference.
    pub fn sub(&self, other: &TimeSpec) -> TimeSpec {
        let mut result = TimeSpec {
            tv_sec: self.tv_sec - other.tv_sec,
            tv_nsec: self.tv_nsec - other.tv_nsec,
        };
        result.normalize();
        result
    }

    /// Add other to self, returning the sum.
    pub fn add(&self, other: &TimeSpec) -> TimeSpec {
        let mut result = TimeSpec {
            tv_sec: self.tv_sec + other.tv_sec,
            tv_nsec: self.tv_nsec + other.tv_nsec,
        };
        result.normalize();
        result
    }
}

/// Calculate the fake time based on current monotonic time and session state.
///
/// # Arguments
/// * `current_mono` - Current CLOCK_MONOTONIC value
/// * `state` - The shared TimeState from the session
///
/// # Returns
/// The calculated fake CLOCK_REALTIME value
pub fn calculate_fake_time(current_mono: &TimeSpec, state: &TimeState) -> TimeSpec {
    if state.is_static {
        TimeSpec::new(state.fake_start_sec, state.fake_start_nsec as i64)
    } else {
        // Running mode: fake_start + (current_mono - anchor_mono)
        let anchor = TimeSpec::new(state.anchor_mono_sec, state.anchor_mono_nsec as i64);
        let fake_start = TimeSpec::new(state.fake_start_sec, state.fake_start_nsec as i64);

        let elapsed = current_mono.sub(&anchor);
        fake_start.add(&elapsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::TimeState;

    #[test]
    fn test_timespec_normalize() {
        let mut ts = TimeSpec::new(1, 1_500_000_000);
        ts.normalize();
        assert_eq!(ts.tv_sec, 2);
        assert_eq!(ts.tv_nsec, 500_000_000);

        let mut ts = TimeSpec::new(1, -500_000_000);
        ts.normalize();
        assert_eq!(ts.tv_sec, 0);
        assert_eq!(ts.tv_nsec, 500_000_000);
    }

    #[test]
    fn test_timespec_add_sub() {
        let a = TimeSpec::new(10, 500_000_000);
        let b = TimeSpec::new(5, 700_000_000);

        let sum = a.add(&b);
        assert_eq!(sum.tv_sec, 16);
        assert_eq!(sum.tv_nsec, 200_000_000);

        let diff = a.sub(&b);
        assert_eq!(diff.tv_sec, 4);
        assert_eq!(diff.tv_nsec, 800_000_000);
    }

    #[test]
    fn test_calculate_fake_time_static() {
        let state = TimeState::new_static(1000, 123_000_000, 500, 0);
        let current_mono = TimeSpec::new(600, 0); // 100 seconds elapsed

        let fake = calculate_fake_time(&current_mono, &state);

        // Static mode ignores elapsed time
        assert_eq!(fake.tv_sec, 1000);
        assert_eq!(fake.tv_nsec, 123_000_000);
    }

    #[test]
    fn test_calculate_fake_time_running() {
        let state = TimeState::new_running(1000, 0, 500, 0);
        let current_mono = TimeSpec::new(600, 0); // 100 seconds elapsed

        let fake = calculate_fake_time(&current_mono, &state);

        // Running mode: 1000 + (600 - 500) = 1100
        assert_eq!(fake.tv_sec, 1100);
        assert_eq!(fake.tv_nsec, 0);
    }
}
