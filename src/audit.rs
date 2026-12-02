// audit.rs
//
// The audit log (FR-12, K-019, ADR-010). (Person B)
//
// Every signal, renice and rule action, including refusals and
// cancellations, is written as one JSON object per line ("JSON Lines") to
// ~/.local/state/lpm/audit.log. Several LPM processes (CLI, TUI, GUI and
// `lpm watch`) may write at the same moment, so each line is built
// completely first and then written with ONE write while holding a file
// lock; two lines can therefore never be mixed (SEC-06).
//
// The folder is created private (0700) and the file private (0600). The
// file is opened with O_NOFOLLOW, so a symlink planted at that path is
// refused instead of followed (SEC-07). If the log can't be written, the
// caller warns the user but still acts (K-019).
//
// Times are milliseconds since 1970 in UTC and are shown with a small date
// function written here, so no date crate is needed (Q-030).

use std::io::{BufRead, BufReader, Write};

use serde::{Deserialize, Serialize};

use crate::paths::{audit_log_path, parent_folder};

// One line of the audit log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub time_ms: u64,
    // The PID of the LPM process that wrote this line.
    pub lpm_pid: u32,
    // "cli", "tui", "gui" or "watch".
    pub interface: String,
    pub actor_uid: u32,
    // "user" or "rule".
    pub trigger: String,
    pub rule_line: Option<usize>,
    pub rule_text: Option<String>,
    // "signal", "escalation", "renice", "warn", "engine_start", "engine_stop".
    pub action: String,
    pub signal: Option<String>,
    pub escalation_wait_ms: Option<u64>,
    pub nice_before: Option<i32>,
    pub nice_after: Option<i32>,
    pub threads_changed: Option<u32>,
    pub threads_failed: Option<u32>,
    pub target_pid: Option<i32>,
    pub target_start_time: Option<u64>,
    // The short name only, never the full command line: command lines can
    // contain secrets such as passwords (SEC-27, Q-028).
    pub target_name: Option<String>,
    pub target_user: Option<String>,
    // "success", "already_exited", "refused", "permission_denied",
    // "cancelled" or "failed".
    pub result: String,
    pub message: String,
}

// What `lpm log` and the GUI log view can filter on. None = don't filter.
#[derive(Clone, Debug)]
pub struct AuditFilter {
    pub since_ms: Option<u64>,
    pub action: Option<String>,
    pub result: Option<String>,
    pub trigger: Option<String>,
    pub target_pid: Option<i32>,
    pub target_name: Option<String>,
}

// The result of reading the log: the good lines and how many were broken.
#[derive(Clone, Debug)]
pub struct AuditReadResult {
    pub entries: Vec<AuditEntry>,
    pub skipped_bad_lines: u32,
}

// An entry with every optional field empty; callers fill in what applies.
pub fn new_audit_entry(
    time_ms: u64,
    interface: String,
    action: String,
    result: String,
    message: String,
) -> AuditEntry {
    AuditEntry {
        time_ms,
        lpm_pid: std::process::id(),
        interface,
        actor_uid: current_effective_uid(),
        trigger: String::from("user"),
        rule_line: None,
        rule_text: None,
        action,
        signal: None,
        escalation_wait_ms: None,
        nice_before: None,
        nice_after: None,
        threads_changed: None,
        threads_failed: None,
        target_pid: None,
        target_start_time: None,
        target_name: None,
        target_user: None,
        result,
        message,
    }
}

// Turns an entry into one line of JSON text, ending with a newline.
// serde_json escapes quotes and control characters, so a strange process
// name can't break the line (T-039, SEC-28).
pub fn entry_to_line(entry: &AuditEntry) -> Result<String, String> {
    match serde_json::to_string(entry) {
        Ok(text) => Ok(format!("{}\n", text)),
        Err(error) => Err(format!(
            "could not turn the audit entry into JSON: {}",
            error
        )),
    }
}

// Appends one entry to the audit log. Returns an error text the caller must
// show as a warning; the action itself has already happened (K-019).
pub fn append_audit_entry(entry: &AuditEntry) -> Result<(), String> {
    let line = entry_to_line(entry)?;
    let path = audit_log_path();
    prepare_private_folder(parent_folder(path.clone()))?;
    let mut file = open_log_for_append(path.clone())?;
    // The lock makes sure no other LPM process writes between our bytes.
    if let Err(error) = file.lock() {
        return Err(format!("could not lock {}: {}", path, error));
    }
    let result = file.write_all(line.as_bytes());
    // Closing the file (when it goes out of scope) releases the lock.
    match result {
        Ok(()) => Ok(()),
        Err(error) => Err(format!("could not write {}: {}", path, error)),
    }
}

