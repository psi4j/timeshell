//! Shared memory state structure for timeshell sessions.

/// Magic bytes to identify valid timeshell shared memory: "TSHL"
pub const MAGIC_BYTES: [u8; 4] = *b"TSHL";

/// Current version of the state format
pub const STATE_VERSION: u32 = 1;

/// Shared state structure stored in memory-mapped file.
///
/// This structure is read by the preload library on every time query
/// and written by the CLI when jumping to a new time.
///
/// Layout must be stable and match between CLI and preload library.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TimeState {
    /// Magic bytes for validation: "TSHL"
    pub magic: [u8; 4],

    /// Version of the state format (for future compatibility)
    pub version: u32,

    /// Target fake time - seconds since Unix epoch
    pub fake_start_sec: i64,

    /// Target fake time - nanoseconds part (0-999,999,999)
    pub fake_start_nsec: u32,

    /// CLOCK_MONOTONIC anchor - seconds
    /// This is the monotonic time when the session started or last jumped
    pub anchor_mono_sec: i64,

    /// CLOCK_MONOTONIC anchor - nanoseconds part
    pub anchor_mono_nsec: u32,

    /// Whether time is frozen (static mode)
    /// If true, always return fake_start regardless of elapsed time
    pub is_static: bool,

    /// Padding for alignment (ensures struct is properly aligned)
    pub _pad: [u8; 3],
}

impl TimeState {
    /// Create a new TimeState for a running (non-static) time session.
    pub fn new_running(fake_start_sec: i64, fake_start_nsec: u32, anchor_mono_sec: i64, anchor_mono_nsec: u32) -> Self {
        Self {
            magic: MAGIC_BYTES,
            version: STATE_VERSION,
            fake_start_sec,
            fake_start_nsec,
            anchor_mono_sec,
            anchor_mono_nsec,
            is_static: false,
            _pad: [0; 3],
        }
    }

    /// Create a new TimeState for a static (frozen) time session.
    pub fn new_static(fake_start_sec: i64, fake_start_nsec: u32, anchor_mono_sec: i64, anchor_mono_nsec: u32) -> Self {
        Self {
            magic: MAGIC_BYTES,
            version: STATE_VERSION,
            fake_start_sec,
            fake_start_nsec,
            anchor_mono_sec,
            anchor_mono_nsec,
            is_static: true,
            _pad: [0; 3],
        }
    }

    /// Validate that this state has correct magic bytes and version.
    pub fn is_valid(&self) -> bool {
        self.magic == MAGIC_BYTES && self.version == STATE_VERSION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_size() {
        // Ensure the struct has a predictable size for memory mapping
        assert_eq!(std::mem::size_of::<TimeState>(), 40);
    }

    #[test]
    fn test_state_validation() {
        let state = TimeState::new_running(1000, 0, 500, 0);
        assert!(state.is_valid());

        let mut invalid = state;
        invalid.magic = *b"XXXX";
        assert!(!invalid.is_valid());
    }
}
