// proc_reader.rs
//
// Reads and parses the text files in /proc (Person A, architecture §11.1).
//
// Two kinds of functions live here:
// - parse_* functions take text and return values. They never touch the
//   disk, so they can be unit-tested on any computer (NFR-14).
// - read_* / list_* / count_* functions open files in /proc and then call
//   a parse_* function. They only work on Linux.
//
// Nothing here may crash when a process vanishes or a file can't be read
// (NFR-03): errors are returned as Result or Option.

use std::fs;

use crate::model::{ProcessDetails, ProcessIdentity, ProcessInfo};

// Kernel flag meaning "this is a kernel thread" (include/linux/sched.h).
// htop uses the same flag to hide kernel threads (constants.md, K-032).
const PF_KTHREAD: u64 = 0x00200000;

// The cgroup v2 limit files LPM shows, read-only (FR-17).
const CGROUP_LIMIT_FILES: [&str; 3] = ["cpu.max", "memory.max", "memory.high"];

// The fields LPM needs from one /proc/<pid>/stat line.
#[derive(Clone, Debug, PartialEq)]
pub struct StatFields {
    pub pid: i32,
    pub name: String,
    pub state: char,
    pub ppid: i32,
    pub flags: u64,
    // CPU time in user mode and kernel mode, in clock ticks.
    pub utime: u64,
    pub stime: u64,
    pub nice: i32,
    pub thread_count: u32,
    pub start_time_ticks: u64,
}

// The fields LPM needs from /proc/<pid>/status.
// Each one is None when its line is missing (test U-02):
// kernel threads, for example, have no VmRSS line.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusFields {
    pub effective_uid: Option<u32>,
    pub tgid: Option<i32>,
    pub rss_kib: Option<u64>,
}

// CPU tick counters from the first line of /proc/stat.
#[derive(Clone, Debug, PartialEq)]
pub struct CpuTotals {
    // All ticks of all CPUs since boot.
    pub total_ticks: u64,
    // The part of total_ticks that was idle (idle + iowait, like htop).
    pub idle_ticks: u64,
}

// The two memory numbers LPM needs from /proc/meminfo, in KiB.
#[derive(Clone, Debug, PartialEq)]
pub struct MemoryTotals {
    pub total_kib: u64,
    pub available_kib: u64,
}

// The three load averages from /proc/loadavg.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadAverages {
    pub load_1: f64,
    pub load_5: f64,
    pub load_15: f64,
}

// Lists the PIDs of all processes: the folders in /proc whose names are
// numbers. Needed as the starting point of the process list (FR-01).
pub fn list_pids() -> Vec<i32> {
    let mut pids = Vec::new();
    let entries = match fs::read_dir("/proc") {
        Ok(entries) => entries,
        Err(_) => return pids,
    };
    for entry in entries {
        // An entry can fail if the process exits while we read; skip it.
        if let Ok(entry) = entry {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if let Ok(pid) = file_name.parse::<i32>() {
                pids.push(pid);
            }
        }
    }
    pids
}

// Reads a whole file as text. Bytes that are not valid UTF-8 are replaced
// instead of failing (SEC-02, test U-03), because process names can
// contain any bytes. Returns an error message instead of crashing (NFR-03).
pub fn read_text_file(path: String) -> Result<String, String> {
    match fs::read(&path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).to_string()),
        Err(error) => Err(format!("can't read {}: {}", path, error)),
    }
}

