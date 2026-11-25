// format.rs
//
// Text helpers shared by the CLI, TUI and GUI, so every interface shows
// numbers and names the same way (K-022). (Person A, architecture §11.5)

use crate::model::{CpuMode, ProcessInfo};
use crate::sampler::convert_to_whole_machine;

// Replaces control characters (newline, tab, escape, ...) with '?', like
// ps does. A process can put any bytes in its own name, and an escape
// sequence printed as-is could change the user's terminal (SEC-02).
pub fn make_printable(text: String) -> String {
    let mut printable = String::new();
    for character in text.chars() {
        if character.is_control() {
            printable.push('?');
        } else {
            printable.push(character);
        }
    }
    printable
}

// Shows a size in KiB the way top does: "512K", "12.3M", "1.2G".
// 1024 KiB = 1 MiB (unit factors are definitions, K-042).
pub fn format_kib(kib: u64) -> String {
    let kib_per_mib = 1024.0;
    let kib_per_gib = 1024.0 * 1024.0;
    let value = kib as f64;
    if value >= kib_per_gib {
        format!("{:.1}G", value / kib_per_gib)
    } else if value >= kib_per_mib {
        format!("{:.1}M", value / kib_per_mib)
    } else {
        format!("{}K", kib)
    }
}

// A percentage with one decimal place, or "-" when there is no value yet
// (for example CPU % before the second reading, NFR-03).
pub fn format_percent(value: Option<f64>) -> String {
    match value {
        Some(percent) => format!("{:.1}", percent),
        None => String::from("-"),
    }
}

// CPU % as shown on screen, in the convention the user chose (K-009):
// per core as stored, or divided by the CPU count for "whole machine".
pub fn format_cpu(per_core: Option<f64>, cpu_mode: CpuMode, cpu_count: u32) -> String {
    match per_core {
        Some(percent) => {
            if cpu_mode == CpuMode::WholeMachine {
                format_percent(Some(convert_to_whole_machine(percent, cpu_count)))
            } else {
                format_percent(Some(percent))
            }
        }
        None => String::from("-"),
    }
}

// The text shown in the COMMAND column: the command line, or the name in
// [brackets] when there is no command line (kernel threads, zombies),
// like ps. Always made printable.
pub fn command_text(process: &ProcessInfo) -> String {
    if process.cmdline.is_empty() {
        make_printable(format!("[{}]", process.name))
    } else {
        make_printable(process.cmdline.clone())
    }
}

// Uptime like top: "3 days, 04:05:06", or "04:05:06" under one day.
pub fn format_uptime(seconds: f64) -> String {
    let total_seconds = if seconds > 0.0 { seconds as u64 } else { 0 };
    let days = total_seconds / 86400;
    let hours = (total_seconds % 86400) / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let secs = total_seconds % 60;
    let clock = format!("{:02}:{:02}:{:02}", hours, minutes, secs);
    if days == 1 {
        format!("1 day, {}", clock)
    } else if days > 1 {
        format!("{} days, {}", days, clock)
    } else {
        clock
    }
}

// The meaning of a state letter, from proc_pid_stat(5) (project.md §1).
// Used in the details view (FR-05) and the --state help text (FR-03).
pub fn state_description(state: char) -> String {
    let description = match state {
        'R' => "running",
        'S' => "sleeping",
        'D' => "waiting for disk (uninterruptible)",
        'T' => "stopped",
        't' => "stopped by debugger",
        'Z' => "zombie",
        'X' => "dead",
        'I' => "idle kernel thread",
        _ => "unknown",
    };
    description.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test U-04: control characters, including ESC, are replaced.
    #[test]
    fn control_characters_are_replaced() {
        let name = String::from("evil\x1b[2Jname\nnext\ttab");
        assert_eq!(make_printable(name), "evil?[2Jname?next?tab");
        assert_eq!(make_printable(String::from("café")), "café");
    }

    #[test]
    fn sizes() {
        assert_eq!(format_kib(512), "512K");
        assert_eq!(format_kib(1536), "1.5M");
        assert_eq!(format_kib(2 * 1024 * 1024), "2.0G");
    }

    #[test]
    fn percent_and_uptime() {
        assert_eq!(format_percent(Some(12.345)), "12.3");
        assert_eq!(format_percent(None), "-");
        assert_eq!(format_uptime(3725.0), "01:02:05");
        assert_eq!(format_uptime(90061.0), "1 day, 01:01:01");
        assert_eq!(format_uptime(3.0 * 86400.0), "3 days, 00:00:00");
    }

    #[test]
    fn states() {
        assert_eq!(state_description('Z'), "zombie");
        assert_eq!(state_description('?'), "unknown");
    }
}
