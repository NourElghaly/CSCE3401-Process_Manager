// model.rs
//
// The plain structs and enums that every other module uses.
// This file holds data only, no functions, so Person A and Person B
// agree on one shape for a process, a snapshot and the view settings.
// See structure.md ("model.rs structs") and design/architecture.md §2.

use serde::Serialize;

// Exit codes of every lpm subcommand, the same as pgrep(1) (ADR-012,
// constants.md EXIT_CODE_*). Shared by Person A's and Person B's commands.
// 0: done, or something matched.
pub const EXIT_SUCCESS: i32 = 0;
// 1: nothing matched, or nothing could be done.
pub const EXIT_NO_MATCH: i32 = 1;
// 2: the command line was wrong (usage error).
pub const EXIT_USAGE: i32 = 2;
// 3: a fatal error, for example /proc can't be read.
pub const EXIT_FATAL: i32 = 3;

// The three things that together name one exact process.
// A PID alone is not enough, because the kernel reuses PIDs after a
// process exits. The start time (in clock ticks since boot) is different
// for every process that ever used that PID, so (pid, start time) is unique.
// Used by the sampler (SEC-03), the TUI/GUI selection (SEC-01) and
// Person B's signal checks.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessIdentity {
    pub pid: i32,
    pub start_time_ticks: u64,
    pub name: String,
}

// Everything LPM shows about one process in the list (FR-01).
// Serialize lets serde_json turn it into JSON for export (FR-19).
#[derive(Clone, Debug, Serialize)]
pub struct ProcessInfo {
    pub pid: i32,
    // Parent process ID; used to build the tree (FR-04).
    pub ppid: i32,
    // Field 22 of /proc/<pid>/stat; part of the identity.
    pub start_time_ticks: u64,
    // Short kernel name ("comm"), at most 15 characters.
    pub name: String,
    // Full command line; empty for kernel threads and zombies.
    pub cmdline: String,
    // One letter: R, S, D, T, t, Z, X or I (see project.md §1).
    pub state: char,
    pub effective_uid: u32,
    pub user_name: String,
    // -20 (highest priority) to 19 (lowest).
    pub nice: i32,
    pub thread_count: u32,
    // Resident memory in KiB, from VmRSS in /proc/<pid>/status.
    pub rss_kib: u64,
    // rss_kib as a percent of total memory.
    pub memory_percent: f64,
    // CPU % in the per-core convention (K-013). None until the sampler
    // has two readings to compare, shown as "-".
    pub cpu_percent_per_core: Option<f64>,
    // utime + stime: CPU time used so far, in clock ticks.
    // The sampler compares this between two readings.
    pub cpu_ticks: u64,
    // True when the PF_KTHREAD flag is set (K-032). Hidden by default (K-011).
    pub is_kernel_thread: bool,
}

// System-wide totals for the summary (FR-09).
#[derive(Clone, Debug)]
pub struct SystemInfo {
    // None on the first reading, like a process's CPU %.
    pub cpu_percent: Option<f64>,
    pub cpu_count: u32,
    pub memory_total_kib: u64,
    pub memory_available_kib: u64,
    // memory_total_kib - memory_available_kib
    pub memory_used_kib: u64,
    // The three load averages from /proc/loadavg.
    pub load_1: f64,
    pub load_5: f64,
    pub load_15: f64,
    pub uptime_seconds: f64,
    pub process_count: u32,
}

// One complete reading of the system: what the sampler returns each tick.
#[derive(Clone, Debug)]
pub struct Snapshot {
    // Milliseconds since 1970 (UTC), the same format as the audit log.
    pub taken_at_ms: u64,
    pub system: SystemInfo,
    pub processes: Vec<ProcessInfo>,
}

// How CPU % is shown (K-009).
// PerCore: one busy core = 100% (top, htop). WholeMachine: divided by
// the number of cores, so the total is at most 100% (GNOME, btop).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CpuMode {
    PerCore,
    WholeMachine,
}

// The columns the list can be sorted by (FR-02).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SortColumn {
    Pid,
    Ppid,
    User,
    State,
    Nice,
    Cpu,
    Memory,
    Threads,
    Name,
}

// What to keep in the list (FR-03). A field set to None means
// "don't filter on this". All the set fields must match.
#[derive(Clone, Debug)]
pub struct Filter {
    // The name must be exactly this (like pgrep -x).
    pub name_exact: Option<String>,
    // The name or command line must contain this text.
    pub name_contains: Option<String>,
    // User name, or a UID written as a number.
    pub user: Option<String>,
    pub state: Option<char>,
    // False by default: kernel threads are hidden (K-011).
    pub show_kernel_threads: bool,
}

// All the settings that decide what the list looks like.
// The CLI builds one from its flags; the TUI and GUI keep one in the session.
#[derive(Clone, Debug)]
pub struct ViewOptions {
    pub sort_column: SortColumn,
    pub ascending: bool,
    pub filter: Filter,
    // Show the parent/child tree instead of a flat list (FR-04).
    pub tree_mode: bool,
    pub cpu_mode: CpuMode,
}

// One line of the tree view: the process and how far to indent it.
#[derive(Clone, Debug)]
pub struct TreeRow {
    pub process: ProcessInfo,
    // 0 for a root, 1 for its children, and so on.
    pub depth: u32,
}

// Totals for one user or one program name (FR-14).
#[derive(Clone, Debug)]
pub struct GroupTotal {
    // The user name or program name this group is for.
    pub key: String,
    pub process_count: u32,
    pub cpu_percent: f64,
    pub rss_kib: u64,
}

// The extra information shown for one process (FR-05, FR-17).
#[derive(Clone, Debug)]
pub struct ProcessDetails {
    pub info: ProcessInfo,
    // The lines of /proc/<pid>/status, ready to print.
    pub status_lines: Vec<String>,
    // PIDs of the direct children.
    pub children: Vec<i32>,
    // The cgroup v2 path, or None if it can't be read.
    pub cgroup_path: Option<String>,
    // (file name, value) pairs such as ("memory.max", "max"). Read-only.
    pub cgroup_limits: Vec<(String, String)>,
    // None when /proc/<pid>/fd can't be read (shown as "-").
    pub open_file_count: Option<u32>,
    pub thread_ids: Vec<i32>,
}