// Parses one /proc/<pid>/stat line (proc_pid_stat(5)).
// The name is inside brackets and may itself contain spaces and ")",
// so we split at the LAST ")" (T-014). After that the fields are
// separated by single spaces.
pub fn parse_stat(text: String) -> Result<StatFields, String> {
    let open_bracket = match text.find('(') {
        Some(position) => position,
        None => return Err(String::from("stat: no '(' found")),
    };
    let close_bracket = match text.rfind(')') {
        Some(position) => position,
        None => return Err(String::from("stat: no ')' found")),
    };
    if close_bracket < open_bracket {
        return Err(String::from("stat: ')' comes before '('"));
    }

    let pid_text = text[..open_bracket].trim();
    let pid = match pid_text.parse::<i32>() {
        Ok(pid) => pid,
        Err(_) => return Err(format!("stat: bad pid '{}'", pid_text)),
    };
    let name = text[open_bracket + 1..close_bracket].to_string();

    // Everything after ")" starts with field 3 (state), so field N of the
    // man page is at index N - 3 in this list.
    let mut fields: Vec<String> = Vec::new();
    for field in text[close_bracket + 1..].split_whitespace() {
        fields.push(field.to_string());
    }
    // We need up to field 22 (start time), which is index 19.
    if fields.len() < 20 {
        return Err(format!("stat: only {} fields after the name", fields.len()));
    }

    let state = match fields[0].chars().next() {
        Some(letter) => letter,
        None => return Err(String::from("stat: empty state")),
    };

    // The ? after each call returns the error early if a field isn't a number.
    Ok(StatFields {
        pid,
        name,
        state,
        ppid: parse_i32_field(fields[1].clone())?,
        flags: parse_u64_field(fields[6].clone())?,
        utime: parse_u64_field(fields[11].clone())?,
        stime: parse_u64_field(fields[12].clone())?,
        nice: parse_i32_field(fields[16].clone())?,
        thread_count: parse_u32_field(fields[17].clone())?,
        start_time_ticks: parse_u64_field(fields[19].clone())?,
    })
}

// The next three functions turn one stat field into a number, or return an
// error message instead of panicking. One per number type, because we
// don't write our own generics (CLAUDE.md §4).
fn parse_i32_field(text: String) -> Result<i32, String> {
    match text.parse::<i32>() {
        Ok(value) => Ok(value),
        Err(_) => Err(format!("stat: bad number '{}'", text)),
    }
}

fn parse_u32_field(text: String) -> Result<u32, String> {
    match text.parse::<u32>() {
        Ok(value) => Ok(value),
        Err(_) => Err(format!("stat: bad number '{}'", text)),
    }
}

fn parse_u64_field(text: String) -> Result<u64, String> {
    match text.parse::<u64>() {
        Ok(value) => Ok(value),
        Err(_) => Err(format!("stat: bad number '{}'", text)),
    }
}

// Parses /proc/<pid>/status ("Key:<tab>value" lines, proc_pid_status(5)).
// Needed for the user (Uid), the thread check (Tgid) and memory (VmRSS).
pub fn parse_status(text: String) -> StatusFields {
    let mut status = StatusFields {
        effective_uid: None,
        tgid: None,
        rss_kib: None,
    };
    for line in text.lines() {
        // The values after the key, split on spaces and tabs.
        let mut values: Vec<String> = Vec::new();
        for value in line.split_whitespace() {
            values.push(value.to_string());
        }
        if values.len() < 2 {
            continue;
        }
        if values[0] == "Uid:" {
            // "Uid: real effective saved filesystem": we want the effective
            // one, like pgrep -u (Q-026 proposal).
            if values.len() >= 3 {
                status.effective_uid = values[2].parse::<u32>().ok();
            }
        } else if values[0] == "Tgid:" {
            status.tgid = values[1].parse::<i32>().ok();
        } else if values[0] == "VmRSS:" {
            // "VmRSS: 1234 kB"
            status.rss_kib = values[1].parse::<u64>().ok();
        }
    }
    status
}

// Turns the raw bytes of /proc/<pid>/cmdline into one line of text.
// The arguments are separated by NUL bytes; we show them separated by
// spaces, like ps. Kernel threads and zombies have an empty command line.
pub fn parse_cmdline(bytes: Vec<u8>) -> String {
    let text = String::from_utf8_lossy(&bytes).to_string();
    let mut arguments: Vec<String> = Vec::new();
    for argument in text.split('\0') {
        if !argument.is_empty() {
            arguments.push(argument.to_string());
        }
    }
    arguments.join(" ")
}

