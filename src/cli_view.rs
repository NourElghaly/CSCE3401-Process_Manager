// cli_view.rs
//
// Person A's command-line subcommands (FR-10, architecture §11.10):
//   lpm list | tree | info <pid> | summary | groups | export | record |
//   history <file> | top
// Each run_* function gets the arguments after the subcommand name and
// returns an exit code (pgrep's codes, model.rs).
//
// Output is written with writeln! and every error is checked: if the
// reader closed the pipe (`lpm list | head`) we stop quietly instead of
// crashing (SEC-13).

use std::io::{Result as IoResult, Stdout, Write, stdout};

use crate::export::{processes_to_csv, processes_to_json};
use crate::format::{
    command_text, format_cpu, format_kib, format_percent, format_uptime, make_printable,
    state_description,
};
use crate::history::{HistorySummary, parse_history_text, record_samples, summarize_history};
use crate::model::{
    CpuMode, EXIT_FATAL, EXIT_NO_MATCH, EXIT_SUCCESS, EXIT_USAGE, Filter, GroupTotal,
    ProcessDetails, ProcessInfo, Snapshot, SortColumn, TreeRow, ViewOptions,
};
use crate::proc_reader::{CpuTotals, parse_cpu_totals, read_process_details, read_text_file};
use crate::process_view::{
    apply_filter, build_tree, find_children, group_by_name, group_by_user, sort_processes,
};
use crate::sampler::{
    apply_lifetime_cpu_percent, compute_system_cpu_percent, new_sampler, take_snapshot,
};
use crate::session::DEFAULT_REFRESH_INTERVAL_MS;
use crate::tui::run_tui;
use crate::users::load_user_table;

// `lpm list`: one snapshot of all processes, like ps (FR-01, FR-10).
// CPU % is the lifetime average, like ps (K-036).
pub fn run_list(args: Vec<String>) -> i32 {
    run_list_or_tree(args, false)
}

// `lpm tree`: the same, as a parent/child tree (FR-04).
pub fn run_tree(args: Vec<String>) -> i32 {
    run_list_or_tree(args, true)
}

// Shared body of `list` and `tree`; only the layout differs.
fn run_list_or_tree(args: Vec<String>, tree_mode: bool) -> i32 {
    let command_name = if tree_mode { "tree" } else { "list" };
    if wants_help(&args) {
        print_view_help(command_name.to_string());
        return EXIT_SUCCESS;
    }
    let (mut options, leftover) = match parse_view_options(args, default_cli_view_options()) {
        Ok(result) => result,
        Err(message) => return usage_error(command_name, message),
    };
    if !leftover.is_empty() {
        return usage_error(
            command_name,
            format!("unexpected argument '{}'", leftover[0]),
        );
    }
    options.tree_mode = tree_mode;

    let snapshot = match one_snapshot() {
        Ok(snapshot) => snapshot,
        Err(message) => return fatal_error(message),
    };
    let rows = visible_rows(&snapshot.processes, &options);
    let mut out = stdout();
    let _ = print_process_table(&mut out, &rows, options.cpu_mode, snapshot.system.cpu_count);
    if rows.is_empty() {
        EXIT_NO_MATCH
    } else {
        EXIT_SUCCESS
    }
}

// `lpm info <pid>`: everything about one process (FR-05, FR-17).
pub fn run_info(args: Vec<String>) -> i32 {
    if wants_help(&args) {
        print_view_help(String::from("info"));
        return EXIT_SUCCESS;
    }
    let (options, leftover) = match parse_view_options(args, default_cli_view_options()) {
        Ok(result) => result,
        Err(message) => return usage_error("info", message),
    };
    if leftover.len() != 1 {
        return usage_error("info", String::from("give exactly one PID"));
    }
    let pid = match parse_pid(leftover[0].clone()) {
        Ok(pid) => pid,
        Err(message) => return usage_error("info", message),
    };

    let snapshot = match one_snapshot() {
        Ok(snapshot) => snapshot,
        Err(message) => return fatal_error(message),
    };
    let mut from_snapshot: Option<ProcessInfo> = None;
    for process in &snapshot.processes {
        if process.pid == pid {
            from_snapshot = Some(process.clone());
        }
    }
    let process = match from_snapshot {
        Some(process) => process,
        None => {
            eprintln!("lpm info: no process with PID {}", pid);
            return EXIT_NO_MATCH;
        }
    };
    let children = find_children(&snapshot.processes, pid);
    let mut details = match read_process_details(pid, children) {
        Some(details) => details,
        None => {
            eprintln!("lpm info: process {} has exited", pid);
            return EXIT_NO_MATCH;
        }
    };
    // The fields the sampler filled in (K-046).
    details.info.user_name = process.user_name.clone();
    details.info.memory_percent = process.memory_percent;
    details.info.cpu_percent_per_core = process.cpu_percent_per_core;

    let mut out = stdout();
    let _ = print_details(
        &mut out,
        &details,
        options.cpu_mode,
        snapshot.system.cpu_count,
    );
    EXIT_SUCCESS
}

