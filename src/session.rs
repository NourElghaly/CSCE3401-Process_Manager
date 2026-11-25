// session.rs
//
// The shared state and "tick" of the live views: the TUI (Person A) and
// the GUI (Person B) both use it, so neither has its own copy of the
// logic (K-022). (Person A, architecture §11.8)
//
// One tick = take a snapshot, then rebuild the visible rows with the
// current filter, sort and tree setting, then (Person B) send any SIGKILL
// escalation that is due and read the rule-engine status (hand-over
// contract, architecture §11.11).

use std::time::{Duration, Instant};

use crate::actions::{PendingEscalation, check_pending_escalations, user_context};
use crate::engine_lock::{EngineStatus, read_engine_status};
use crate::model::{
    CpuMode, Filter, ProcessIdentity, ProcessInfo, Snapshot, SortColumn, TreeRow, ViewOptions,
};
use crate::process_view::{apply_filter, build_tree, sort_processes};
use crate::sampler::{Sampler, new_sampler, take_snapshot};
use crate::users::{UserTable, load_user_table};

// REFRESH_INTERVAL: 1.5 s, the default of top and htop (constants.md,
// approved P-017). The user can change it with --interval.
pub const DEFAULT_REFRESH_INTERVAL_MS: u64 = 1500;

// Everything a live view needs between ticks.
// (Not Clone: the pending escalations hold pidfds, which can't be copied.)
#[derive(Debug)]
pub struct InteractiveSession {
    pub sampler: Sampler,
    pub user_table: UserTable,
    // None until the first tick succeeds.
    pub snapshot: Option<Snapshot>,
    pub view_options: ViewOptions,
    // What is on screen, in order. In flat mode every depth is 0.
    pub rows: Vec<TreeRow>,
    // The selected process, by identity, never by row number (SEC-01):
    // rows move between ticks, a row number would then point elsewhere.
    pub selected: Option<ProcessIdentity>,
    // The newest status message (action result or error), shown on the
    // status line. Only one is kept, so memory can't grow (NFR-10).
    pub last_message: Option<String>,
    pub refresh_interval_ms: u64,
    pub last_tick: Option<Instant>,
    // "tui" or "gui": written into the audit log for actions (Person B).
    pub interface_name: String,
    // SIGKILLs that follow a SIGTERM if the process is still alive at
    // their deadline (FR-07). Checked every tick, never by waiting.
    pub pending_escalations: Vec<PendingEscalation>,
    // Whether `lpm watch` is running the rules (FR-15, ADR-006).
    pub engine_status: EngineStatus,
}

// The view the live views start with: sorted by CPU, highest first,
// kernel threads hidden, flat list (htop's defaults).
pub fn default_live_view_options(cpu_mode: CpuMode) -> ViewOptions {
    ViewOptions {
        sort_column: SortColumn::Cpu,
        ascending: false,
        filter: Filter {
            name_exact: None,
            name_contains: None,
            user: None,
            state: None,
            show_kernel_threads: false,
        },
        tree_mode: false,
        cpu_mode,
    }
}

// Creates a session with a fresh sampler and the default view.
pub fn new_session(cpu_mode: CpuMode, refresh_interval_ms: u64) -> InteractiveSession {
    InteractiveSession {
        sampler: new_sampler(),
        user_table: load_user_table(),
        snapshot: None,
        view_options: default_live_view_options(cpu_mode),
        rows: Vec::new(),
        selected: None,
        last_message: None,
        refresh_interval_ms,
        last_tick: None,
        interface_name: String::from("tui"),
        pending_escalations: Vec::new(),
        engine_status: EngineStatus::NotRunning,
    }
}

// True when the next snapshot should be taken.
pub fn tick_is_due(session: &InteractiveSession, now: Instant) -> bool {
    match session.last_tick {
        Some(last_tick) => {
            now.duration_since(last_tick) >= Duration::from_millis(session.refresh_interval_ms)
        }
        None => true,
    }
}

