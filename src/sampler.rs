// sampler.rs
//
// Takes snapshots of the whole system and works out CPU % and memory %
// (Person A, architecture §11.3).
//
// The kernel does not store CPU %. It only counts how many clock ticks
// each process has used so far. Like top and htop, we read the counters
// twice, one refresh apart, and compare:
//
//   process CPU % (per core) = process tick change
//                              ÷ total tick change of all CPUs
//                              × number of CPUs × 100
//
// So the sampler has to remember the previous reading. It remembers it per
// (pid, start time), never per PID alone, so a process that reuses an old
// PID does not inherit someone else's counter (SEC-03).

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{ProcessInfo, Snapshot, SystemInfo};
use crate::proc_reader::{
    CpuTotals, count_cpus, list_pids, parse_cpu_totals, parse_loadavg, parse_meminfo, parse_uptime,
    read_process, read_text_file,
};
use crate::users::{UserTable, user_name_for_uid};

// What the sampler remembers between two ticks.
#[derive(Clone, Debug)]
pub struct Sampler {
    // (pid, start time) → CPU ticks used, at the previous tick.
    pub previous_process_ticks: HashMap<(i32, u64), u64>,
    // The /proc/stat totals at the previous tick; None before the first.
    pub previous_totals: Option<CpuTotals>,
}

// Creates a sampler with no previous reading. The first snapshot therefore
// shows "-" for CPU %, like the first screen of top.
pub fn new_sampler() -> Sampler {
    Sampler {
        previous_process_ticks: HashMap::new(),
        previous_totals: None,
    }
}

// Reads every process and the system totals, fills in CPU %, memory % and
// user names, and remembers the counters for the next call (FR-01, FR-09).
// This is the one function the CLI, TUI and GUI call to get data.
// Returns an error only if the system-wide files can't be read (for
// example when not running on Linux).
pub fn take_snapshot(sampler: &mut Sampler, user_table: &UserTable) -> Result<Snapshot, String> {
    let stat_text = read_text_file(String::from("/proc/stat"))?;
    let current_totals = parse_cpu_totals(stat_text.clone())?;
    let cpu_count = count_cpus(stat_text);
    let memory = parse_meminfo(read_text_file(String::from("/proc/meminfo"))?)?;
    let load = parse_loadavg(read_text_file(String::from("/proc/loadavg"))?)?;
    let uptime_seconds = parse_uptime(read_text_file(String::from("/proc/uptime"))?)?;

    // How many ticks passed on all CPUs together since the last snapshot.
    // None on the first snapshot.
    let mut total_tick_change: Option<u64> = None;
    let mut system_cpu_percent: Option<f64> = None;
    if let Some(previous_totals) = sampler.previous_totals.clone() {
        total_tick_change = Some(
            current_totals
                .total_ticks
                .saturating_sub(previous_totals.total_ticks),
        );
        system_cpu_percent = compute_system_cpu_percent(previous_totals, current_totals.clone());
    }

    // Read every process. A process that vanished returns None and is
    // skipped (NFR-03). The new counters replace the old ones completely,
    // so processes that exited are forgotten automatically (NFR-10).
    let mut processes: Vec<ProcessInfo> = Vec::new();
    let mut current_process_ticks: HashMap<(i32, u64), u64> = HashMap::new();
    for pid in list_pids() {
        let mut process = match read_process(pid) {
            Some(process) => process,
            None => continue,
        };
        let key = (process.pid, process.start_time_ticks);

        process.user_name = user_name_for_uid(user_table, process.effective_uid);
        process.memory_percent = compute_memory_percent(process.rss_kib, memory.total_kib);
        if let Some(tick_change) = total_tick_change {
            if let Some(previous_ticks) = sampler.previous_process_ticks.get(&key) {
                process.cpu_percent_per_core = compute_process_cpu_percent(
                    *previous_ticks,
                    process.cpu_ticks,
                    tick_change,
                    cpu_count,
                );
            }
        }

        current_process_ticks.insert(key, process.cpu_ticks);
        processes.push(process);
    }

    sampler.previous_process_ticks = current_process_ticks;
    sampler.previous_totals = Some(current_totals);

    let system = SystemInfo {
        cpu_percent: system_cpu_percent,
        cpu_count,
        memory_total_kib: memory.total_kib,
        memory_available_kib: memory.available_kib,
        memory_used_kib: memory.total_kib.saturating_sub(memory.available_kib),
        load_1: load.load_1,
        load_5: load.load_5,
        load_15: load.load_15,
        uptime_seconds,
        process_count: processes.len() as u32,
    };

    Ok(Snapshot {
        taken_at_ms: current_time_ms(),
        system,
        processes,
    })
}

// CPU % of one process between two readings, per core (K-013): one fully
// busy core gives 100. total_tick_change covers all CPUs together, so we
// multiply by the CPU count.
// saturating_sub gives 0 instead of underflowing if the counter went down
// (test U-05). Returns None instead of dividing by zero.
pub fn compute_process_cpu_percent(
    previous_ticks: u64,
    current_ticks: u64,
    total_tick_change: u64,
    cpu_count: u32,
) -> Option<f64> {
    if total_tick_change == 0 {
        return None;
    }
    let process_tick_change = current_ticks.saturating_sub(previous_ticks);
    let share_of_machine = process_tick_change as f64 / total_tick_change as f64;
    Some(share_of_machine * cpu_count as f64 * 100.0)
}