// Reads every line of the log. Broken lines are skipped and counted
// instead of stopping the whole read (NFR-03). A missing log means "no
// entries yet".
pub fn read_audit_log(path: String) -> Result<AuditReadResult, String> {
    let file = match std::fs::File::open(&path) {
        Ok(file) => file,
        Err(error) => {
            if error.kind() == std::io::ErrorKind::NotFound {
                return Ok(AuditReadResult {
                    entries: Vec::new(),
                    skipped_bad_lines: 0,
                });
            }
            return Err(format!("could not read {}: {}", path, error));
        }
    };
    let mut entries = Vec::new();
    let mut skipped_bad_lines = 0;
    for line in BufReader::new(file).lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => {
                skipped_bad_lines += 1;
                continue;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        match parse_audit_line(line) {
            Some(entry) => entries.push(entry),
            None => skipped_bad_lines += 1,
        }
    }
    Ok(AuditReadResult {
        entries,
        skipped_bad_lines,
    })
}

// Turns one line of the log back into an entry; None if it is broken.
pub fn parse_audit_line(line: String) -> Option<AuditEntry> {
    match serde_json::from_str::<AuditEntry>(&line) {
        Ok(entry) => Some(entry),
        Err(_) => None,
    }
}

// Keeps the entries that match every set part of the filter.
pub fn filter_audit_entries(entries: &Vec<AuditEntry>, filter: &AuditFilter) -> Vec<AuditEntry> {
    let mut kept = Vec::new();
    for entry in entries {
        if let Some(since) = filter.since_ms {
            if entry.time_ms < since {
                continue;
            }
        }
        if let Some(action) = &filter.action {
            if entry.action != *action {
                continue;
            }
        }
        if let Some(result) = &filter.result {
            if entry.result != *result {
                continue;
            }
        }
        if let Some(trigger) = &filter.trigger {
            if entry.trigger != *trigger {
                continue;
            }
        }
        if let Some(pid) = filter.target_pid {
            if entry.target_pid != Some(pid) {
                continue;
            }
        }
        if let Some(name) = &filter.target_name {
            match &entry.target_name {
                Some(target_name) if target_name == name => {}
                _ => continue,
            }
        }
        kept.push(entry.clone());
    }
    kept
}

// Formats milliseconds since 1970 as "YYYY-MM-DD HH:MM:SS UTC".
// The date part uses the well-known "days to civil date" algorithm
// (Howard Hinnant, "chrono-compatible low-level date algorithms").
pub fn format_time_utc(time_ms: u64) -> String {
    let total_seconds = time_ms / 1000;
    let days = (total_seconds / 86400) as i64;
    let seconds_of_day = total_seconds % 86400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        year,
        month,
        day,
        seconds_of_day / 3600,
        (seconds_of_day % 3600) / 60,
        seconds_of_day % 60
    )
}