// Reads everything /proc knows about one process and puts it in a
// ProcessInfo (FR-01). Returns None if the process vanished or its stat
// file can't be read: the caller just skips it (NFR-03).
//
// Fields that need data from outside this process are left empty here and
// filled in by the sampler: user_name, memory_percent and
// cpu_percent_per_core.
pub fn read_process(pid: i32) -> Option<ProcessInfo> {
    let stat_text = match read_text_file(format!("/proc/{}/stat", pid)) {
        Ok(text) => text,
        Err(_) => return None,
    };
    let stat = match parse_stat(stat_text) {
        Ok(stat) => stat,
        Err(_) => return None,
    };

    // status and cmdline are optional: if they can't be read we still
    // show the process, with "-" for the missing parts.
    let status = match read_text_file(format!("/proc/{}/status", pid)) {
        Ok(text) => parse_status(text),
        Err(_) => StatusFields {
            effective_uid: None,
            tgid: None,
            rss_kib: None,
        },
    };
    let cmdline = match fs::read(format!("/proc/{}/cmdline", pid)) {
        Ok(bytes) => parse_cmdline(bytes),
        Err(_) => String::new(),
    };

    Some(ProcessInfo {
        pid: stat.pid,
        ppid: stat.ppid,
        start_time_ticks: stat.start_time_ticks,
        name: stat.name,
        cmdline,
        state: stat.state,
        // u32::MAX marks "unknown"; the user column then shows "-".
        effective_uid: status.effective_uid.unwrap_or(u32::MAX),
        user_name: String::new(),
        nice: stat.nice,
        thread_count: stat.thread_count,
        // Kernel threads have no VmRSS line: they use no user memory.
        rss_kib: status.rss_kib.unwrap_or(0),
        memory_percent: 0.0,
        cpu_percent_per_core: None,
        cpu_ticks: stat.utime + stat.stime,
        is_kernel_thread: is_kernel_thread_flag(stat.flags),
    })
}

// True when the PF_KTHREAD bit is set in the stat flags field (K-032).
fn is_kernel_thread_flag(flags: u64) -> bool {
    flags & PF_KTHREAD != 0
}

// Reads the (pid, start time, name) that names one exact process.
// Person B's signal flow uses it to check that a PID still belongs to the
// process the user saw (architecture §4.1 step 5).
pub fn read_process_identity(pid: i32) -> Result<ProcessIdentity, String> {
    let stat_text = read_text_file(format!("/proc/{}/stat", pid))?;
    let stat = parse_stat(stat_text)?;
    Ok(ProcessIdentity {
        pid: stat.pid,
        start_time_ticks: stat.start_time_ticks,
        name: stat.name,
    })
}

// Lists the thread IDs of a process: the folders in /proc/<pid>/task.
// Person B's renice changes every thread (FR-08, K-010).
pub fn list_thread_ids(pid: i32) -> Vec<i32> {
    let mut thread_ids = Vec::new();
    let entries = match fs::read_dir(format!("/proc/{}/task", pid)) {
        Ok(entries) => entries,
        Err(_) => return thread_ids,
    };
    for entry in entries {
        if let Ok(entry) = entry {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if let Ok(thread_id) = file_name.parse::<i32>() {
                thread_ids.push(thread_id);
            }
        }
    }
    thread_ids.sort();
    thread_ids
}

// Reads the start time of one thread. Person B's renice reads it before
// and after changing the thread, to prove it changed the right one
// (architecture §4.2).
pub fn read_thread_start_time(pid: i32, thread_id: i32) -> Result<u64, String> {
    let path = format!("/proc/{}/task/{}/stat", pid, thread_id);
    let stat_text = read_text_file(path)?;
    let stat = parse_stat(stat_text)?;
    Ok(stat.start_time_ticks)
}