// Total CPU % of the whole machine between two readings (FR-09):
// the part of the interval that was not idle. 0 to 100, like the
// summary line of top and htop.
pub fn compute_system_cpu_percent(previous: CpuTotals, current: CpuTotals) -> Option<f64> {
    let total_change = current.total_ticks.saturating_sub(previous.total_ticks);
    if total_change == 0 {
        return None;
    }
    let idle_change = current.idle_ticks.saturating_sub(previous.idle_ticks);
    let busy_change = total_change.saturating_sub(idle_change);
    Some(busy_change as f64 / total_change as f64 * 100.0)
}

// Turns a per-core CPU % into a share of the whole machine by dividing by
// the CPU count, for the "whole machine" switch (K-009).
pub fn convert_to_whole_machine(percent: f64, cpu_count: u32) -> f64 {
    if cpu_count == 0 {
        return percent;
    }
    percent / cpu_count as f64
}

// Resident memory as a percent of total memory (FR-01), like ps %MEM.
pub fn compute_memory_percent(rss_kib: u64, total_kib: u64) -> f64 {
    if total_kib == 0 {
        return 0.0;
    }
    rss_kib as f64 / total_kib as f64 * 100.0
}

// Lifetime-average CPU %, the way ps works (K-036): CPU time used divided by
// the time since the process started. Used by `lpm list`, which runs once
// and has no previous reading.
// start_time_ticks counts from boot, so the process has been running for
// uptime - start time. Returns None if that is zero or less, or if the
// tick rate is unknown (0).
pub fn compute_lifetime_cpu_percent(
    process_ticks: u64,
    start_time_ticks: u64,
    uptime_seconds: f64,
    ticks_per_second: u64,
) -> Option<f64> {
    if ticks_per_second == 0 {
        return None;
    }
    let started_at_seconds = start_time_ticks as f64 / ticks_per_second as f64;
    let running_seconds = uptime_seconds - started_at_seconds;
    if running_seconds <= 0.0 {
        return None;
    }
    let cpu_seconds = process_ticks as f64 / ticks_per_second as f64;
    Some(cpu_seconds / running_seconds * 100.0)
}

// Fills every process's CPU % with the lifetime average (for `lpm list`).
pub fn apply_lifetime_cpu_percent(snapshot: &mut Snapshot) {
    let ticks_per_second = read_clock_ticks_per_second();
    let uptime_seconds = snapshot.system.uptime_seconds;
    for process in snapshot.processes.iter_mut() {
        process.cpu_percent_per_core = compute_lifetime_cpu_percent(
            process.cpu_ticks,
            process.start_time_ticks,
            uptime_seconds,
            ticks_per_second,
        );
    }
}

// How many clock ticks the kernel counts per second (USER_HZ), from the
// same place ps gets it: sysconf(_SC_CLK_TCK), through rustix (K-037).
#[cfg(target_os = "linux")]
fn read_clock_ticks_per_second() -> u64 {
    rustix::param::clock_ticks_per_second()
}

// Not on Linux there is no /proc to read, so there is no tick rate either.
// 0 makes compute_lifetime_cpu_percent return None ("-").
#[cfg(not(target_os = "linux"))]
fn read_clock_ticks_per_second() -> u64 {
    0
}

// Milliseconds since 1970 (UTC). The same time format as the audit log
// and the history file, so they can be compared.
pub fn current_time_ms() -> u64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_millis() as u64,
        // The clock is set before 1970: report 0 instead of crashing.
        Err(_) => 0,
    }
}

// Unit test U-05 (design/test-spec.md): the CPU % maths.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_busy_core_is_100_percent() {
        // 4 CPUs, 400 ticks passed in total; the process used 100 of them,
        // which is one whole core.
        let percent = compute_process_cpu_percent(1000, 1100, 400, 4).unwrap();
        assert!((percent - 100.0).abs() < 0.001);
        assert!((convert_to_whole_machine(percent, 4) - 25.0).abs() < 0.001);
    }

    #[test]
    fn counter_going_backwards_does_not_underflow() {
        // Would only happen if a PID were reused with the same key;
        // must give 0, not a huge number or a panic.
        assert_eq!(compute_process_cpu_percent(500, 100, 400, 4), Some(0.0));
    }

    #[test]
    fn no_time_passed_gives_none_not_a_division_by_zero() {
        assert_eq!(compute_process_cpu_percent(1, 2, 0, 4), None);
        let same = CpuTotals {
            total_ticks: 10,
            idle_ticks: 5,
        };
        assert_eq!(compute_system_cpu_percent(same.clone(), same), None);
        assert_eq!(compute_memory_percent(100, 0), 0.0);
        assert_eq!(convert_to_whole_machine(50.0, 0), 50.0);
    }

    #[test]
    fn system_cpu_is_the_busy_share() {
        let previous = CpuTotals {
            total_ticks: 1000,
            idle_ticks: 800,
        };
        let current = CpuTotals {
            total_ticks: 1400,
            idle_ticks: 1100,
        };
        // 400 ticks passed, 300 idle, so 100 busy = 25%.
        let percent = compute_system_cpu_percent(previous, current).unwrap();
        assert!((percent - 25.0).abs() < 0.001);
    }

    #[test]
    fn memory_percent() {
        assert!((compute_memory_percent(4000, 16000) - 25.0).abs() < 0.001);
    }

    #[test]
    fn lifetime_cpu_percent_like_ps() {
        // Started 100 s after boot, uptime 300 s: running 200 s.
        // Used 50 s of CPU (5000 ticks at 100 per second) = 25%.
        let percent = compute_lifetime_cpu_percent(5000, 10000, 300.0, 100).unwrap();
        assert!((percent - 25.0).abs() < 0.001);
        // Started "now": no time to divide by.
        assert_eq!(compute_lifetime_cpu_percent(5, 30000, 300.0, 100), None);
        // Unknown tick rate.
        assert_eq!(compute_lifetime_cpu_percent(5, 0, 300.0, 0), None);
    }
}
