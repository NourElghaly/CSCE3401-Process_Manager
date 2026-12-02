// actions.rs
//
// The only code in LPM that sends signals or changes priorities
// (FR-06, FR-07, FR-08, FR-13). (Person B, architecture §4, ADR-008, ADR-009)
// The CLI, the TUI, the GUI and the rule engine all go through here, so the
// safety checks and the audit log are the same everywhere (K-022).
//
// Signal flow (architecture §4.1):
//   1. refuse LPM itself (K-016) and thread IDs
//   2. open a pidfd: a kernel handle to exactly one process (K-026)
//   3. read the start time from /proc, THEN ask the pidfd "has it ended?".
//      If it has not ended, the PID still belongs to the pidfd's process, so
//      the /proc read described it; a different start time means the PID
//      was reused (proof: security audit §2.1, T-045)
//   4. preview + confirm (done by the interface, holding the pidfd)
//   5. re-check, send through the SAME pidfd, write the audit log
//   6. optional escalation: wait, then SIGKILL through the same pidfd
// LPM never falls back to signalling a bare PID number (K-026).
//
// Renice has no pidfd version in Linux, so it checks each thread's start
// time before and after setpriority to prove which thread it changed
// (architecture §4.2, ADR-009).

use std::time::{Duration, Instant};

use crate::audit::{AuditEntry, append_audit_entry, current_effective_uid, new_audit_entry};
use crate::model::{ProcessIdentity, ProcessInfo};
use crate::proc_reader::{
    list_pids, list_thread_ids, parse_status, read_process, read_process_identity, read_text_file,
    read_thread_start_time,
};
use crate::sampler::current_time_ms;
use crate::users::{load_user_table, user_name_for_uid};

// The kernel's nice range, -20 (most favoured) to 19 (least), T-007.
pub const NICE_MIN: i32 = -20;
pub const NICE_MAX: i32 = 19;
// The kernel keeps at most 15 characters of a process name (T-014).
pub const COMM_MAX_LENGTH: usize = 15;
// PID 1 is init/systemd; it only receives signals it handles (T-047).
const INIT_PID: i32 = 1;
// User ID 0 is root.
const ROOT_UID: u32 = 0;

// The signals LPM sends (FR-06). Names, not numbers: the numbers differ
// between CPU architectures (T-006).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SignalKind {
    Term,
    Kill,
    Int,
    Hup,
    Stop,
    Cont,
}

// How an action ended. Interfaces turn this into a message or exit code;
// the audit log stores it as text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ActionStatus {
    Success,
    AlreadyExited,
    Refused,
    PermissionDenied,
    Cancelled,
    Failed,
}

#[derive(Clone, Debug)]
pub struct ActionOutcome {
    pub status: ActionStatus,
    pub message: String,
}

// Who is acting: which interface, and whether a rule triggered it.
#[derive(Clone, Debug)]
pub struct ActionContext {
    // "cli", "tui", "gui" or "watch".
    pub interface: String,
    pub by_rule: bool,
    pub rule_line: Option<usize>,
    pub rule_text: Option<String>,
}

// The kernel handle to one process. On Linux it is a pidfd; elsewhere
// there is none, and every action is refused with a clear message.
#[cfg(target_os = "linux")]
pub type PidHandle = std::os::fd::OwnedFd;
#[cfg(not(target_os = "linux"))]
pub type PidHandle = ();

// A signal that passed every check and waits for the user's "yes".
// It holds the pidfd from before the preview until it is sent (K-026).
#[derive(Debug)]
pub struct PreparedSignal {
    pub target: ProcessIdentity,
    pub user_name: String,
    pub cmdline: String,
    pub state: char,
    pub signal: SignalKind,
    pub escalation_wait_ms: Option<u64>,
    pub warnings: Vec<String>,
    pub handle: PidHandle,
}

// A SIGKILL that will follow if the process is still alive at `deadline`.
#[derive(Debug)]
pub struct PendingEscalation {
    pub target: ProcessIdentity,
    pub user_name: String,
    pub wait_ms: u64,
    pub deadline: Instant,
    pub handle: PidHandle,
}

// A renice that passed every check and waits for the user's "yes".
#[derive(Debug)]
pub struct PreparedRenice {
    pub target: ProcessIdentity,
    pub user_name: String,
    pub cmdline: String,
    pub current_nice: i32,
    pub new_nice: i32,
    pub thread_ids: Vec<i32>,
    pub warnings: Vec<String>,
    pub handle: PidHandle,
}