// Parses the first line of /proc/stat:
// "cpu  user nice system idle iowait irq softirq steal guest guest_nice"
// The total is the first eight numbers. guest and guest_nice are left out
// because the kernel already counts them inside user and nice.
// Idle is idle + iowait, like htop. Needed for CPU % (sampler, FR-09).
pub fn parse_cpu_totals(text: String) -> Result<CpuTotals, String> {
    let first_line = match text.lines().next() {
        Some(line) => line,
        None => return Err(String::from("/proc/stat is empty")),
    };
    let mut parts: Vec<String> = Vec::new();
    for part in first_line.split_whitespace() {
        parts.push(part.to_string());
    }
    if parts.len() < 9 || parts[0] != "cpu" {
        return Err(format!(
            "/proc/stat: unexpected first line '{}'",
            first_line
        ));
    }

    // parts[1] to parts[8] are user, nice, system, idle, iowait, irq,
    // softirq and steal.
    let mut numbers: Vec<u64> = Vec::new();
    for index in 1..9 {
        match parts[index].parse::<u64>() {
            Ok(number) => numbers.push(number),
            Err(_) => return Err(format!("/proc/stat: bad number '{}'", parts[index])),
        }
    }

    let mut total_ticks = 0;
    for number in &numbers {
        total_ticks += number;
    }
    let idle_ticks = numbers[3] + numbers[4];
    Ok(CpuTotals {
        total_ticks,
        idle_ticks,
    })
}

// Counts the CPUs: the "cpu0", "cpu1", ... lines in /proc/stat.
// Needed for per-core CPU % and the whole-machine switch (K-009).
pub fn count_cpus(text: String) -> u32 {
    let mut count = 0;
    for line in text.lines() {
        // "cpu" followed by a digit; the plain "cpu" line is the total.
        if line.starts_with("cpu") && line.len() > 3 {
            let fourth_character = line.as_bytes()[3];
            if fourth_character.is_ascii_digit() {
                count += 1;
            }
        }
    }
    count
}

// Parses MemTotal and MemAvailable from /proc/meminfo (both in kB).
// Needed for memory % (FR-01) and the summary (FR-09).
pub fn parse_meminfo(text: String) -> Result<MemoryTotals, String> {
    let mut total_kib: Option<u64> = None;
    let mut available_kib: Option<u64> = None;
    for line in text.lines() {
        let mut parts: Vec<String> = Vec::new();
        for part in line.split_whitespace() {
            parts.push(part.to_string());
        }
        if parts.len() < 2 {
            continue;
        }
        if parts[0] == "MemTotal:" {
            total_kib = parts[1].parse::<u64>().ok();
        } else if parts[0] == "MemAvailable:" {
            available_kib = parts[1].parse::<u64>().ok();
        }
    }
    match (total_kib, available_kib) {
        (Some(total_kib), Some(available_kib)) => Ok(MemoryTotals {
            total_kib,
            available_kib,
        }),
        _ => Err(String::from(
            "/proc/meminfo: MemTotal or MemAvailable missing",
        )),
    }
}

// Parses the first three numbers of /proc/loadavg, e.g.
// "0.52 0.58 0.59 2/1234 5678". Needed for the summary (FR-09).
pub fn parse_loadavg(text: String) -> Result<LoadAverages, String> {
    let mut numbers: Vec<f64> = Vec::new();
    for part in text.split_whitespace() {
        if numbers.len() == 3 {
            break;
        }
        match part.parse::<f64>() {
            Ok(number) => numbers.push(number),
            Err(_) => return Err(format!("/proc/loadavg: bad number '{}'", part)),
        }
    }
    if numbers.len() < 3 {
        return Err(String::from("/proc/loadavg: fewer than 3 numbers"));
    }
    Ok(LoadAverages {
        load_1: numbers[0],
        load_5: numbers[1],
        load_15: numbers[2],
    })
}

// Parses the first number of /proc/uptime: seconds since boot, e.g.
// "12345.67 54321.00". Needed for the summary (FR-09) and the lifetime
// CPU % in `lpm list` (K-036).
pub fn parse_uptime(text: String) -> Result<f64, String> {
    match text.split_whitespace().next() {
        Some(first) => match first.parse::<f64>() {
            Ok(seconds) => Ok(seconds),
            Err(_) => Err(format!("/proc/uptime: bad number '{}'", first)),
        },
        None => Err(String::from("/proc/uptime is empty")),
    }
}

// Counts the open files of a process (entries in /proc/<pid>/fd).
// None when the folder can't be read, which is normal for other users'
// processes; it is shown as "-" (FR-05).
pub fn count_open_files(pid: i32) -> Option<u32> {
    let entries = match fs::read_dir(format!("/proc/{}/fd", pid)) {
        Ok(entries) => entries,
        Err(_) => return None,
    };
    let mut count = 0;
    for _entry in entries {
        count += 1;
    }
    Some(count)
}