// `lpm summary`: system totals (FR-09). CPU % is the average since boot,
// because one reading can't give a current value (same reason as K-036;
// vmstat's first line works the same way).
pub fn run_summary(args: Vec<String>) -> i32 {
    if wants_help(&args) {
        print_view_help(String::from("summary"));
        return EXIT_SUCCESS;
    }
    if !args.is_empty() {
        return usage_error("summary", format!("unexpected argument '{}'", args[0]));
    }
    let snapshot = match one_snapshot() {
        Ok(snapshot) => snapshot,
        Err(message) => return fatal_error(message),
    };
    let cpu_since_boot = match read_text_file(String::from("/proc/stat")) {
        Ok(text) => match parse_cpu_totals(text) {
            Ok(totals) => {
                let at_boot = CpuTotals {
                    total_ticks: 0,
                    idle_ticks: 0,
                };
                compute_system_cpu_percent(at_boot, totals)
            }
            Err(_) => None,
        },
        Err(_) => None,
    };
    let mut out = stdout();
    let _ = print_summary(&mut out, &snapshot, cpu_since_boot);
    EXIT_SUCCESS
}

// `lpm groups [--by user|name]`: totals per user or program (FR-14).
pub fn run_groups(args: Vec<String>) -> i32 {
    if wants_help(&args) {
        print_view_help(String::from("groups"));
        return EXIT_SUCCESS;
    }
    let (options, leftover) = match parse_view_options(args, default_cli_view_options()) {
        Ok(result) => result,
        Err(message) => return usage_error("groups", message),
    };
    // --by is the only extra flag.
    let mut by_user = true;
    let mut index = 0;
    while index < leftover.len() {
        if leftover[index] == "--by" {
            match next_value(&leftover, index) {
                Ok(value) if value == "user" => by_user = true,
                Ok(value) if value == "name" => by_user = false,
                Ok(value) => {
                    return usage_error(
                        "groups",
                        format!("--by must be user or name, not '{}'", value),
                    );
                }
                Err(message) => return usage_error("groups", message),
            }
            index += 2;
        } else {
            return usage_error(
                "groups",
                format!("unexpected argument '{}'", leftover[index]),
            );
        }
    }

    let snapshot = match one_snapshot() {
        Ok(snapshot) => snapshot,
        Err(message) => return fatal_error(message),
    };
    let processes = apply_filter(&snapshot.processes, &options.filter);
    let groups = if by_user {
        group_by_user(&processes)
    } else {
        group_by_name(&processes)
    };
    let mut out = stdout();
    let _ = print_groups(
        &mut out,
        &groups,
        by_user,
        options.cpu_mode,
        snapshot.system.cpu_count,
    );
    if groups.is_empty() {
        EXIT_NO_MATCH
    } else {
        EXIT_SUCCESS
    }
}