// What can go wrong when opening a pidfd or sending through it.
// (Some variants are only created by the Linux system-call code.)
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum HandleError {
    Exited,
    NotSupported(String),
    Other(String),
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum SendError {
    Exited,
    PermissionDenied(String),
    Other(String),
}

// The context for a person using an interface (not a rule).
pub fn user_context(interface: &str) -> ActionContext {
    ActionContext {
        interface: interface.to_string(),
        by_rule: false,
        rule_line: None,
        rule_text: None,
    }
}

// Reads a signal name such as "TERM", "SIGTERM" or "term".
pub fn parse_signal_name(text: String) -> Option<SignalKind> {
    let upper = text.to_uppercase();
    let name = match upper.strip_prefix("SIG") {
        Some(rest) => rest.to_string(),
        None => upper,
    };
    match name.as_str() {
        "TERM" => Some(SignalKind::Term),
        "KILL" => Some(SignalKind::Kill),
        "INT" => Some(SignalKind::Int),
        "HUP" => Some(SignalKind::Hup),
        "STOP" => Some(SignalKind::Stop),
        "CONT" => Some(SignalKind::Cont),
        _ => None,
    }
}

// "SIGTERM", "SIGKILL", ... for messages and the audit log.
pub fn signal_name(signal: SignalKind) -> String {
    let name = match signal {
        SignalKind::Term => "SIGTERM",
        SignalKind::Kill => "SIGKILL",
        SignalKind::Int => "SIGINT",
        SignalKind::Hup => "SIGHUP",
        SignalKind::Stop => "SIGSTOP",
        SignalKind::Cont => "SIGCONT",
    };
    name.to_string()
}

// The status as stored in the audit log.
pub fn status_text(status: ActionStatus) -> String {
    let text = match status {
        ActionStatus::Success => "success",
        ActionStatus::AlreadyExited => "already_exited",
        ActionStatus::Refused => "refused",
        ActionStatus::PermissionDenied => "permission_denied",
        ActionStatus::Cancelled => "cancelled",
        ActionStatus::Failed => "failed",
    };
    text.to_string()
}

// ---------------------------------------------------------------- signals

// Steps 1-3 of the signal flow, plus the preview data. `expected_start` is
// the start time the user saw (TUI/GUI/rules); None for a PID typed in the
// CLI, where the start time read now is shown in the preview instead.
// A refusal or failure is written to the audit log and returned as Err.
pub fn prepare_signal(
    pid: i32,
    expected_start: Option<u64>,
    signal: SignalKind,
    escalation_wait_ms: Option<u64>,
    context: &ActionContext,
) -> Result<PreparedSignal, ActionOutcome> {
    let (handle, identity, info) = match open_and_check_target(pid, expected_start) {
        Ok(found) => found,
        Err(outcome) => {
            let mut entry = base_entry(context, "signal", &outcome);
            entry.signal = Some(signal_name(signal));
            entry.target_pid = Some(pid);
            return Err(audit_and_return(entry, outcome));
        }
    };
    let user_name = name_of_user(info.effective_uid);
    let mut warnings = target_warnings(&info);
    if signal == SignalKind::Stop || signal == SignalKind::Cont {
        // nothing extra: pausing and resuming are reversible
    } else if info.state == 'T' {
        warnings.push(String::from(
            "the process is stopped (T): it can't run its own clean-up until it is continued (SIGCONT)",
        ));
    }
    let children_count = count_children(pid);
    if children_count > 0 {
        warnings.push(format!(
            "its {} child process(es) are not affected (only the selected process is signalled)",
            children_count
        ));
    }
    Ok(PreparedSignal {
        target: identity,
        user_name,
        cmdline: info.cmdline,
        state: info.state,
        signal,
        escalation_wait_ms,
        warnings,
        handle,
    })
}

// Step 5: re-check and send through the same pidfd, then write the audit
// log. If an escalation was asked for and the signal was delivered, the
// returned PendingEscalation must be handled by the caller (CLI: wait now;
// TUI/GUI: check it every tick).
pub fn send_prepared_signal(
    prepared: PreparedSignal,
    context: &ActionContext,
) -> (ActionOutcome, Option<PendingEscalation>) {
    let outcome = deliver_signal(&prepared, prepared.signal);
    let mut entry = base_entry(context, "signal", &outcome);
    entry.signal = Some(signal_name(prepared.signal));
    entry.escalation_wait_ms = prepared.escalation_wait_ms;
    fill_target(&mut entry, &prepared.target, prepared.user_name.clone());
    let outcome = audit_and_return(entry, outcome);

    let mut pending = None;
    if outcome.status == ActionStatus::Success && prepared.signal != SignalKind::Kill {
        if let Some(wait_ms) = prepared.escalation_wait_ms {
            pending = Some(PendingEscalation {
                target: prepared.target,
                user_name: prepared.user_name,
                wait_ms,
                deadline: Instant::now() + Duration::from_millis(wait_ms),
                handle: prepared.handle,
            });
        }
    }
    (outcome, pending)
}

// The user answered "no" to the preview: nothing is sent, but the
// cancellation is written to the audit log (Q-028).
pub fn cancel_prepared_signal(prepared: PreparedSignal, context: &ActionContext) -> ActionOutcome {
    let outcome = ActionOutcome {
        status: ActionStatus::Cancelled,
        message: format!("cancelled: nothing was sent to PID {}", prepared.target.pid),
    };
    let mut entry = base_entry(context, "signal", &outcome);
    entry.signal = Some(signal_name(prepared.signal));
    fill_target(&mut entry, &prepared.target, prepared.user_name.clone());
    audit_and_return(entry, outcome)
}

// CLI escalation: waits until the process exits or the deadline passes,
// then sends SIGKILL through the same pidfd if it is still alive.
pub fn wait_and_escalate(pending: PendingEscalation, context: &ActionContext) -> ActionOutcome {
    if wait_for_exit_until(&pending.handle, pending.deadline) {
        return record_exited_before_escalation(pending, context);
    }
    escalate_now(pending, context)
}

// TUI/GUI escalation: called on every tick. Removes the escalations that
// are finished (process exited, or SIGKILL sent) and returns what happened.
pub fn check_pending_escalations(
    pending: &mut Vec<PendingEscalation>,
    context: &ActionContext,
) -> Vec<ActionOutcome> {
    let mut outcomes = Vec::new();
    let now = Instant::now();
    let mut index = 0;
    while index < pending.len() {
        if handle_has_exited(&pending[index].handle) {
            let finished = pending.remove(index);
            outcomes.push(record_exited_before_escalation(finished, context));
        } else if now >= pending[index].deadline {
            let due = pending.remove(index);
            outcomes.push(escalate_now(due, context));
        } else {
            index += 1;
        }
    }
    outcomes
}

// Used when a live view quits with escalations still waiting: they are not
// sent, and each cancellation is logged (Q-029).
pub fn cancel_pending_escalations(
    pending: &mut Vec<PendingEscalation>,
    context: &ActionContext,
) -> Vec<ActionOutcome> {
    let mut outcomes = Vec::new();
    while !pending.is_empty() {
        let item = pending.remove(0);
        let outcome = ActionOutcome {
            status: ActionStatus::Cancelled,
            message: format!(
                "escalation to SIGKILL for PID {} cancelled (LPM was closed)",
                item.target.pid
            ),
        };
        let mut entry = base_entry(context, "escalation", &outcome);
        entry.signal = Some(signal_name(SignalKind::Kill));
        entry.escalation_wait_ms = Some(item.wait_ms);
        fill_target(&mut entry, &item.target, item.user_name.clone());
        outcomes.push(audit_and_return(entry, outcome));
    }
    outcomes
}

// Finds every process whose name matches and prepares a signal for each
// (FR-13). Exact name by default (like pgrep -x); with `match_command`,
// the command line must contain the text instead. All or nothing: if one
// match can't be prepared (for example too many open files), nothing is
// sent (SEC-25). Matches that exit meanwhile are simply left out.
pub fn prepare_signals_by_name(
    name: String,
    match_command: bool,
    signal: SignalKind,
    escalation_wait_ms: Option<u64>,
    context: &ActionContext,
) -> Result<Vec<PreparedSignal>, ActionOutcome> {
    let own_pid = std::process::id() as i32;
    let mut matches: Vec<ProcessInfo> = Vec::new();
    for pid in list_pids() {
        if pid == own_pid {
            continue; // like pkill, never match ourselves
        }
        let info = match read_process(pid) {
            Some(info) => info,
            None => continue,
        };
        if info.is_kernel_thread || info.state == 'Z' {
            continue;
        }
        if name_matches(&info, name.clone(), match_command) {
            matches.push(info);
        }
    }
    if matches.is_empty() {
        return Err(ActionOutcome {
            status: ActionStatus::Failed,
            message: format!("no process matches '{}'", name),
        });
    }

    let mut prepared_list = Vec::new();
    for info in matches {
        match prepare_signal(
            info.pid,
            Some(info.start_time_ticks),
            signal,
            escalation_wait_ms,
            context,
        ) {
            Ok(prepared) => prepared_list.push(prepared),
            Err(outcome) => {
                if outcome.status == ActionStatus::AlreadyExited {
                    continue;
                }
                // Dropping prepared_list closes every pidfd opened so far.
                return Err(ActionOutcome {
                    status: outcome.status,
                    message: format!("PID {}: {}. Nothing was sent.", info.pid, outcome.message),
                });
            }
        }
    }
    if prepared_list.is_empty() {
        return Err(ActionOutcome {
            status: ActionStatus::AlreadyExited,
            message: format!("every process matching '{}' exited", name),
        });
    }
    Ok(prepared_list)
}

// True when the process's name matches. Names longer than the kernel's 15
// characters are compared with the first 15 AND with the program file
// name from the command line, so a long name can't hit a different
// program that only shares the first 15 characters (SEC-14).
pub fn name_matches(info: &ProcessInfo, name: String, match_command: bool) -> bool {
    if match_command {
        return info.cmdline.contains(name.as_str());
    }
    if name.chars().count() <= COMM_MAX_LENGTH {
        return info.name == name;
    }
    let first_part: String = name.chars().take(COMM_MAX_LENGTH).collect();
    if info.name != first_part {
        return false;
    }
    let program = match info.cmdline.split_whitespace().next() {
        Some(word) => word.to_string(),
        None => return false,
    };
    let base_name = match program.rfind('/') {
        Some(position) => program[position + 1..].to_string(),
        None => program,
    };
    base_name == name
}

// ---------------------------------------------------------------- renice

// Checks for a renice of every thread (FR-08, K-010). The pidfd is kept to
// tell whether the process is still alive.
pub fn prepare_renice(
    pid: i32,
    expected_start: Option<u64>,
    new_nice: i32,
    context: &ActionContext,
) -> Result<PreparedRenice, ActionOutcome> {
    if new_nice < NICE_MIN || new_nice > NICE_MAX {
        let outcome = ActionOutcome {
            status: ActionStatus::Refused,
            message: format!(
                "the nice value must be between {} and {}, not {}",
                NICE_MIN, NICE_MAX, new_nice
            ),
        };
        let mut entry = base_entry(context, "renice", &outcome);
        entry.target_pid = Some(pid);
        entry.nice_after = Some(new_nice);
        return Err(audit_and_return(entry, outcome));
    }
    let (handle, identity, info) = match open_and_check_target(pid, expected_start) {
        Ok(found) => found,
        Err(outcome) => {
            let mut entry = base_entry(context, "renice", &outcome);
            entry.target_pid = Some(pid);
            entry.nice_after = Some(new_nice);
            return Err(audit_and_return(entry, outcome));
        }
    };
    let mut warnings = target_warnings(&info);
    let my_uid = current_effective_uid();
    if my_uid != ROOT_UID && new_nice > info.nice {
        warnings.push(String::from(
            "as a normal user you can't lower it again afterwards (needs CAP_SYS_NICE or RLIMIT_NICE)",
        ));
    }
    if my_uid != ROOT_UID && new_nice < info.nice {
        warnings.push(String::from(
            "raising priority (a lower nice value) usually needs root (CAP_SYS_NICE) and will probably be refused",
        ));
    }
    Ok(PreparedRenice {
        target: identity,
        user_name: name_of_user(info.effective_uid),
        cmdline: info.cmdline,
        current_nice: info.nice,
        new_nice,
        thread_ids: list_thread_ids(pid),
        warnings,
        handle,
    })
}

// Sets the nice value of every thread: read its start time, call
// setpriority, read the start time again. Equal start times prove the
// call hit that thread (it detects a reused thread ID, it can't prevent
// one). One pass over the threads, like KDE (RENICE_MAX_PASSES = 1).
// Stops at the first permission error, because it applies to every thread.
pub fn apply_renice(prepared: PreparedRenice, context: &ActionContext) -> ActionOutcome {
    let pid = prepared.target.pid;
    let mut changed: u32 = 0;
    let mut gone: u32 = 0;
    let mut uncertain: u32 = 0;
    let mut stop_reason: Option<(ActionStatus, String)> = None;

    if handle_has_exited(&prepared.handle) {
        stop_reason = Some((
            ActionStatus::AlreadyExited,
            format!("PID {} exited before the renice", pid),
        ));
    } else {
        for thread_id in &prepared.thread_ids {
            let before = match read_thread_start_time(pid, *thread_id) {
                Ok(ticks) => ticks,
                Err(_) => {
                    gone += 1;
                    continue;
                }
            };
            match set_thread_nice(*thread_id, prepared.new_nice) {
                Ok(()) => {}
                Err(SendError::Exited) => {
                    gone += 1;
                    continue;
                }
                Err(SendError::PermissionDenied(text)) => {
                    stop_reason = Some((ActionStatus::PermissionDenied, text));
                    break;
                }
                Err(SendError::Other(text)) => {
                    stop_reason = Some((ActionStatus::Failed, text));
                    break;
                }
            }
            match read_thread_start_time(pid, *thread_id) {
                Ok(after) if after == before => changed += 1,
                _ => uncertain += 1,
            }
        }
    }

    let total = prepared.thread_ids.len() as u32;
    let outcome = match stop_reason {
        Some((status, text)) => ActionOutcome {
            status,
            message: format!("{} ({} of {} threads changed)", text, changed, total),
        },
        None => {
            let mut message = format!(
                "PID {} reniced from {} to {}: {} of {} threads changed",
                pid, prepared.current_nice, prepared.new_nice, changed, total
            );
            if gone > 0 {
                message.push_str(&format!(", {} exited meanwhile", gone));
            }
            if uncertain > 0 {
                message.push_str(&format!(
                    ", {} exited during the change (result unknown)",
                    uncertain
                ));
            }
            let status = if changed > 0 {
                ActionStatus::Success
            } else {
                ActionStatus::AlreadyExited
            };
            ActionOutcome { status, message }
        }
    };

    let mut entry = base_entry(context, "renice", &outcome);
    fill_target(&mut entry, &prepared.target, prepared.user_name.clone());
    entry.nice_before = Some(prepared.current_nice);
    entry.nice_after = Some(prepared.new_nice);
    entry.threads_changed = Some(changed);
    entry.threads_failed = Some(total - changed);
    audit_and_return(entry, outcome)
}

// The user answered "no" to a renice preview.
pub fn cancel_prepared_renice(prepared: PreparedRenice, context: &ActionContext) -> ActionOutcome {
    let outcome = ActionOutcome {
        status: ActionStatus::Cancelled,
        message: format!("cancelled: PID {} was not reniced", prepared.target.pid),
    };
    let mut entry = base_entry(context, "renice", &outcome);
    fill_target(&mut entry, &prepared.target, prepared.user_name.clone());
    entry.nice_before = Some(prepared.current_nice);
    entry.nice_after = Some(prepared.new_nice);
    audit_and_return(entry, outcome)
}

// ---------------------------------------------------------------- log-only events

// A rule's "warn" action: nothing is sent, only the audit log records it.
pub fn record_rule_warning(
    context: &ActionContext,
    target: &ProcessIdentity,
    user_name: String,
    message: String,
) -> ActionOutcome {
    let outcome = ActionOutcome {
        status: ActionStatus::Success,
        message,
    };
    let mut entry = base_entry(context, "warn", &outcome);
    fill_target(&mut entry, target, user_name);
    audit_and_return(entry, outcome)
}

// "engine_start" / "engine_stop" lines, so the log shows when rules ran.
pub fn record_engine_event(
    context: &ActionContext,
    action: &str,
    message: String,
) -> ActionOutcome {
    let outcome = ActionOutcome {
        status: ActionStatus::Success,
        message,
    };
    let entry = base_entry(context, action, &outcome);
    audit_and_return(entry, outcome)
}

// ---------------------------------------------------------------- shared steps

// Steps 1-3: refuse LPM itself and thread IDs, open the pidfd, prove the
// pidfd is the process the user saw, and read its current information.
fn open_and_check_target(
    pid: i32,
    expected_start: Option<u64>,
) -> Result<(PidHandle, ProcessIdentity, ProcessInfo), ActionOutcome> {
    if pid == std::process::id() as i32 {
        return Err(refused(String::from(
            "LPM does not signal or renice itself (like pkill)",
        )));
    }
    let status_text = match read_text_file(format!("/proc/{}/status", pid)) {
        Ok(text) => text,
        Err(_) => return Err(exited(format!("no process with PID {}", pid))),
    };
    if let Some(thread_group) = parse_status(status_text).tgid {
        if thread_group != pid {
            return Err(refused(format!(
                "{} is a thread of process {}; act on the process instead",
                pid, thread_group
            )));
        }
    }

    let handle = match open_pid_handle(pid) {
        Ok(handle) => handle,
        Err(HandleError::Exited) => return Err(exited(format!("no process with PID {}", pid))),
        Err(HandleError::NotSupported(text)) => return Err(refused(text)),
        Err(HandleError::Other(text)) => {
            return Err(ActionOutcome {
                status: ActionStatus::Failed,
                message: text,
            });
        }
    };

    // Read first, then check the pidfd: "not ended" afterwards proves the
    // read described the pidfd's process (T-045).
    let identity = match read_process_identity(pid) {
        Ok(identity) => identity,
        Err(_) => return Err(exited(format!("PID {} exited", pid))),
    };
    let info = match read_process(pid) {
        Some(info) => info,
        None => return Err(exited(format!("PID {} exited", pid))),
    };
    if handle_has_exited(&handle) {
        return Err(exited(format!("PID {} has already exited (zombie)", pid)));
    }
    if let Some(start) = expected_start {
        if start != identity.start_time_ticks {
            return Err(refused(format!(
                "PID {} now belongs to a different process (the PID was reused); refresh and try again",
                pid
            )));
        }
    }
    Ok((handle, identity, info))
}

// Step 5: right before sending, check the process is still there and
// still runs the same program (it may have exec'd another one, SEC-17),
// then send through the pidfd.
fn deliver_signal(prepared: &PreparedSignal, signal: SignalKind) -> ActionOutcome {
    let pid = prepared.target.pid;
    if handle_has_exited(&prepared.handle) {
        return exited(format!(
            "PID {} exited before the signal was sent; nothing was sent",
            pid
        ));
    }
    if let Ok(now) = read_process_identity(pid) {
        if now.start_time_ticks == prepared.target.start_time_ticks
            && now.name != prepared.target.name
        {
            return refused(format!(
                "PID {} started a different program ({} -> {}) since the preview; look again",
                pid, prepared.target.name, now.name
            ));
        }
    }
    match send_signal_on_handle(&prepared.handle, signal) {
        Ok(()) => ActionOutcome {
            status: ActionStatus::Success,
            message: format!(
                "{} sent to PID {} ({})",
                signal_name(signal),
                pid,
                prepared.target.name
            ),
        },
        Err(SendError::Exited) => exited(format!("PID {} exited before the signal arrived", pid)),
        Err(SendError::PermissionDenied(text)) => ActionOutcome {
            status: ActionStatus::PermissionDenied,
            message: text,
        },
        Err(SendError::Other(text)) => ActionOutcome {
            status: ActionStatus::Failed,
            message: text,
        },
    }
}

// Sends the SIGKILL of an escalation through the same pidfd.
fn escalate_now(pending: PendingEscalation, context: &ActionContext) -> ActionOutcome {
    let pid = pending.target.pid;
    let outcome = match send_signal_on_handle(&pending.handle, SignalKind::Kill) {
        Ok(()) => ActionOutcome {
            status: ActionStatus::Success,
            message: format!(
                "PID {} was still running after {} ms: SIGKILL sent",
                pid, pending.wait_ms
            ),
        },
        Err(SendError::Exited) => exited(format!("PID {} exited just before the SIGKILL", pid)),
        Err(SendError::PermissionDenied(text)) => ActionOutcome {
            status: ActionStatus::PermissionDenied,
            message: text,
        },
        Err(SendError::Other(text)) => ActionOutcome {
            status: ActionStatus::Failed,
            message: text,
        },
    };
    let mut entry = base_entry(context, "escalation", &outcome);
    entry.signal = Some(signal_name(SignalKind::Kill));
    entry.escalation_wait_ms = Some(pending.wait_ms);
    fill_target(&mut entry, &pending.target, pending.user_name.clone());
    audit_and_return(entry, outcome)
}

fn record_exited_before_escalation(
    pending: PendingEscalation,
    context: &ActionContext,
) -> ActionOutcome {
    let outcome = exited(format!(
        "PID {} exited within {} ms; no SIGKILL needed",
        pending.target.pid, pending.wait_ms
    ));
    let mut entry = base_entry(context, "escalation", &outcome);
    entry.signal = Some(signal_name(SignalKind::Kill));
    entry.escalation_wait_ms = Some(pending.wait_ms);
    fill_target(&mut entry, &pending.target, pending.user_name.clone());
    audit_and_return(entry, outcome)
}

// Warnings shown in every preview.
fn target_warnings(info: &ProcessInfo) -> Vec<String> {
    let mut warnings = Vec::new();
    if info.state == 'D' {
        warnings.push(String::from(
            "the process is waiting for the disk (D): signals may only take effect when that finishes",
        ));
    }
    let my_uid = current_effective_uid();
    if my_uid != ROOT_UID && info.effective_uid != my_uid {
        warnings.push(String::from(
            "it belongs to another user: this will probably be refused (only its owner or root may act on it)",
        ));
    }
    if info.pid == INIT_PID {
        warnings.push(String::from(
            "PID 1 is the init system: the kernel only delivers signals it handles, and for systemd SIGINT means reboot",
        ));
    }
    warnings
}

// How many processes have this PID as their parent.
fn count_children(pid: i32) -> u32 {
    let mut count = 0;
    for other in list_pids() {
        if let Some(info) = read_process(other) {
            if info.ppid == pid && info.pid != pid {
                count += 1;
            }
        }
    }
    count
}

fn name_of_user(uid: u32) -> String {
    let table = load_user_table();
    user_name_for_uid(&table, uid)
}

fn refused(message: String) -> ActionOutcome {
    ActionOutcome {
        status: ActionStatus::Refused,
        message,
    }
}

fn exited(message: String) -> ActionOutcome {
    ActionOutcome {
        status: ActionStatus::AlreadyExited,
        message,
    }
}

// An audit entry with the context and outcome filled in.
fn base_entry(context: &ActionContext, action: &str, outcome: &ActionOutcome) -> AuditEntry {
    let mut entry = new_audit_entry(
        current_time_ms(),
        context.interface.clone(),
        action.to_string(),
        status_text(outcome.status),
        outcome.message.clone(),
    );
    if context.by_rule {
        entry.trigger = String::from("rule");
    }
    entry.rule_line = context.rule_line;
    entry.rule_text = context.rule_text.clone();
    entry
}

fn fill_target(entry: &mut AuditEntry, target: &ProcessIdentity, user_name: String) {
    entry.target_pid = Some(target.pid);
    entry.target_start_time = Some(target.start_time_ticks);
    entry.target_name = Some(target.name.clone());
    entry.target_user = Some(user_name);
}

// Writes the entry; if that fails the action still stands, and the
// message tells the user the log could not be written (K-019).
fn audit_and_return(entry: AuditEntry, outcome: ActionOutcome) -> ActionOutcome {
    match append_audit_entry(&entry) {
        Ok(()) => outcome,
        Err(warning) => ActionOutcome {
            status: outcome.status,
            message: format!(
                "{} (warning: not written to the audit log: {})",
                outcome.message, warning
            ),
        },
    }
}

// ---------------------------------------------------------------- system calls
// The only places that talk to the kernel. Linux versions use rustix (safe
// wrappers, no `unsafe` in our code); other systems get a clear refusal.

#[cfg(target_os = "linux")]
fn open_pid_handle(pid: i32) -> Result<PidHandle, HandleError> {
    use rustix::io::Errno;
    use rustix::process::{Pid, PidfdFlags, pidfd_open};

    let kernel_pid = match Pid::from_raw(pid) {
        Some(kernel_pid) => kernel_pid,
        None => return Err(HandleError::Other(format!("{} is not a valid PID", pid))),
    };
    match pidfd_open(kernel_pid, PidfdFlags::empty()) {
        Ok(handle) => Ok(handle),
        Err(error) if error == Errno::SRCH => Err(HandleError::Exited),
        Err(error) if error == Errno::NOSYS => Err(HandleError::NotSupported(String::from(
            "this kernel has no pidfd (Linux 5.3 or newer is needed); LPM never signals by PID number alone",
        ))),
        Err(error) if error == Errno::PERM => Err(HandleError::NotSupported(String::from(
            "pidfd is blocked here (a sandbox or container security profile); LPM never signals by PID number alone",
        ))),
        Err(error) if error == Errno::MFILE || error == Errno::NFILE => Err(HandleError::Other(
            String::from("too many open files to hold a pidfd for every target"),
        )),
        Err(error) => Err(HandleError::Other(format!(
            "could not open a pidfd: {}",
            error
        ))),
    }
}

#[cfg(not(target_os = "linux"))]
fn open_pid_handle(_pid: i32) -> Result<PidHandle, HandleError> {
    Err(HandleError::NotSupported(String::from(
        "acting on processes needs Linux (pidfd, kernel 5.3 or newer)",
    )))
}

// True when the process behind the pidfd has ended (the pidfd becomes
// readable when the process exits, T-037).
fn handle_has_exited(handle: &PidHandle) -> bool {
    wait_for_exit(handle, 0)
}

// Waits until the process ends, at most until `deadline`. Returns true if
// it ended. Restarts the wait if a signal interrupts it.
fn wait_for_exit_until(handle: &PidHandle, deadline: Instant) -> bool {
    loop {
        let now = Instant::now();
        if now >= deadline {
            return handle_has_exited(handle);
        }
        let remaining = deadline - now;
        if wait_for_exit(handle, remaining.as_millis() as u64) {
            return true;
        }
    }
}

#[cfg(target_os = "linux")]
fn wait_for_exit(handle: &PidHandle, timeout_ms: u64) -> bool {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};

    let mut poll_list = [PollFd::new(handle, PollFlags::IN)];
    let timeout = Timespec {
        tv_sec: (timeout_ms / 1000) as i64,
        tv_nsec: ((timeout_ms % 1000) * 1_000_000) as i64,
    };
    match poll(&mut poll_list, Some(&timeout)) {
        Ok(ready_count) => ready_count > 0,
        // Interrupted or failed: report "not ended"; callers check again.
        Err(_) => false,
    }
}