// How long the live view may wait for a key before the next tick.
pub fn time_until_next_tick(session: &InteractiveSession, now: Instant) -> Duration {
    let interval = Duration::from_millis(session.refresh_interval_ms);
    match session.last_tick {
        Some(last_tick) => interval.saturating_sub(now.duration_since(last_tick)),
        None => Duration::from_millis(0),
    }
}

// One tick: new snapshot, then rebuild the rows. A failed snapshot keeps
// the old data and shows the error instead of crashing (NFR-03).
pub fn run_tick(session: &mut InteractiveSession) {
    session.last_tick = Some(Instant::now());
    match take_snapshot(&mut session.sampler, &session.user_table) {
        Ok(snapshot) => session.snapshot = Some(snapshot),
        Err(error) => add_message(session, format!("could not read /proc: {}", error)),
    }
    rebuild_view(session);

    // Person B: escalations that are due, and the rule-engine status.
    let context = user_context(session.interface_name.as_str());
    let outcomes = check_pending_escalations(&mut session.pending_escalations, &context);
    for outcome in outcomes {
        add_message(session, outcome.message);
    }
    session.engine_status = read_engine_status();
}

// Filter → sort → tree (if on) into session.rows (FR-02, 03, 04).
// Called after every tick and after every change of sort, filter or tree.
pub fn rebuild_view(session: &mut InteractiveSession) {
    let processes = match &session.snapshot {
        Some(snapshot) => snapshot.processes.clone(),
        None => Vec::new(),
    };
    let options = session.view_options.clone();

    let mut visible = apply_filter(&processes, &options.filter);
    sort_processes(&mut visible, options.sort_column, options.ascending);

    if options.tree_mode {
        session.rows = build_tree(&visible);
    } else {
        let mut rows = Vec::new();
        for process in visible {
            rows.push(TreeRow { process, depth: 0 });
        }
        session.rows = rows;
    }

    // Keep the selection if that process is still visible; otherwise
    // select the first row.
    if selected_index(session).is_none() {
        session.selected = None;
        if !session.rows.is_empty() {
            let first = session.rows[0].process.clone();
            session.selected = Some(identity_of(&first));
        }
    }
}

// The position of the selected process in session.rows, if visible.
pub fn selected_index(session: &InteractiveSession) -> Option<usize> {
    let selected = match &session.selected {
        Some(selected) => selected,
        None => return None,
    };
    for (index, row) in session.rows.iter().enumerate() {
        if row.process.pid == selected.pid
            && row.process.start_time_ticks == selected.start_time_ticks
        {
            return Some(index);
        }
    }
    None
}

// The selected process, found by identity (SEC-01).
pub fn selected_process(session: &InteractiveSession) -> Option<ProcessInfo> {
    match selected_index(session) {
        Some(index) => Some(session.rows[index].process.clone()),
        None => None,
    }
}

// Moves the selection up (negative steps) or down, staying inside the
// list, and remembers the new process by identity.
pub fn move_selection(session: &mut InteractiveSession, steps: i32) {
    if session.rows.is_empty() {
        return;
    }
    let current = match selected_index(session) {
        Some(index) => index as i32,
        None => 0,
    };
    let last = session.rows.len() as i32 - 1;
    let mut new_index = current + steps;
    if new_index < 0 {
        new_index = 0;
    }
    if new_index > last {
        new_index = last;
    }
    let process = session.rows[new_index as usize].process.clone();
    session.selected = Some(identity_of(&process));
}

// Selects the first visible process whose name or command line contains
// the text (htop's F3 search). Returns false when nothing matches.
pub fn select_first_match(session: &mut InteractiveSession, text: String) -> bool {
    if text.is_empty() {
        return false;
    }
    for row in &session.rows {
        if row.process.name.contains(text.as_str()) || row.process.cmdline.contains(text.as_str()) {
            session.selected = Some(identity_of(&row.process));
            return true;
        }
    }
    false
}

