// process_view.rs
//
// Turns a list of processes into what the user asked to see: sorted
// (FR-02), filtered (FR-03), as a tree (FR-04), and totals per user or
// program name (FR-14). Also finds a process's children (FR-05, and the
// "N children, not affected" line in Person B's kill preview).
// (Person A, architecture §11.4)
//
// Every function here works on a list it is given and never reads /proc,
// so the CLI, TUI and GUI all get exactly the same result (K-022) and the
// functions can be unit-tested anywhere.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::model::{Filter, GroupTotal, ProcessInfo, SortColumn, TreeRow};

// Sorts the list by one column, ascending or descending (FR-02).
// Processes with no CPU reading yet ("-") always go last, and ties are
// broken by PID so the order never jumps around between ticks (U-06).
pub fn sort_processes(list: &mut Vec<ProcessInfo>, column: SortColumn, ascending: bool) {
    list.sort_by(|a, b| compare_processes(a, b, column, ascending));
}

// The full comparison used by sort_processes: missing CPU values last,
// then the column in the chosen direction, then the PID.
fn compare_processes(
    a: &ProcessInfo,
    b: &ProcessInfo,
    column: SortColumn,
    ascending: bool,
) -> Ordering {
    if column == SortColumn::Cpu {
        match (a.cpu_percent_per_core, b.cpu_percent_per_core) {
            (None, Some(_)) => return Ordering::Greater,
            (Some(_), None) => return Ordering::Less,
            _ => {}
        }
    }
    let mut order = compare_by_column(a, b, column);
    if !ascending {
        order = order.reverse();
    }
    if order == Ordering::Equal {
        order = a.pid.cmp(&b.pid);
    }
    order
}

// Compares two processes on one column, smallest first.
// Numbers are compared as numbers (so 10 comes after 9) and text as text.
pub fn compare_by_column(a: &ProcessInfo, b: &ProcessInfo, column: SortColumn) -> Ordering {
    match column {
        SortColumn::Pid => a.pid.cmp(&b.pid),
        SortColumn::Ppid => a.ppid.cmp(&b.ppid),
        SortColumn::User => a.user_name.cmp(&b.user_name),
        SortColumn::State => a.state.cmp(&b.state),
        SortColumn::Nice => a.nice.cmp(&b.nice),
        SortColumn::Cpu => compare_numbers(
            a.cpu_percent_per_core.unwrap_or(0.0),
            b.cpu_percent_per_core.unwrap_or(0.0),
        ),
        // Memory % is RSS ÷ total, so sorting by RSS gives the same order.
        SortColumn::Memory => a.rss_kib.cmp(&b.rss_kib),
        SortColumn::Threads => a.thread_count.cmp(&b.thread_count),
        SortColumn::Name => a.name.cmp(&b.name),
    }
}

// Compares two decimal numbers. f64 has no plain cmp because of NaN
// ("not a number"); we treat NaN as equal so sorting never panics.
fn compare_numbers(a: f64, b: f64) -> Ordering {
    match a.partial_cmp(&b) {
        Some(order) => order,
        None => Ordering::Equal,
    }
}

// True when the process passes every part of the filter that is set (FR-03).
// Kernel threads are hidden unless the filter says to show them (K-011).
pub fn process_matches_filter(process: &ProcessInfo, filter: &Filter) -> bool {
    if process.is_kernel_thread && !filter.show_kernel_threads {
        return false;
    }
    if let Some(exact_name) = &filter.name_exact {
        if process.name != *exact_name {
            return false;
        }
    }
    if let Some(text) = &filter.name_contains {
        // The command line is checked too, because the kernel cuts names
        // to 15 characters (like pgrep -f).
        if !process.name.contains(text.as_str()) && !process.cmdline.contains(text.as_str()) {
            return false;
        }
    }
    if let Some(user) = &filter.user {
        // The user may be given as a name or as a UID number, like pgrep -u.
        let uid_text = process.effective_uid.to_string();
        if process.user_name != *user && uid_text != *user {
            return false;
        }
    }
    if let Some(state) = filter.state {
        if process.state != state {
            return false;
        }
    }
    true
}

// Returns only the processes that match the filter (FR-03).
pub fn apply_filter(list: &Vec<ProcessInfo>, filter: &Filter) -> Vec<ProcessInfo> {
    let mut kept = Vec::new();
    for process in list {
        if process_matches_filter(process, filter) {
            kept.push(process.clone());
        }
    }
    kept
}