#[cfg(not(target_os = "linux"))]
fn wait_for_exit(_handle: &PidHandle, _timeout_ms: u64) -> bool {
    true
}

#[cfg(target_os = "linux")]
fn send_signal_on_handle(handle: &PidHandle, signal: SignalKind) -> Result<(), SendError> {
    use rustix::io::Errno;
    use rustix::process::{Signal, pidfd_send_signal};

    let kernel_signal = match signal {
        SignalKind::Term => Signal::TERM,
        SignalKind::Kill => Signal::KILL,
        SignalKind::Int => Signal::INT,
        SignalKind::Hup => Signal::HUP,
        SignalKind::Stop => Signal::STOP,
        SignalKind::Cont => Signal::CONT,
    };
    match pidfd_send_signal(handle, kernel_signal) {
        Ok(()) => Ok(()),
        Err(error) if error == Errno::SRCH => Err(SendError::Exited),
        Err(error) if error == Errno::PERM => Err(SendError::PermissionDenied(String::from(
            "not allowed: only the process's owner or root (CAP_KILL) may signal it",
        ))),
        Err(error) if error == Errno::INVAL => Err(SendError::Other(String::from(
            "the process is in a different PID namespace (container) than LPM's /proc",
        ))),
        Err(error) => Err(SendError::Other(format!(
            "could not send the signal: {}",
            error
        ))),
    }
}

