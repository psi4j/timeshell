//! Command implementations for timeshell CLI.

use std::env;
use std::process::Command;

use chrono::{Local, TimeZone};
use ts_common::{calculate_fake_time, TimeSpec, TimeState};

use crate::error::{Error, Result};
use crate::parse::parse_datetime;
use crate::session::{
    cleanup_session, create_session, get_active_session, get_monotonic_time,
    read_current_session, register_active_session, unregister_active_session,
    update_session, ActiveSession, SESSION_ID_ENV, SHM_PATH_ENV,
};

/// Start a new timeshell session
pub fn start_shell(datetime: &str, is_static: bool, run_command: Option<&str>) -> Result<()> {
    let (fake_sec, fake_nsec) = parse_datetime(datetime)?;
    let (mono_sec, mono_nsec) = get_monotonic_time();

    let state = if is_static {
        TimeState::new_static(fake_sec, fake_nsec, mono_sec, mono_nsec)
    } else {
        TimeState::new_running(fake_sec, fake_nsec, mono_sec, mono_nsec)
    };

    let (session_id, shm_path) = create_session(&state)?;

    let preload_lib = find_preload_library()?;

    let target_time = Local.timestamp_opt(fake_sec, fake_nsec).single()
        .ok_or_else(|| Error::DateTimeParse("Invalid timestamp".to_string()))?;
    let time_desc = target_time.format("%Y-%m-%d %H:%M:%S").to_string();

    let active_session = ActiveSession {
        session_id: session_id.clone(),
        shm_path: shm_path.clone(),
        preload_lib: preload_lib.clone(),
        fake_time_desc: time_desc.clone(),
        is_static,
    };
    register_active_session(&active_session)?;

    let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());

    let mut cmd = if let Some(run_cmd) = run_command {
        let mut c = Command::new(&shell);
        c.arg("-c").arg(run_cmd);
        c
    } else {
        Command::new(&shell)
    };

    cmd.env("LD_PRELOAD", &preload_lib)
        .env(SHM_PATH_ENV, shm_path.to_str().unwrap())
        .env(SESSION_ID_ENV, &session_id);

    eprintln!(
        "timeshell: Starting {} session at {}",
        if is_static { "static" } else { "running" },
        time_desc
    );

    let status = cmd.status()?;

    cleanup_session(&shm_path);
    unregister_active_session();
    eprintln!("timeshell: Session ended");

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }

    Ok(())
}

/// Open the TUI for time jumping
pub fn jump() -> Result<()> {
    let (_shm_path, _state) = read_current_session()?;

    eprintln!("timeshell: TUI not yet implemented. Use 'ts set <datetime>' instead.");
    Ok(())
}

/// Set the fake time directly
pub fn set(datetime: &str) -> Result<()> {
    let (shm_path, _old_state) = read_current_session()?;

    let (fake_sec, fake_nsec) = parse_datetime(datetime)?;
    let (mono_sec, mono_nsec) = get_monotonic_time();

    let state = if _old_state.is_static {
        TimeState::new_static(fake_sec, fake_nsec, mono_sec, mono_nsec)
    } else {
        TimeState::new_running(fake_sec, fake_nsec, mono_sec, mono_nsec)
    };

    update_session(&shm_path, &state)?;

    let target_time = Local.timestamp_opt(fake_sec, fake_nsec).single()
        .ok_or_else(|| Error::DateTimeParse("Invalid timestamp".to_string()))?;
    println!("Time set to: {}", target_time.format("%Y-%m-%d %H:%M:%S"));

    Ok(())
}

/// Print the current fake time
pub fn now() -> Result<()> {
    let (_shm_path, state) = read_current_session()?;

    let (mono_sec, mono_nsec) = get_monotonic_time();
    let current_mono = TimeSpec::new(mono_sec, mono_nsec as i64);
    let fake = calculate_fake_time(&current_mono, &state);

    let fake_time = Local.timestamp_opt(fake.tv_sec, fake.tv_nsec as u32).single()
        .ok_or_else(|| Error::DateTimeParse("Invalid timestamp".to_string()))?;

    println!("{}", fake_time.format("%Y-%m-%d %H:%M:%S"));
    Ok(())
}