// Builds the tree view (FR-04): each process followed by its children,
// indented one level deeper. Children keep the order of the list they are
// given, so the tree follows the current sort, like htop (K-034).
// A process whose parent is not in the list (filtered out, or PID 0)
// becomes a root (K-035). Every process appears exactly once (U-06).
pub fn build_tree(list: &Vec<ProcessInfo>) -> Vec<TreeRow> {
    // Which PIDs are in the list, and the children of each PID
    // (as positions in the list, in list order).
    let mut pids_in_list: HashSet<i32> = HashSet::new();
    let mut children_of: HashMap<i32, Vec<usize>> = HashMap::new();
    for (index, process) in list.iter().enumerate() {
        pids_in_list.insert(process.pid);
        children_of.entry(process.ppid).or_default().push(index);
    }

    let mut rows: Vec<TreeRow> = Vec::new();
    let mut already_added: HashSet<i32> = HashSet::new();

    // First every root with all its descendants.
    for (index, process) in list.iter().enumerate() {
        let parent_missing = !pids_in_list.contains(&process.ppid);
        let is_own_parent = process.ppid == process.pid;
        if parent_missing || is_own_parent {
            add_with_children(list, index, 0, &children_of, &mut already_added, &mut rows);
        }
    }

    // Anything still missing is part of a parent loop, which the kernel
    // never creates but a broken read could. Add it as a root so no
    // process disappears from the view.
    for (index, process) in list.iter().enumerate() {
        if !already_added.contains(&process.pid) {
            add_with_children(list, index, 0, &children_of, &mut already_added, &mut rows);
        }
    }
    rows
}

// Adds one process and then, one level deeper, each of its children with
// their own children (a depth-first walk). Used only by build_tree.
// already_added stops a process from being added twice.
fn add_with_children(
    list: &Vec<ProcessInfo>,
    index: usize,
    depth: u32,
    children_of: &HashMap<i32, Vec<usize>>,
    already_added: &mut HashSet<i32>,
    rows: &mut Vec<TreeRow>,
) {
    let process = &list[index];
    if already_added.contains(&process.pid) {
        return;
    }
    already_added.insert(process.pid);
    rows.push(TreeRow {
        process: process.clone(),
        depth,
    });

    if let Some(child_indexes) = children_of.get(&process.pid) {
        for child_index in child_indexes {
            add_with_children(
                list,
                *child_index,
                depth + 1,
                children_of,
                already_added,
                rows,
            );
        }
    }
}

// The PIDs of the direct children of one process (FR-05).
// Person B's kill preview shows how many there are ("not affected", K-018).
pub fn find_children(list: &Vec<ProcessInfo>, pid: i32) -> Vec<i32> {
    let mut children = Vec::new();
    for process in list {
        if process.ppid == pid && process.pid != pid {
            children.push(process.pid);
        }
    }
    children
}

// Totals per user (FR-14).
pub fn group_by_user(list: &Vec<ProcessInfo>) -> Vec<GroupTotal> {
    let mut keys = Vec::new();
    for process in list {
        keys.push(process.user_name.clone());
    }
    group_by_keys(list, keys)
}

// Totals per program name (FR-14).
pub fn group_by_name(list: &Vec<ProcessInfo>) -> Vec<GroupTotal> {
    let mut keys = Vec::new();
    for process in list {
        keys.push(process.name.clone());
    }
    group_by_keys(list, keys)
}

// Adds up process count, CPU % and RSS for each key. keys[i] is the group
// of list[i]. The result is sorted by CPU %, highest first (like
// systemd-cgtop), then by key. A process with no CPU reading adds 0.
fn group_by_keys(list: &Vec<ProcessInfo>, keys: Vec<String>) -> Vec<GroupTotal> {
    let mut totals: HashMap<String, GroupTotal> = HashMap::new();
    for (index, process) in list.iter().enumerate() {
        let key = keys[index].clone();
        let total = totals.entry(key.clone()).or_insert(GroupTotal {
            key,
            process_count: 0,
            cpu_percent: 0.0,
            rss_kib: 0,
        });
        total.process_count += 1;
        total.cpu_percent += process.cpu_percent_per_core.unwrap_or(0.0);
        total.rss_kib += process.rss_kib;
    }

    let mut groups: Vec<GroupTotal> = Vec::new();
    for (_key, total) in totals {
        groups.push(total);
    }
    groups.sort_by(|a, b| compare_numbers(b.cpu_percent, a.cpu_percent).then(a.key.cmp(&b.key)));
    groups
}

// Unit test U-06 (design/test-spec.md): sort, filter and tree.
#[cfg(test)]
mod tests {
    use super::*;

    // A process with only the fields the tests care about filled in.
    fn make_process(pid: i32, ppid: i32, name: &str) -> ProcessInfo {
        ProcessInfo {
            pid,
            ppid,
            start_time_ticks: 0,
            name: name.to_string(),
            cmdline: String::new(),
            state: 'S',
            effective_uid: 1000,
            user_name: String::from("alice"),
            nice: 0,
            thread_count: 1,
            rss_kib: 0,
            memory_percent: 0.0,
            cpu_percent_per_core: None,
            cpu_ticks: 0,
            is_kernel_thread: false,
        }
    }