// `lpm export --csv | --json`: the process list as data (FR-19).
pub fn run_export(args: Vec<String>) -> i32 {
    if wants_help(&args) {
        print_view_help(String::from("export"));
        return EXIT_SUCCESS;
    }
    let (options, leftover) = match parse_view_options(args, default_cli_view_options()) {
        Ok(result) => result,
        Err(message) => return usage_error("export", message),
    };
    let mut as_csv = false;
    let mut as_json = false;
    for argument in &leftover {
        if argument == "--csv" {
            as_csv = true;
        } else if argument == "--json" {
            as_json = true;
        } else {
            return usage_error("export", format!("unexpected argument '{}'", argument));
        }
    }
    if as_csv == as_json {
        return usage_error(
            "export",
            String::from("give exactly one of --csv or --json"),
        );
    }

    let snapshot = match one_snapshot() {
        Ok(snapshot) => snapshot,
        Err(message) => return fatal_error(message),
    };
    let mut processes = apply_filter(&snapshot.processes, &options.filter);
    sort_processes(&mut processes, options.sort_column, options.ascending);

    let text = if as_csv {
        processes_to_csv(&processes, options.cpu_mode, snapshot.system.cpu_count)
    } else {
        match processes_to_json(&processes) {
            Ok(text) => text,
            Err(message) => return fatal_error(message),
        }
    };
    let mut out = stdout();
    let _ = writeln!(out, "{}", text.trim_end());
    EXIT_SUCCESS
}

// `lpm record [--interval ms] [--count n] [filters]`: write samples to
// standard output as CSV (FR-16). Without --count it runs until Ctrl-C.
pub fn run_record(args: Vec<String>) -> i32 {
    if wants_help(&args) {
        print_view_help(String::from("record"));
        return EXIT_SUCCESS;
    }
    let (options, leftover) = match parse_view_options(args, default_cli_view_options()) {
        Ok(result) => result,
        Err(message) => return usage_error("record", message),
    };
    // HISTORY_SAMPLE_INTERVAL defaults to REFRESH_INTERVAL (constants.md).
    let mut interval_ms = DEFAULT_REFRESH_INTERVAL_MS;
    let mut count: Option<u64> = None;
    let mut index = 0;
    while index < leftover.len() {
        let flag = leftover[index].clone();
        let value = match next_value(&leftover, index) {
            Ok(value) => value,
            Err(_) => return usage_error("record", format!("unexpected argument '{}'", flag)),
        };
        if flag == "--interval" {
            match parse_positive_number(value, "--interval") {
                Ok(number) => interval_ms = number,
                Err(message) => return usage_error("record", message),
            }
        } else if flag == "--count" {
            match parse_positive_number(value, "--count") {
                Ok(number) => count = Some(number),
                Err(message) => return usage_error("record", message),
            }
        } else {
            return usage_error("record", format!("unexpected argument '{}'", flag));
        }
        index += 2;
    }

    let user_table = load_user_table();
    match record_samples(&user_table, &options.filter, interval_ms, count) {
        Ok(()) => EXIT_SUCCESS,
        Err(message) => fatal_error(message),
    }
}

// `lpm history <file>`: min / average / max per process (FR-16).
pub fn run_history(args: Vec<String>) -> i32 {
    if wants_help(&args) {
        print_view_help(String::from("history"));
        return EXIT_SUCCESS;
    }
    if args.len() != 1 {
        return usage_error("history", String::from("give exactly one recording file"));
    }
    let text = match read_text_file(args[0].clone()) {
        Ok(text) => text,
        Err(message) => return fatal_error(message),
    };
    let (rows, bad_lines) = parse_history_text(text);
    if bad_lines > 0 {
        eprintln!(
            "lpm history: skipped {} line(s) that could not be read",
            bad_lines
        );
    }
    let summaries = summarize_history(&rows);

    let mut out = stdout();
    let _ = print_history_summaries(&mut out, &summaries);
    if summaries.is_empty() {
        EXIT_NO_MATCH
    } else {
        EXIT_SUCCESS
    }
}

// `lpm top [--interval ms] [--whole-machine]`: the live view (FR-11).
pub fn run_top(args: Vec<String>) -> i32 {
    if wants_help(&args) {
        print_view_help(String::from("top"));
        return EXIT_SUCCESS;
    }
    let mut cpu_mode = CpuMode::PerCore;
    let mut interval_ms = DEFAULT_REFRESH_INTERVAL_MS;
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--whole-machine" {
            cpu_mode = CpuMode::WholeMachine;
            index += 1;
        } else if args[index] == "--interval" {
            let value = match next_value(&args, index) {
                Ok(value) => value,
                Err(message) => return usage_error("top", message),
            };
            match parse_positive_number(value, "--interval") {
                Ok(number) => interval_ms = number,
                Err(message) => return usage_error("top", message),
            }
            index += 2;
        } else {
            return usage_error("top", format!("unexpected argument '{}'", args[index]));
        }
    }
    match run_tui(cpu_mode, interval_ms) {
        Ok(()) => EXIT_SUCCESS,
        Err(message) => fatal_error(message),
    }
}

