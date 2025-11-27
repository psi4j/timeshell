//! Session management for timeshell.
//!
//! Handles creating, reading, and updating the shared memory state.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

use memmap2::MmapMut;
use ts_common::{TimeState, MAGIC_BYTES, STATE_VERSION};

use crate::error::{Error, Result};

/// Information about an active timeshell session
#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub session_id: String,
    pub shm_path: PathBuf,
    pub preload_lib: String,
    pub fake_time_desc: String,
    pub is_static: bool,
}

/// Environment variable for shared memory path
pub const SHM_PATH_ENV: &str = "TIMESHELL_SHM_PATH";

/// Environment variable for session ID
pub const SESSION_ID_ENV: &str = "TIMESHELL_SESSION_ID";

/// Generate a unique session ID
pub fn generate_session_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pid = std::process::id();
    format!("{}-{}", pid, timestamp)
}

/// Get the path for the shared memory file
pub fn get_shm_path(session_id: &str) -> PathBuf {
    let base = env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| "/dev/shm".to_string());
    PathBuf::from(base).join(format!("timeshell-{}", session_id))
}

/// Create a new session with the given time state
pub fn create_session(state: &TimeState) -> Result<(String, PathBuf)> {
    let session_id = generate_session_id();
    let shm_path = get_shm_path(&session_id);

    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&shm_path)
        .map_err(|e| Error::SessionCreate(format!("Failed to create shm file: {}", e)))?;

    let state_bytes = unsafe {
        std::slice::from_raw_parts(
            state as *const TimeState as *const u8,
            std::mem::size_of::<TimeState>(),
        )
    };
    file.write_all(state_bytes)
        .map_err(|e| Error::SessionCreate(format!("Failed to write state: {}", e)))?;

    Ok((session_id, shm_path))
}

/// Update an existing session's time state
pub fn update_session(shm_path: &PathBuf, state: &TimeState) -> Result<()> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(shm_path)
        .map_err(|e| Error::SessionCreate(format!("Failed to open shm file: {}", e)))?;

    let mut mmap = unsafe {
        MmapMut::map_mut(&file)
            .map_err(|e| Error::SessionCreate(format!("Failed to mmap: {}", e)))?
    };

    let state_bytes = unsafe {
        std::slice::from_raw_parts(
            state as *const TimeState as *const u8,
            std::mem::size_of::<TimeState>(),
        )
    };

    mmap[..state_bytes.len()].copy_from_slice(state_bytes);
    mmap.flush()
        .map_err(|e| Error::SessionCreate(format!("Failed to flush mmap: {}", e)))?;

    Ok(())
}

/// Read the current session state from environment
pub fn read_current_session() -> Result<(PathBuf, TimeState)> {
    let shm_path = env::var(SHM_PATH_ENV)
        .map_err(|_| Error::NotInSession)?;
    let shm_path = PathBuf::from(shm_path);

    let file = File::open(&shm_path)
        .map_err(|_| Error::NotInSession)?;

    let mmap = unsafe {
        memmap2::Mmap::map(&file)
            .map_err(|_| Error::InvalidState)?
    };

    if mmap.len() < std::mem::size_of::<TimeState>() {
        return Err(Error::InvalidState);
    }

    let state = unsafe { *(mmap.as_ptr() as *const TimeState) };

    if state.magic != MAGIC_BYTES || state.version != STATE_VERSION {
        return Err(Error::InvalidState);
    }

    Ok((shm_path, state))
}

/// Get the current CLOCK_MONOTONIC time
pub fn get_monotonic_time() -> (i64, u32) {
    let mut tp = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut tp);
    }
    (tp.tv_sec, tp.tv_nsec as u32)
}

/// Clean up a session's shared memory file
pub fn cleanup_session(shm_path: &PathBuf) {
    let _ = std::fs::remove_file(shm_path);
}

/// Get the state directory for timeshell
fn get_state_dir() -> PathBuf {
    let base = env::var("XDG_STATE_HOME")
        .unwrap_or_else(|_| {
            let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            format!("{}/.local/state", home)
        });
    PathBuf::from(base).join("timeshell")
}

/// Get the path to the active session file
fn get_active_session_path() -> PathBuf {
    get_state_dir().join("active")
}

/// Register a session as the active session
pub fn register_active_session(session: &ActiveSession) -> Result<()> {
    let state_dir = get_state_dir();
    fs::create_dir_all(&state_dir)
        .map_err(|e| Error::SessionCreate(format!("Failed to create state dir: {}", e)))?;

    let active_path = get_active_session_path();
    let mut file = File::create(&active_path)
        .map_err(|e| Error::SessionCreate(format!("Failed to create active session file: {}", e)))?;

    writeln!(file, "{}", session.session_id)
        .and_then(|_| writeln!(file, "{}", session.shm_path.display()))
        .and_then(|_| writeln!(file, "{}", session.preload_lib))
        .and_then(|_| writeln!(file, "{}", session.fake_time_desc))
        .and_then(|_| writeln!(file, "{}", session.is_static))
        .map_err(|e| Error::SessionCreate(format!("Failed to write active session: {}", e)))?;

    Ok(())
}

/// Unregister the active session
pub fn unregister_active_session() {
    let _ = fs::remove_file(get_active_session_path());
}

/// Get the currently active session, if any
pub fn get_active_session() -> Option<ActiveSession> {
    let active_path = get_active_session_path();
    let file = File::open(&active_path).ok()?;
    let reader = BufReader::new(file);
    let mut lines = reader.lines();

    let session_id = lines.next()?.ok()?;
    let shm_path = PathBuf::from(lines.next()?.ok()?);
    let preload_lib = lines.next()?.ok()?;
    let fake_time_desc = lines.next()?.ok()?;
    let is_static = lines.next()?.ok()?.parse().ok()?;

    if !shm_path.exists() {
        unregister_active_session();
        return None;
    }

    Some(ActiveSession {
        session_id,
        shm_path,
        preload_lib,
        fake_time_desc,
        is_static,
    })
}

/// Check if we're already inside a timeshell session
pub fn is_in_session() -> bool {
    env::var(SESSION_ID_ENV).is_ok()
}
