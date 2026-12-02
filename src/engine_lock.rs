// engine_lock.rs
//
// Makes sure only ONE rule engine runs per user, however many LPM windows
// are open (K-022, ADR-006 option E1). (Person B)
//
// `lpm watch` is the only process that runs rules. It takes an exclusive
// kernel lock (flock, through std's File::try_lock) on
// $XDG_RUNTIME_DIR/lpm/engine.lock and writes who it is into that file.
// A second `lpm watch` finds the lock taken and stops. The kernel releases
// the lock by itself when the owner exits or crashes, because closing a
// file releases its lock (flock(2), _exit(2), T-041), so a crash can't
// leave a stale lock behind.
//
// The TUI and GUI never take the lock; they only read the file and check
// that the PID in it is still the same process (pid + start time) to show
// "Rules: running / stopped / not running".

use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;

use serde::{Deserialize, Serialize};

use crate::audit::prepare_private_folder;
use crate::paths::{engine_lock_path, parent_folder};
use crate::proc_reader::{read_process, read_process_identity, read_text_file};

// Who runs the rules, written into the lock file as one JSON line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngineInfo {
    pub pid: i32,
    pub start_time_ticks: u64,
    pub started_ms: u64,
    pub rules_file: String,
    pub rule_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EngineStatus {
    NotRunning,
    Running(EngineInfo),
    // The engine process exists but is paused (state T, e.g. Ctrl-Z), so
    // rules are NOT being checked.
    Stopped(EngineInfo),
}

// Held by `lpm watch` for as long as it runs. The lock lives exactly as long
// as this File is open, so it must be kept until the end (SEC-09).
#[derive(Debug)]
pub struct EngineLock {
    // Never read: it only has to stay open, because closing it releases the lock.
    #[allow(dead_code)]
    pub file: File,
    pub path: String,
}

// Tries to become the rule engine. Ok(Some(lock)): we are the engine and
// must keep `lock`. Ok(None): another engine is already running.
pub fn try_become_engine(info: EngineInfo) -> Result<Option<EngineLock>, String> {
    let (path, _fallback) = engine_lock_path();
    prepare_private_folder(parent_folder(path.clone()))?;
    // Open without truncating: if another engine holds the lock, its
    // information must stay readable.
    let mut file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
    {
        Ok(file) => file,
        Err(error) => return Err(format!("could not open {}: {}", path, error)),
    };
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(error)) => {
            return Err(format!("could not lock {}: {}", path, error));
        }
    }
    let line = match serde_json::to_string(&info) {
        Ok(text) => format!("{}\n", text),
        Err(error) => return Err(format!("could not describe the engine: {}", error)),
    };
    if let Err(error) = file.set_len(0) {
        return Err(format!("could not clear {}: {}", path, error));
    }
    if let Err(error) = file.write_all(line.as_bytes()) {
        return Err(format!("could not write {}: {}", path, error));
    }
    Ok(Some(EngineLock { file, path }))
}

// Reads who holds the engine lock and whether that process still runs.
// A PID whose start time changed, or that vanished, means "not running"
// (this also covers a leftover file after a crash).
pub fn read_engine_status() -> EngineStatus {
    let (path, _fallback) = engine_lock_path();
    let text = match read_text_file(path) {
        Ok(text) => text,
        Err(_) => return EngineStatus::NotRunning,
    };
    let info = match serde_json::from_str::<EngineInfo>(text.trim()) {
        Ok(info) => info,
        Err(_) => return EngineStatus::NotRunning,
    };
    match read_process_identity(info.pid) {
        Ok(identity) if identity.start_time_ticks == info.start_time_ticks => {}
        _ => return EngineStatus::NotRunning,
    }
    match read_process(info.pid) {
        Some(process) if process.state == 'T' || process.state == 't' => {
            EngineStatus::Stopped(info)
        }
        Some(_) => EngineStatus::Running(info),
        None => EngineStatus::NotRunning,
    }
}

// A one-line description for status bars.
pub fn engine_status_text(status: &EngineStatus) -> String {
    match status {
        EngineStatus::NotRunning => String::from("Rules: not running (start with `lpm watch`)"),
        EngineStatus::Running(info) => format!(
            "Rules: running in PID {} ({} rules)",
            info.pid, info.rule_count
        ),
        EngineStatus::Stopped(info) => {
            format!("Rules: PAUSED in PID {} (send SIGCONT to resume)", info.pid)
        }
    }
}

// The warning to show when the lock had to fall back to the state folder.
pub fn lock_fallback_warning() -> Option<String> {
    let (path, fallback) = engine_lock_path();
    if fallback {
        Some(format!(
            "XDG_RUNTIME_DIR is not set; using {} for the engine lock (on a network home folder this lock is shared between machines)",
            path
        ))
    } else {
        None
    }
}