// The CLI's default view: all processes sorted by PID, like ps.
fn default_cli_view_options() -> ViewOptions {
    ViewOptions {
        sort_column: SortColumn::Pid,
        ascending: true,
        filter: Filter {
            name_exact: None,
            name_contains: None,
            user: None,
            state: None,
            show_kernel_threads: false,
        },
        tree_mode: false,
        cpu_mode: CpuMode::PerCore,
    }
}

// Reads the view flags shared by the viewing commands (FR-02, FR-03):
//   --sort <column>  --ascending  --descending  --name <exact>
//   --match <text>   --user <name or uid>  --state <letter>
//   --all (show kernel threads)  --whole-machine (CPU convention)
// Arguments it doesn't know are returned in the second value, so each
// command can handle its own extra flags. Bad values are an error (NFR-09).
pub fn parse_view_options(
    args: Vec<String>,
    defaults: ViewOptions,
) -> Result<(ViewOptions, Vec<String>), String> {
    let mut options = defaults;
    let mut leftover = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].clone();
        if argument == "--ascending" {
            options.ascending = true;
        } else if argument == "--descending" {
            options.ascending = false;
        } else if argument == "--all" {
            options.filter.show_kernel_threads = true;
        } else if argument == "--whole-machine" {
            options.cpu_mode = CpuMode::WholeMachine;
        } else if argument == "--sort" {
            options.sort_column = parse_sort_column(next_value(&args, index)?)?;
            index += 1;
        } else if argument == "--name" {
            options.filter.name_exact = Some(next_value(&args, index)?);
            index += 1;
        } else if argument == "--match" {
            options.filter.name_contains = Some(next_value(&args, index)?);
            index += 1;
        } else if argument == "--user" {
            options.filter.user = Some(next_value(&args, index)?);
            index += 1;
        } else if argument == "--state" {
            options.filter.state = Some(parse_state(next_value(&args, index)?)?);
            index += 1;
        } else {
            leftover.push(argument);
        }
        index += 1;
    }
    Ok((options, leftover))
}

// Turns a column name into a SortColumn.
fn parse_sort_column(text: String) -> Result<SortColumn, String> {
    match text.as_str() {
        "pid" => Ok(SortColumn::Pid),
        "ppid" => Ok(SortColumn::Ppid),
        "user" => Ok(SortColumn::User),
        "state" => Ok(SortColumn::State),
        "nice" => Ok(SortColumn::Nice),
        "cpu" => Ok(SortColumn::Cpu),
        "mem" => Ok(SortColumn::Memory),
        "threads" => Ok(SortColumn::Threads),
        "name" => Ok(SortColumn::Name),
        _ => Err(format!(
            "unknown sort column '{}' (use pid, ppid, user, state, nice, cpu, mem, threads or name)",
            text
        )),
    }
}

// Checks a --state value: exactly one of the state letters from
// proc_pid_stat(5).
fn parse_state(text: String) -> Result<char, String> {
    let valid_states = "RSDTtZXI";
    let mut characters = text.chars();
    match (characters.next(), characters.next()) {
        (Some(letter), None) if valid_states.contains(letter) => Ok(letter),
        _ => Err(format!(
            "--state must be one letter of R, S, D, T, t, Z, X, I, not '{}'",
            text
        )),
    }
}

// Checks a PID: a whole number greater than 0 that fits in an i32
// (test U-12: "abc", "-5" and too-large numbers are errors).
pub fn parse_pid(text: String) -> Result<i32, String> {
    match text.parse::<i32>() {
        Ok(pid) if pid > 0 => Ok(pid),
        _ => Err(format!("'{}' is not a valid PID", text)),
    }
}

// Checks a number that must be 1 or more (--interval, --count).
fn parse_positive_number(text: String, flag: &str) -> Result<u64, String> {
    match text.parse::<u64>() {
        Ok(number) if number > 0 => Ok(number),
        _ => Err(format!(
            "{} needs a whole number above 0, not '{}'",
            flag, text
        )),
    }
}