// Sets the status-line message (action results, errors). It replaces
// the previous one.
pub fn add_message(session: &mut InteractiveSession, text: String) {
    session.last_message = Some(text);
}

// The (pid, start time, name) of a process.
fn identity_of(process: &ProcessInfo) -> ProcessIdentity {
    ProcessIdentity {
        pid: process.pid,
        start_time_ticks: process.start_time_ticks,
        name: process.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SystemInfo;

    fn make_process(pid: i32, cpu: f64) -> ProcessInfo {
        ProcessInfo {
            pid,
            ppid: 1,
            start_time_ticks: pid as u64 * 10,
            name: format!("p{}", pid),
            cmdline: String::new(),
            state: 'S',
            effective_uid: 0,
            user_name: String::from("root"),
            nice: 0,
            thread_count: 1,
            rss_kib: 0,
            memory_percent: 0.0,
            cpu_percent_per_core: Some(cpu),
            cpu_ticks: 0,
            is_kernel_thread: false,
        }
    }

    fn session_with(processes: Vec<ProcessInfo>) -> InteractiveSession {
        let mut session = new_session(CpuMode::PerCore, DEFAULT_REFRESH_INTERVAL_MS);
        session.snapshot = Some(Snapshot {
            taken_at_ms: 0,
            system: SystemInfo {
                cpu_percent: None,
                cpu_count: 1,
                memory_total_kib: 0,
                memory_available_kib: 0,
                memory_used_kib: 0,
                load_1: 0.0,
                load_5: 0.0,
                load_15: 0.0,
                uptime_seconds: 0.0,
                process_count: 0,
            },
            processes,
        });
        rebuild_view(&mut session);
        session
    }

    #[test]
    fn selection_follows_the_process_not_the_row() {
        let mut session = session_with(vec![make_process(1, 10.0), make_process(2, 5.0)]);
        // Sorted by CPU: PID 1 first. Select PID 2.
        move_selection(&mut session, 1);
        assert_eq!(selected_process(&session).unwrap().pid, 2);

        // Next tick PID 2 is busier and moves to the top: still selected.
        session.snapshot.as_mut().unwrap().processes[1].cpu_percent_per_core = Some(50.0);
        rebuild_view(&mut session);
        assert_eq!(selected_index(&session), Some(0));
        assert_eq!(selected_process(&session).unwrap().pid, 2);
    }

    #[test]
    fn selection_stays_inside_the_list_and_search_works() {
        let mut session = session_with(vec![make_process(1, 10.0), make_process(2, 5.0)]);
        move_selection(&mut session, 100);
        assert_eq!(selected_process(&session).unwrap().pid, 2);
        move_selection(&mut session, -100);
        assert_eq!(selected_process(&session).unwrap().pid, 1);
        assert!(select_first_match(&mut session, String::from("p2")));
        assert_eq!(selected_process(&session).unwrap().pid, 2);
        assert!(!select_first_match(&mut session, String::from("nothing")));
    }

    #[test]
    fn newest_message_replaces_the_old_one() {
        let mut session = session_with(Vec::new());
        add_message(&mut session, String::from("first"));
        add_message(&mut session, String::from("second"));
        assert_eq!(session.last_message, Some(String::from("second")));
    }

    #[test]
    fn ticks_are_due_after_the_interval() {
        let mut session = session_with(Vec::new());
        let now = Instant::now();
        assert!(tick_is_due(&session, now));
        session.last_tick = Some(now);
        assert!(!tick_is_due(&session, now));
        let later = now + Duration::from_millis(DEFAULT_REFRESH_INTERVAL_MS);
        assert!(tick_is_due(&session, later));
        assert_eq!(
            time_until_next_tick(&session, later),
            Duration::from_millis(0)
        );
    }
}