#[cfg(not(target_os = "linux"))]
fn send_signal_on_handle(_handle: &PidHandle, _signal: SignalKind) -> Result<(), SendError> {
    Err(SendError::Other(String::from(
        "acting on processes needs Linux",
    )))
}

#[cfg(target_os = "linux")]
fn set_thread_nice(thread_id: i32, nice: i32) -> Result<(), SendError> {
    use rustix::io::Errno;
    use rustix::process::{Pid, setpriority_process};

    match setpriority_process(Pid::from_raw(thread_id), nice) {
        Ok(()) => Ok(()),
        Err(error) if error == Errno::SRCH => Err(SendError::Exited),
        Err(error) if error == Errno::PERM => Err(SendError::PermissionDenied(String::from(
            "not allowed: only the process's owner or root may renice it",
        ))),
        Err(error) if error == Errno::ACCESS => Err(SendError::PermissionDenied(String::from(
            "not allowed: a lower nice value (higher priority) needs CAP_SYS_NICE or a suitable RLIMIT_NICE (usually root)",
        ))),
        Err(error) => Err(SendError::Other(format!("could not renice: {}", error))),
    }
}

#[cfg(not(target_os = "linux"))]
fn set_thread_nice(_thread_id: i32, _nice: i32) -> Result<(), SendError> {
    Err(SendError::Other(String::from("renice needs Linux")))
}