// The value after a flag such as --sort, or an error if it is missing.
fn next_value(args: &Vec<String>, flag_index: usize) -> Result<String, String> {
    if flag_index + 1 < args.len() {
        Ok(args[flag_index + 1].clone())
    } else {
        Err(format!("{} needs a value", args[flag_index]))
    }
}

// True when --help or -h is among the arguments.
fn wants_help(args: &Vec<String>) -> bool {
    for argument in args {
        if argument == "--help" || argument == "-h" {
            return true;
        }
    }
    false
}

// One snapshot with lifetime CPU %, for the commands that run once.
fn one_snapshot() -> Result<Snapshot, String> {
    let user_table = load_user_table();
    let mut sampler = new_sampler();
    let mut snapshot = take_snapshot(&mut sampler, &user_table)?;
    apply_lifetime_cpu_percent(&mut snapshot);
    Ok(snapshot)
}

// Filter → sort → tree (if on), the same steps as session::rebuild_view.
fn visible_rows(processes: &Vec<ProcessInfo>, options: &ViewOptions) -> Vec<TreeRow> {
    let mut visible = apply_filter(processes, &options.filter);
    sort_processes(&mut visible, options.sort_column, options.ascending);
    if options.tree_mode {
        return build_tree(&visible);
    }
    let mut rows = Vec::new();
    for process in visible {
        rows.push(TreeRow { process, depth: 0 });
    }
    rows
}

// Prints a usage error with a hint, and returns exit code 2.
fn usage_error(command_name: &str, message: String) -> i32 {
    eprintln!("lpm {}: {}", command_name, message);
    eprintln!("Try 'lpm {} --help'.", command_name);
    EXIT_USAGE
}

// Prints a fatal error and returns exit code 3.
fn fatal_error(message: String) -> i32 {
    eprintln!("lpm: {}", message);
    EXIT_FATAL
}

// The process table for `list` and `tree`. In tree mode the command is
// indented like ps --forest.
pub fn print_process_table(
    out: &mut Stdout,
    rows: &Vec<TreeRow>,
    cpu_mode: CpuMode,
    cpu_count: u32,
) -> IoResult<()> {
    writeln!(
        out,
        "{:>7} {:>7} {:<10} S {:>3} {:>6} {:>5} {:>7} {:>4} COMMAND",
        "PID", "PPID", "USER", "NI", "CPU%", "MEM%", "RSS", "THR"
    )?;
    for row in rows {
        let process = &row.process;
        let mut command = String::new();
        if row.depth > 0 {
            command.push_str(&"  ".repeat(row.depth as usize));
            command.push_str("\\_ ");
        }
        command.push_str(&command_text(process));
        writeln!(
            out,
            "{:>7} {:>7} {:<10} {} {:>3} {:>6} {:>5.1} {:>7} {:>4} {}",
            process.pid,
            process.ppid,
            make_printable(process.user_name.clone()),
            process.state,
            process.nice,
            format_cpu(process.cpu_percent_per_core, cpu_mode, cpu_count),
            process.memory_percent,
            format_kib(process.rss_kib),
            process.thread_count,
            command
        )?;
    }
    Ok(())
}