// Finds the cgroup v2 path in /proc/<pid>/cgroup. On cgroup v2 the line
// looks like "0::/user.slice/user-1000.slice/session-2.scope".
// None when there is no v2 line (FR-17 only needs v2, NFR-01).
pub fn parse_cgroup(text: String) -> Option<String> {
    for line in text.lines() {
        if let Some(path) = line.strip_prefix("0::") {
            return Some(path.to_string());
        }
    }
    None
}

// Reads the cgroup v2 limit files for a cgroup path, read-only (FR-17).
// A file that is missing (for example memory.max on the root cgroup) is
// simply left out.
pub fn read_cgroup_limits(cgroup_path: String) -> Vec<(String, String)> {
    let mut limits = Vec::new();
    for file_name in CGROUP_LIMIT_FILES {
        let path = format!("/sys/fs/cgroup{}/{}", cgroup_path, file_name);
        if let Ok(text) = read_text_file(path) {
            limits.push((file_name.to_string(), text.trim().to_string()));
        }
    }
    limits
}

// Collects everything the details view shows for one process (FR-05,
// FR-17). The children come from the process list, so the caller passes
// them in (process_view::find_children). None if the process vanished.
pub fn read_process_details(pid: i32, children: Vec<i32>) -> Option<ProcessDetails> {
    let info = read_process(pid)?;

    let mut status_lines = Vec::new();
    if let Ok(text) = read_text_file(format!("/proc/{}/status", pid)) {
        for line in text.lines() {
            status_lines.push(line.to_string());
        }
    }

    let cgroup_path = match read_text_file(format!("/proc/{}/cgroup", pid)) {
        Ok(text) => parse_cgroup(text),
        Err(_) => None,
    };
    let cgroup_limits = match cgroup_path.clone() {
        Some(path) => read_cgroup_limits(path),
        None => Vec::new(),
    };

    Some(ProcessDetails {
        info,
        status_lines,
        children,
        cgroup_path,
        cgroup_limits,
        open_file_count: count_open_files(pid),
        thread_ids: list_thread_ids(pid),
    })
}