    fn empty_filter() -> Filter {
        Filter {
            name_exact: None,
            name_contains: None,
            user: None,
            state: None,
            show_kernel_threads: false,
        }
    }

    fn pids_of(list: &Vec<ProcessInfo>) -> Vec<i32> {
        let mut pids = Vec::new();
        for process in list {
            pids.push(process.pid);
        }
        pids
    }

    #[test]
    fn numbers_sort_as_numbers_and_ties_by_pid() {
        let mut list = vec![
            make_process(3, 1, "c"),
            make_process(1, 0, "a"),
            make_process(2, 1, "b"),
        ];
        list[0].thread_count = 10;
        list[1].thread_count = 9;
        list[2].thread_count = 9;
        sort_processes(&mut list, SortColumn::Threads, true);
        // 9, 9 (tie: PID 1 before 2), then 10.
        assert_eq!(pids_of(&list), vec![1, 2, 3]);
        sort_processes(&mut list, SortColumn::Threads, false);
        assert_eq!(pids_of(&list), vec![3, 1, 2]);
    }

    #[test]
    fn missing_cpu_goes_last_in_both_directions() {
        let mut list = vec![make_process(1, 0, "a"), make_process(2, 0, "b")];
        list[1].cpu_percent_per_core = Some(5.0);
        sort_processes(&mut list, SortColumn::Cpu, false);
        assert_eq!(pids_of(&list), vec![2, 1]);
        sort_processes(&mut list, SortColumn::Cpu, true);
        assert_eq!(pids_of(&list), vec![2, 1]);
    }

    #[test]
    fn filters_combine_with_and() {
        let mut list = vec![
            make_process(1, 0, "bash"),
            make_process(2, 0, "bash"),
            make_process(3, 0, "sleep"),
        ];
        list[1].state = 'R';
        let mut filter = empty_filter();
        filter.name_exact = Some(String::from("bash"));
        filter.state = Some('R');
        assert_eq!(pids_of(&apply_filter(&list, &filter)), vec![2]);

        let mut by_text = empty_filter();
        by_text.name_contains = Some(String::from("lee"));
        assert_eq!(pids_of(&apply_filter(&list, &by_text)), vec![3]);

        let mut by_uid = empty_filter();
        by_uid.user = Some(String::from("1000"));
        assert_eq!(apply_filter(&list, &by_uid).len(), 3);
    }

    #[test]
    fn kernel_threads_hidden_by_default() {
        let mut list = vec![make_process(2, 0, "kthreadd"), make_process(5, 1, "bash")];
        list[0].is_kernel_thread = true;
        let mut filter = empty_filter();
        assert_eq!(pids_of(&apply_filter(&list, &filter)), vec![5]);
        filter.show_kernel_threads = true;
        assert_eq!(apply_filter(&list, &filter).len(), 2);
    }

    #[test]
    fn tree_puts_children_under_parents() {
        // 1 → 10 → 100, and 1 → 20
        let list = vec![
            make_process(1, 0, "init"),
            make_process(10, 1, "bash"),
            make_process(20, 1, "sshd"),
            make_process(100, 10, "sleep"),
        ];
        let rows = build_tree(&list);
        let mut shape: Vec<(i32, u32)> = Vec::new();
        for row in &rows {
            shape.push((row.process.pid, row.depth));
        }
        assert_eq!(shape, vec![(1, 0), (10, 1), (100, 2), (20, 1)]);
    }

    #[test]
    fn orphans_become_roots_and_each_pid_appears_once() {
        // Parent 10 was filtered out, so 100 becomes a root.
        // 7 and 8 point at each other (a loop), which must not hang.
        let list = vec![
            make_process(1, 0, "init"),
            make_process(100, 10, "sleep"),
            make_process(7, 8, "x"),
            make_process(8, 7, "y"),
        ];
        let rows = build_tree(&list);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1].process.pid, 100);
        assert_eq!(rows[1].depth, 0);
    }

    #[test]
    fn children_and_groups() {
        let mut list = vec![
            make_process(1, 0, "init"),
            make_process(10, 1, "bash"),
            make_process(11, 1, "bash"),
        ];
        list[1].cpu_percent_per_core = Some(30.0);
        list[2].rss_kib = 100;
        list[0].user_name = String::from("root");
        assert_eq!(find_children(&list, 1), vec![10, 11]);

        let by_name = group_by_name(&list);
        assert_eq!(by_name[0].key, "bash");
        assert_eq!(by_name[0].process_count, 2);
        assert_eq!(by_name[0].rss_kib, 100);

        let by_user = group_by_user(&list);
        assert_eq!(by_user.len(), 2);
        assert_eq!(by_user[0].key, "alice");
    }
}