// The details of one process for `lpm info` (FR-05, FR-17).
pub fn print_details(
    out: &mut Stdout,
    details: &ProcessDetails,
    cpu_mode: CpuMode,
    cpu_count: u32,
) -> IoResult<()> {
    let info = &details.info;
    writeln!(out, "PID:          {}", info.pid)?;
    writeln!(out, "Name:         {}", make_printable(info.name.clone()))?;
    writeln!(out, "Command:      {}", command_text(info))?;
    writeln!(
        out,
        "State:        {} ({})",
        info.state,
        state_description(info.state)
    )?;
    writeln!(
        out,
        "User:         {}",
        make_printable(info.user_name.clone())
    )?;
    writeln!(out, "Parent PID:   {}", info.ppid)?;
    writeln!(out, "Nice:         {}", info.nice)?;
    writeln!(out, "Threads:      {}", info.thread_count)?;
    writeln!(
        out,
        "Memory:       {} ({:.1}%)",
        format_kib(info.rss_kib),
        info.memory_percent
    )?;
    writeln!(
        out,
        "CPU:          {}% (average since start)",
        format_cpu(info.cpu_percent_per_core, cpu_mode, cpu_count)
    )?;
    let open_files = match details.open_file_count {
        Some(count) => count.to_string(),
        None => String::from("- (not readable)"),
    };
    writeln!(out, "Open files:   {}", open_files)?;
    writeln!(out, "Children:     {}", join_numbers(&details.children))?;
    writeln!(out, "Thread IDs:   {}", join_numbers(&details.thread_ids))?;
    let cgroup = match &details.cgroup_path {
        Some(path) => make_printable(path.clone()),
        None => String::from("-"),
    };
    writeln!(out, "Cgroup:       {}", cgroup)?;
    for (file_name, value) in &details.cgroup_limits {
        writeln!(out, "  {:<12}{}", file_name, make_printable(value.clone()))?;
    }
    writeln!(out)?;
    writeln!(out, "/proc/{}/status:", info.pid)?;
    for line in &details.status_lines {
        writeln!(out, "  {}", make_printable(line.clone()))?;
    }
    Ok(())
}

// "1 2 3", or "-" for an empty list.
fn join_numbers(numbers: &Vec<i32>) -> String {
    if numbers.is_empty() {
        return String::from("-");
    }
    let mut parts = Vec::new();
    for number in numbers {
        parts.push(number.to_string());
    }
    parts.join(" ")
}

// The system summary for `lpm summary` (FR-09).
pub fn print_summary(
    out: &mut Stdout,
    snapshot: &Snapshot,
    cpu_since_boot: Option<f64>,
) -> IoResult<()> {
    let system = &snapshot.system;
    writeln!(out, "Uptime:     {}", format_uptime(system.uptime_seconds))?;
    writeln!(
        out,
        "Load:       {:.2} {:.2} {:.2} (1, 5, 15 minutes)",
        system.load_1, system.load_5, system.load_15
    )?;
    writeln!(
        out,
        "CPU:        {}% busy since boot, {} cores",
        format_percent(cpu_since_boot),
        system.cpu_count
    )?;
    writeln!(
        out,
        "Memory:     {} used, {} available, {} total",
        format_kib(system.memory_used_kib),
        format_kib(system.memory_available_kib),
        format_kib(system.memory_total_kib)
    )?;
    writeln!(out, "Processes:  {}", system.process_count)?;
    Ok(())
}

// The group totals for `lpm groups` (FR-14).
pub fn print_groups(
    out: &mut Stdout,
    groups: &Vec<GroupTotal>,
    by_user: bool,
    cpu_mode: CpuMode,
    cpu_count: u32,
) -> IoResult<()> {
    let key_title = if by_user { "USER" } else { "NAME" };
    writeln!(
        out,
        "{:<16} {:>6} {:>7} {:>8}",
        key_title, "PROCS", "CPU%", "RSS"
    )?;
    for group in groups {
        writeln!(
            out,
            "{:<16} {:>6} {:>7} {:>8}",
            make_printable(group.key.clone()),
            group.process_count,
            format_cpu(Some(group.cpu_percent), cpu_mode, cpu_count),
            format_kib(group.rss_kib)
        )?;
    }
    Ok(())
}

// The min / average / max table for `lpm history` (FR-16).
fn print_history_summaries(out: &mut Stdout, summaries: &Vec<HistorySummary>) -> IoResult<()> {
    writeln!(
        out,
        "{:>7} {:<16} {:>7} {:>20} {:>26}",
        "PID", "NAME", "SAMPLES", "CPU% min/avg/max", "RSS min/avg/max"
    )?;
    for summary in summaries {
        let cpu = format!(
            "{}/{}/{}",
            format_percent(summary.cpu_min),
            format_percent(summary.cpu_average),
            format_percent(summary.cpu_max)
        );
        let rss = format!(
            "{}/{}/{}",
            format_kib(summary.rss_min_kib),
            format_kib(summary.rss_average_kib),
            format_kib(summary.rss_max_kib)
        );
        writeln!(
            out,
            "{:>7} {:<16} {:>7} {:>20} {:>26}",
            summary.pid,
            make_printable(summary.name.clone()),
            summary.sample_count,
            cpu,
            rss
        )?;
    }
    Ok(())
}