// Unit tests (the parts that don't need a real process; the real-process
// tests F-07 to F-17 and S-01 to S-04 run on Linux, design/test-spec.md).
#[cfg(test)]
mod tests {
    use super::*;

    fn process_named(name: &str, cmdline: &str) -> ProcessInfo {
        ProcessInfo {
            pid: 10,
            ppid: 1,
            start_time_ticks: 5,
            name: name.to_string(),
            cmdline: cmdline.to_string(),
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

    #[test]
    fn signal_names_are_read_with_or_without_sig() {
        assert_eq!(
            parse_signal_name(String::from("TERM")),
            Some(SignalKind::Term)
        );
        assert_eq!(
            parse_signal_name(String::from("sigkill")),
            Some(SignalKind::Kill)
        );
        assert_eq!(
            parse_signal_name(String::from("Cont")),
            Some(SignalKind::Cont)
        );
        assert_eq!(parse_signal_name(String::from("9")), None);
        assert_eq!(parse_signal_name(String::from("FOO")), None);
        assert_eq!(signal_name(SignalKind::Hup), "SIGHUP");
    }

    #[test]
    fn exact_name_matching_like_pgrep_x() {
        let sleep = process_named("sleep", "sleep 100");
        assert!(name_matches(&sleep, String::from("sleep"), false));
        assert!(!name_matches(&sleep, String::from("slee"), false));
        assert!(name_matches(&sleep, String::from("slee"), true));
    }

    #[test]
    fn long_names_also_check_the_program_file() {
        // The kernel keeps only "very_long_progr" (15 characters).
        let real = process_named("very_long_progr", "/usr/bin/very_long_program_name --x");
        let other = process_named("very_long_progr", "/usr/bin/very_long_program_other");
        assert!(name_matches(
            &real,
            String::from("very_long_program_name"),
            false
        ));
        assert!(!name_matches(
            &other,
            String::from("very_long_program_name"),
            false
        ));
    }

    #[test]
    fn statuses_have_log_names() {
        assert_eq!(
            status_text(ActionStatus::PermissionDenied),
            "permission_denied"
        );
        assert_eq!(status_text(ActionStatus::AlreadyExited), "already_exited");
    }
}