// Converts days since 1970-01-01 to (year, month, day) in the Gregorian
// calendar. Eras of 400 years repeat exactly, which the algorithm uses.
fn civil_from_days(days_since_1970: i64) -> (i64, u32, u32) {
    let z = days_since_1970 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let day_of_era = z - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

// Reads a relative time such as "30m", "2h" or "1d" and returns it in
// milliseconds (for `lpm log --since`).
pub fn parse_relative_duration_ms(text: String) -> Result<u64, String> {
    if text.len() < 2 {
        return Err(format!(
            "'{}' is not a duration like 30s, 10m, 2h or 1d",
            text
        ));
    }
    let (number_part, unit) = text.split_at(text.len() - 1);
    let number: u64 = match number_part.parse() {
        Ok(number) => number,
        Err(_) => {
            return Err(format!(
                "'{}' is not a duration like 30s, 10m, 2h or 1d",
                text
            ));
        }
    };
    let unit_ms: u64 = match unit {
        "s" => 1000,
        "m" => 60 * 1000,
        "h" => 60 * 60 * 1000,
        "d" => 24 * 60 * 60 * 1000,
        _ => return Err(format!("'{}' needs a unit: s, m, h or d", text)),
    };
    Ok(number * unit_ms)
}

// The effective user ID of this LPM process (who is acting).
#[cfg(target_os = "linux")]
pub fn current_effective_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

#[cfg(not(target_os = "linux"))]
pub fn current_effective_uid() -> u32 {
    u32::MAX
}

// Creates the log folder with mode 0700 if it is missing, then checks it:
// it must be a real folder (not a symlink), owned by us, and not writable
// by group or others (SEC-07).
#[cfg(unix)]
pub fn prepare_private_folder(folder: String) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};

    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    if let Err(error) = builder.create(&folder) {
        return Err(format!("could not create {}: {}", folder, error));
    }
    let metadata = match std::fs::symlink_metadata(&folder) {
        Ok(metadata) => metadata,
        Err(error) => return Err(format!("could not check {}: {}", folder, error)),
    };
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!(
            "{} is not a plain folder (symlink?); not writing the log",
            folder
        ));
    }
    if metadata.uid() != current_effective_uid() {
        return Err(format!(
            "{} belongs to another user; not writing the log",
            folder
        ));
    }
    if metadata.mode() & 0o022 != 0 {
        return Err(format!(
            "{} can be written by other users; not writing the log",
            folder
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn prepare_private_folder(_folder: String) -> Result<(), String> {
    Err(String::from("the audit log needs Linux"))
}

// Opens the log for appending with O_NOFOLLOW (refuse symlinks), creating
// it with mode 0600, and checks it is a regular file owned by us.
// O_NOFOLLOW comes from rustix, not a hard-coded number, because its value
// differs between x86-64 and arm64 (T-049).
#[cfg(target_os = "linux")]
fn open_log_for_append(path: String) -> Result<std::fs::File, String> {
    use rustix::fs::{Mode, OFlags};
    use std::os::unix::fs::MetadataExt;

    let flags =
        OFlags::WRONLY | OFlags::APPEND | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mode = Mode::RUSR | Mode::WUSR;
    let file = match rustix::fs::open(path.as_str(), flags, mode) {
        Ok(fd) => std::fs::File::from(fd),
        Err(error) => {
            return Err(format!(
                "could not open {} (symlinks are refused): {}",
                path, error
            ));
        }
    };
    let metadata = match file.metadata() {
        Ok(metadata) => metadata,
        Err(error) => return Err(format!("could not check {}: {}", path, error)),
    };
    if !metadata.is_file() || metadata.uid() != current_effective_uid() {
        return Err(format!(
            "{} is not a regular file owned by you; not writing the log",
            path
        ));
    }
    Ok(file)
}

#[cfg(not(target_os = "linux"))]
fn open_log_for_append(_path: String) -> Result<std::fs::File, String> {
    Err(String::from("the audit log needs Linux"))
}

// Unit tests U-10, U-11 (design/test-spec.md).
#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> AuditEntry {
        let mut entry = new_audit_entry(
            1764062527000,
            String::from("cli"),
            String::from("signal"),
            String::from("success"),
            String::from("sent"),
        );
        entry.target_pid = Some(4312);
        entry.target_name = Some(String::from("bad\"name\n\u{1b}[31m"));
        entry.signal = Some(String::from("SIGTERM"));
        entry
    }

    #[test]
    fn entry_round_trips_and_stays_on_one_line() {
        let entry = sample_entry();
        let line = entry_to_line(&entry).unwrap();
        // Exactly one newline: at the very end.
        assert_eq!(line.matches('\n').count(), 1);
        assert!(line.ends_with('\n'));
        let back = parse_audit_line(line.trim_end().to_string()).unwrap();
        assert_eq!(back, entry);
    }

    #[test]
    fn broken_lines_are_not_entries() {
        assert!(parse_audit_line(String::from("{not json")).is_none());
        assert!(parse_audit_line(String::from("{\"time_ms\": 5}")).is_none());
    }

    #[test]
    fn filters_combine() {
        let first = sample_entry();
        let mut second = sample_entry();
        second.result = String::from("refused");
        second.time_ms = first.time_ms + 10;
        let entries = vec![first.clone(), second.clone()];

        let mut filter = AuditFilter {
            since_ms: None,
            action: None,
            result: Some(String::from("refused")),
            trigger: None,
            target_pid: Some(4312),
            target_name: None,
        };
        assert_eq!(
            filter_audit_entries(&entries, &filter),
            vec![second.clone()]
        );
        filter.result = None;
        filter.since_ms = Some(first.time_ms + 1);
        assert_eq!(filter_audit_entries(&entries, &filter).len(), 1);
    }

    #[test]
    fn formats_utc_times() {
        assert_eq!(format_time_utc(0), "1970-01-01 00:00:00 UTC");
        // 2000-03-01 is right after a leap day in a year divisible by 400.
        assert_eq!(format_time_utc(951868800000), "2000-03-01 00:00:00 UTC");
        assert_eq!(format_time_utc(1764062527000), "2025-11-25 09:22:07 UTC");
    }

    #[test]
    fn parses_relative_durations() {
        assert_eq!(parse_relative_duration_ms(String::from("30s")), Ok(30000));
        assert_eq!(parse_relative_duration_ms(String::from("2h")), Ok(7200000));
        assert!(parse_relative_duration_ms(String::from("2")).is_err());
        assert!(parse_relative_duration_ms(String::from("xm")).is_err());
        assert!(parse_relative_duration_ms(String::from("5w")).is_err());
    }
}