// The --help text of each viewing subcommand (FR-10).
pub fn print_view_help(subcommand: String) {
    let filter_help = "Filters and view:\n  \
        --sort <column>   pid, ppid, user, state, nice, cpu, mem, threads, name\n  \
        --ascending / --descending\n  \
        --name <name>     exact process name (like pgrep -x)\n  \
        --match <text>    name or command line contains the text\n  \
        --user <user>     user name or UID\n  \
        --state <letter>  R, S, D, T, t, Z, X or I\n  \
        --all             also show kernel threads\n  \
        --whole-machine   CPU % as a share of all cores (default: per core)";
    let text = match subcommand.as_str() {
        "list" => format!(
            "Usage: lpm list [options]\nList processes, like ps. CPU % is the average since each process started.\n\n{}",
            filter_help
        ),
        "tree" => format!(
            "Usage: lpm tree [options]\nShow processes as a parent/child tree.\n\n{}",
            filter_help
        ),
        "info" => String::from(
            "Usage: lpm info <pid> [--whole-machine]\nShow everything about one process: command, state, memory, children, open files, cgroup.",
        ),
        "summary" => {
            String::from("Usage: lpm summary\nShow uptime, load, CPU, memory and process count.")
        }
        "groups" => format!(
            "Usage: lpm groups [--by user|name] [options]\nShow totals per user (default) or per program name.\n\n{}",
            filter_help
        ),
        "export" => format!(
            "Usage: lpm export --csv|--json [options] > file\nPrint the process list as CSV or JSON. Command lines are included.\nNote: spreadsheet programs may run fields that start with = + - @ as formulas.\n\n{}",
            filter_help
        ),
        "record" => format!(
            "Usage: lpm record [--interval ms] [--count n] [options] > file.csv\nWrite one CSV row per matching process every interval (default {} ms).\nRuns until Ctrl-C if --count is not given.\n\n{}",
            DEFAULT_REFRESH_INTERVAL_MS, filter_help
        ),
        "history" => String::from(
            "Usage: lpm history <file.csv>\nShow min / average / max CPU % and memory per process from a recording.",
        ),
        "top" => format!(
            "Usage: lpm top [--interval ms] [--whole-machine]\nLive process view (refresh every {} ms by default). Keys like htop; q quits.",
            DEFAULT_REFRESH_INTERVAL_MS
        ),
        _ => String::from("No help for this command."),
    };
    println!("{}", text);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_args(text: &str) -> Vec<String> {
        let mut args = Vec::new();
        for word in text.split_whitespace() {
            args.push(word.to_string());
        }
        args
    }

    // Test U-12: bad input gives an error, never a panic.
    #[test]
    fn pid_validation() {
        assert_eq!(parse_pid(String::from("42")), Ok(42));
        assert!(parse_pid(String::from("abc")).is_err());
        assert!(parse_pid(String::from("-5")).is_err());
        assert!(parse_pid(String::from("0")).is_err());
        assert!(parse_pid(String::from("99999999999")).is_err());
    }

    #[test]
    fn view_flags_are_read() {
        let args = to_args("--sort cpu --descending --user alice --state R --all --csv");
        let (options, leftover) = parse_view_options(args, default_cli_view_options()).unwrap();
        assert_eq!(options.sort_column, SortColumn::Cpu);
        assert!(!options.ascending);
        assert_eq!(options.filter.user, Some(String::from("alice")));
        assert_eq!(options.filter.state, Some('R'));
        assert!(options.filter.show_kernel_threads);
        assert_eq!(leftover, vec![String::from("--csv")]);
    }

    #[test]
    fn bad_view_flags_are_errors() {
        assert!(parse_view_options(to_args("--sort colour"), default_cli_view_options()).is_err());
        assert!(parse_view_options(to_args("--state RS"), default_cli_view_options()).is_err());
        assert!(parse_view_options(to_args("--state Q"), default_cli_view_options()).is_err());
        assert!(parse_view_options(to_args("--name"), default_cli_view_options()).is_err());
        assert!(parse_positive_number(String::from("0"), "--count").is_err());
        assert!(parse_positive_number(String::from("x"), "--count").is_err());
    }
}