// Unit tests U-01 to U-03 (design/test-spec.md). They use text copied from
// real /proc files, so they run on any computer with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    // A real stat line of `sleep 1000` (fields 1 to 52).
    const SLEEP_STAT: &str = "4321 (sleep) S 1200 4321 1200 34816 4321 4194304 \
        98 0 0 0 7 3 0 0 20 5 1 0 987654 5726208 128 18446744073709551615 \
        1 1 0 0 0 0 0 0 0 0 0 0 17 2 0 0 0 0 0 0 0 0 0 0 0 0 0";

    #[test]
    fn stat_normal_line() {
        let stat = parse_stat(SLEEP_STAT.to_string()).unwrap();
        assert_eq!(stat.pid, 4321);
        assert_eq!(stat.name, "sleep");
        assert_eq!(stat.state, 'S');
        assert_eq!(stat.ppid, 1200);
        assert_eq!(stat.flags, 4194304);
        assert_eq!(stat.utime, 7);
        assert_eq!(stat.stime, 3);
        assert_eq!(stat.nice, 5);
        assert_eq!(stat.thread_count, 1);
        assert_eq!(stat.start_time_ticks, 987654);
    }

    #[test]
    fn stat_name_with_spaces_and_brackets() {
        // The WEIRD test process: a program named "a) b (c".
        let line = SLEEP_STAT.replace("(sleep)", "(a) b (c)");
        let stat = parse_stat(line).unwrap();
        assert_eq!(stat.name, "a) b (c");
        assert_eq!(stat.state, 'S');
        assert_eq!(stat.start_time_ticks, 987654);
    }

    #[test]
    fn stat_negative_nice() {
        let line = SLEEP_STAT.replace(" 20 5 1 ", " 20 -20 1 ");
        let stat = parse_stat(line).unwrap();
        assert_eq!(stat.nice, -20);
    }

    #[test]
    fn stat_bad_text_is_an_error_not_a_panic() {
        assert!(parse_stat(String::new()).is_err());
        assert!(parse_stat("garbage".to_string()).is_err());
        assert!(parse_stat("12 (name) S 1 2 3".to_string()).is_err());
        assert!(parse_stat("x (name) S".to_string()).is_err());
        assert!(parse_stat(") 12 (".to_string()).is_err());
    }

    #[test]
    fn kernel_thread_flag() {
        // kthreadd's flags: PF_KTHREAD is set.
        assert!(is_kernel_thread_flag(2129984));
        // The sleep process above: not a kernel thread.
        assert!(!is_kernel_thread_flag(4194304));
    }

    #[test]
    fn status_reads_uid_tgid_and_rss() {
        let text = "Name:\tsleep\nTgid:\t4321\nPid:\t4321\n\
                    Uid:\t1000\t1001\t1000\t1000\nVmRSS:\t     512 kB\n";
        let status = parse_status(text.to_string());
        assert_eq!(status.effective_uid, Some(1001));
        assert_eq!(status.tgid, Some(4321));
        assert_eq!(status.rss_kib, Some(512));
    }

    #[test]
    fn status_missing_keys_are_none() {
        // A kernel thread has no VmRSS line.
        let text = "Name:\tkthreadd\nTgid:\t2\nUid:\t0\t0\t0\t0\n";
        let status = parse_status(text.to_string());
        assert_eq!(status.rss_kib, None);
        assert_eq!(parse_status(String::new()).tgid, None);
    }

    #[test]
    fn cmdline_joins_arguments_with_spaces() {
        let bytes = b"sleep\x001000\x00".to_vec();
        assert_eq!(parse_cmdline(bytes), "sleep 1000");
        assert_eq!(parse_cmdline(Vec::new()), "");
    }

    #[test]
    fn invalid_utf8_is_converted_not_rejected() {
        // 0xFF is never valid UTF-8 (test U-03).
        let bytes = vec![b'a', 0xFF, b'b', 0];
        assert_eq!(parse_cmdline(bytes), "a\u{FFFD}b");
    }

    #[test]
    fn cpu_totals_and_count() {
        let text = "cpu  100 5 50 800 20 3 2 0 7 0\n\
                    cpu0 50 2 25 400 10 1 1 0 3 0\n\
                    cpu1 50 3 25 400 10 2 1 0 4 0\n\
                    intr 12345\n";
        let totals = parse_cpu_totals(text.to_string()).unwrap();
        // 100 + 5 + 50 + 800 + 20 + 3 + 2 + 0 (guest columns not counted)
        assert_eq!(totals.total_ticks, 980);
        // idle 800 + iowait 20
        assert_eq!(totals.idle_ticks, 820);
        assert_eq!(count_cpus(text.to_string()), 2);
        assert!(parse_cpu_totals("intr 1".to_string()).is_err());
    }

    #[test]
    fn meminfo_total_and_available() {
        let text = "MemTotal:       16000000 kB\nMemFree:  1000 kB\n\
                    MemAvailable:   8000000 kB\n";
        let memory = parse_meminfo(text.to_string()).unwrap();
        assert_eq!(memory.total_kib, 16000000);
        assert_eq!(memory.available_kib, 8000000);
        assert!(parse_meminfo("MemTotal: 5 kB\n".to_string()).is_err());
    }

    #[test]
    fn loadavg_and_uptime() {
        let load = parse_loadavg("0.52 0.58 0.59 2/1234 5678\n".to_string()).unwrap();
        assert_eq!(load.load_1, 0.52);
        assert_eq!(load.load_15, 0.59);
        assert!(parse_loadavg("0.5".to_string()).is_err());
        assert_eq!(
            parse_uptime("12345.67 54321.00\n".to_string()),
            Ok(12345.67)
        );
        assert!(parse_uptime(String::new()).is_err());
    }

    #[test]
    fn cgroup_v2_path() {
        let text = "0::/user.slice/user-1000.slice/session-2.scope\n";
        assert_eq!(
            parse_cgroup(text.to_string()),
            Some(String::from("/user.slice/user-1000.slice/session-2.scope"))
        );
        // cgroup v1 only: no "0::" line.
        assert_eq!(parse_cgroup("4:memory:/user.slice\n".to_string()), None);
    }
}