/// Show session status
pub fn status() -> Result<()> {
    let (shm_path, state) = read_current_session()?;

    let (mono_sec, mono_nsec) = get_monotonic_time();
    let current_mono = TimeSpec::new(mono_sec, mono_nsec as i64);
    let fake = calculate_fake_time(&current_mono, &state);

    let fake_time = Local.timestamp_opt(fake.tv_sec, fake.tv_nsec as u32).single()
        .ok_or_else(|| Error::DateTimeParse("Invalid timestamp".to_string()))?;
    let start_time = Local.timestamp_opt(state.fake_start_sec, state.fake_start_nsec).single()
        .ok_or_else(|| Error::DateTimeParse("Invalid timestamp".to_string()))?;

    println!("timeshell session status:");
    println!("  Mode:         {}", if state.is_static { "static (frozen)" } else { "running" });
    println!("  Started at:   {}", start_time.format("%Y-%m-%d %H:%M:%S"));
    println!("  Current time: {}", fake_time.format("%Y-%m-%d %H:%M:%S"));
    println!("  SHM path:     {}", shm_path.display());
    println!("  Session ID:   {}", env::var(SESSION_ID_ENV).unwrap_or_default());

    Ok(())
}

/// Attach to an existing timeshell session
pub fn attach() -> Result<()> {
    let session = get_active_session()
        .ok_or_else(|| Error::Other("No active timeshell session found".to_string()))?;

    let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());

    let mut cmd = Command::new(&shell);
    cmd.env("LD_PRELOAD", &session.preload_lib)
        .env(SHM_PATH_ENV, session.shm_path.to_str().unwrap())
        .env(SESSION_ID_ENV, &session.session_id);

    eprintln!(
        "timeshell: Attaching to {} session at {}",
        if session.is_static { "static" } else { "running" },
        session.fake_time_desc
    );

    let status = cmd.status()?;

    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }

    Ok(())
}

/// Check for an active session and prompt to attach
/// Returns true if user chose to attach (and we handled it), false otherwise
pub fn check_and_offer_attach() -> Result<bool> {
    if crate::session::is_in_session() {
        return Ok(false);
    }

    if let Some(session) = get_active_session() {
        eprintln!(
            "timeshell: Active session found ({} at {})",
            if session.is_static { "static" } else { "running" },
            session.fake_time_desc
        );
        eprint!("Attach to it? [Y/n] ");

        // Flush stderr to ensure prompt is shown
        use std::io::Write;
        std::io::stderr().flush().ok();

        let mut input = String::new();
        std::io::stdin().read_line(&mut input).ok();
        let input = input.trim().to_lowercase();

        if input.is_empty() || input == "y" || input == "yes" {
            attach()?;
            return Ok(true);
        }
    }

    Ok(false)
}

/// Find the preload library
pub fn find_preload_library() -> Result<String> {
    let candidates = [
        {
            let exe = env::current_exe().ok();
            exe.and_then(|p| p.parent().map(|d| d.join("libtimeshell.so")))
        },
        Some(std::path::PathBuf::from("target/release/libtimeshell.so")),
        Some(std::path::PathBuf::from("target/debug/libtimeshell.so")),
        Some(std::path::PathBuf::from("/usr/local/lib/libtimeshell.so")),
        Some(std::path::PathBuf::from("/usr/lib/libtimeshell.so")),
    ];

    for candidate in candidates.into_iter().flatten() {
        if candidate.exists() {
            return Ok(candidate.to_string_lossy().into_owned());
        }
    }

    if let Ok(path) = env::var("TIMESHELL_PRELOAD_LIB") {
        return Ok(path);
    }

    Err(Error::Other(
        "Could not find libtimeshell.so. Set TIMESHELL_PRELOAD_LIB or build with 'cargo build --release'".to_string()
    ))
}
