//! Shared memory state reading for the preload library.
//!
//! Reads the TimeState from the memory-mapped file created by the CLI.

use std::env;
use std::fs::File;
use std::sync::OnceLock;
use ts_common::TimeState;

/// Environment variable containing the path to the shared memory file.
const SHM_PATH_ENV: &str = "TIMESHELL_SHM_PATH";

/// Cached memory-mapped state (initialized once on first access).
static STATE_MAP: OnceLock<Option<MappedState>> = OnceLock::new();

/// Wrapper around the memory-mapped TimeState.
struct MappedState {
    ptr: *const TimeState,
    #[allow(dead_code)]
    mmap: memmap2::Mmap,
}

// Safety: The memory-mapped region is read-only and the TimeState is Copy.
// Multiple threads can safely read from the same mapping.
unsafe impl Send for MappedState {}
unsafe impl Sync for MappedState {}

impl MappedState {
    /// Get the current TimeState from the mapped memory.
    fn get(&self) -> TimeState {
        // Safety: ptr points to valid TimeState in mapped memory
        unsafe { *self.ptr }
    }
}

/// Try to initialize the memory-mapped state from the shared memory file.
fn init_mapped_state() -> Option<MappedState> {
    let shm_path = env::var(SHM_PATH_ENV).ok()?;
    let file = File::open(&shm_path).ok()?;

    // Safety: We're mapping a file that the CLI created with the correct format.
    // The file contains a valid TimeState structure.
    let mmap = unsafe { memmap2::Mmap::map(&file).ok()? };

    if mmap.len() < std::mem::size_of::<TimeState>() {
        return None;
    }

    let ptr = mmap.as_ptr() as *const TimeState;

    let state = unsafe { &*ptr };
    if !state.is_valid() {
        return None;
    }

    Some(MappedState { ptr, mmap })
}

/// Get the current TimeState from shared memory.
///
/// Returns `None` if:
/// - The TIMESHELL_SHM_PATH environment variable is not set
/// - The shared memory file cannot be opened or mapped
/// - The state is invalid (wrong magic bytes or version)
///
/// The mapping is initialized once and cached for the lifetime of the process.
/// The actual TimeState is read fresh on each call to support live updates.
pub fn get_time_state() -> Option<TimeState> {
    let mapped = STATE_MAP.get_or_init(init_mapped_state);
    mapped.as_ref().map(|m| m.get())
}
