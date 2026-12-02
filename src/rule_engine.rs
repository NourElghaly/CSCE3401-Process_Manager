// rule_engine.rs
//
// Decides when a rule fires and carries out its action (FR-15, ADR-007,
// architecture §5.3). (Person B)
//
// State is kept per (rule, process identity). The identity is
// (pid, start time), so a new program that reuses a PID starts with fresh
// state (SEC-10). On every tick, for every matching process:
//   - no reading (e.g. CPU on the first tick) or test false:
//     the clock resets and the rule may fire again later;
//   - test true: remember when it became true; fire once it has stayed true
//     for the rule's duration, once per true stretch ("edge-triggered"),
//     and only if the rule's optional cooldown has passed since it last
//     fired for that process. A firing counts even if the action failed,
//     so a permission error is logged once, not on every tick (SEC-31).
// Processes that ended lose their state. All state is in memory and is lost
// when `lpm watch` restarts; paused processes stay paused (rules never
// resume anything).
//
// Only the process holding the engine lock runs this (engine_lock.rs, ADR-006).

use std::collections::HashMap;

use crate::actions::{
    ActionContext, ActionOutcome, SignalKind, apply_renice, prepare_renice, prepare_signal,
    record_rule_warning, send_prepared_signal,
};
use crate::model::{ProcessIdentity, ProcessInfo, Snapshot};
use crate::rules::{Rule, RuleAction, metric_value, rule_matches_process, test_passes};

#[derive(Clone, Debug, PartialEq)]
pub struct RuleTracker {
    // When the test became true (ms since 1970); None while it is false.
    pub true_since_ms: Option<u64>,
    // True once the rule fired in the current true stretch.
    pub fired_this_period: bool,
    pub last_fired_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct RuleEngine {
    pub rules: Vec<Rule>,
    // Key: (rule index, pid, start time).
    pub trackers: HashMap<(usize, i32, u64), RuleTracker>,
}

// One rule firing for one process, to be carried out by execute_firing.
#[derive(Clone, Debug)]
pub struct RuleFiring {
    pub rule_index: usize,
    pub process: ProcessInfo,
}

pub fn new_rule_engine(rules: Vec<Rule>) -> RuleEngine {
    RuleEngine {
        rules,
        trackers: HashMap::new(),
    }
}

// Checks every rule against every process in the snapshot and returns the
// rules that fire now. Pure logic (no system calls), so it is tested with
// hand-made snapshots (test U-08).
pub fn evaluate_rules(
    engine: &mut RuleEngine,
    snapshot: &Snapshot,
    now_ms: u64,
) -> Vec<RuleFiring> {
    let own_pid = std::process::id() as i32;
    let mut firings = Vec::new();
    let mut new_trackers: HashMap<(usize, i32, u64), RuleTracker> = HashMap::new();

    for rule_index in 0..engine.rules.len() {
        let rule = &engine.rules[rule_index];
        for process in &snapshot.processes {
            // Never act on kernel threads, zombies or LPM itself.
            if process.is_kernel_thread || process.state == 'Z' || process.pid == own_pid {
                continue;
            }
            if !rule_matches_process(rule, process) {
                continue;
            }
            let key = (rule_index, process.pid, process.start_time_ticks);
            let mut tracker = match engine.trackers.get(&key) {
                Some(old) => old.clone(),
                None => RuleTracker {
                    true_since_ms: None,
                    fired_this_period: false,
                    last_fired_ms: None,
                },
            };

            let passes = match metric_value(rule.metric, process) {
                Some(value) => test_passes(value, rule.comparison, rule.threshold),
                None => false,
            };
            if passes {
                let since = match tracker.true_since_ms {
                    Some(since) => since,
                    None => now_ms,
                };
                tracker.true_since_ms = Some(since);
                let held_long_enough = now_ms.saturating_sub(since) >= rule.hold_for_ms;
                let cooldown_over = match (rule.cooldown_ms, tracker.last_fired_ms) {
                    (Some(cooldown), Some(last)) => now_ms.saturating_sub(last) >= cooldown,
                    _ => true,
                };
                if !tracker.fired_this_period && held_long_enough && cooldown_over {
                    tracker.fired_this_period = true;
                    tracker.last_fired_ms = Some(now_ms);
                    firings.push(RuleFiring {
                        rule_index,
                        process: process.clone(),
                    });
                }
            } else {
                tracker.true_since_ms = None;
                tracker.fired_this_period = false;
            }
            new_trackers.insert(key, tracker);
        }
    }
    // Building a new table drops the state of processes that ended.
    engine.trackers = new_trackers;
    firings
}

// Carries out a firing through the same action service as a user action
// (pidfd checks, audit log), but without asking: writing the rule was the
// approval (K-015).
pub fn execute_firing(engine: &RuleEngine, firing: &RuleFiring, interface: &str) -> ActionOutcome {
    let rule = &engine.rules[firing.rule_index];
    let process = &firing.process;
    let context = ActionContext {
        interface: interface.to_string(),
        by_rule: true,
        rule_line: Some(rule.line_number),
        rule_text: Some(rule.text.clone()),
    };
    match rule.action {
        RuleAction::Warn => {
            let identity = ProcessIdentity {
                pid: process.pid,
                start_time_ticks: process.start_time_ticks,
                name: process.name.clone(),
            };
            record_rule_warning(
                &context,
                &identity,
                process.user_name.clone(),
                format!(
                    "rule on line {} matched PID {} ({}): {}",
                    rule.line_number, process.pid, process.name, rule.text
                ),
            )
        }
        RuleAction::Renice(nice) => {
            match prepare_renice(process.pid, Some(process.start_time_ticks), nice, &context) {
                Ok(prepared) => apply_renice(prepared, &context),
                Err(outcome) => outcome,
            }
        }
        RuleAction::Pause => {
            match prepare_signal(
                process.pid,
                Some(process.start_time_ticks),
                SignalKind::Stop,
                None,
                &context,
            ) {
                Ok(prepared) => send_prepared_signal(prepared, &context).0,
                Err(outcome) => outcome,
            }
        }
    }
}

// Unit test U-08 (design/test-spec.md): the rule engine with hand-made
// snapshots and times.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SystemInfo;
    use crate::rules::parse_rule_line;

    fn busy_process(pid: i32, start: u64, cpu: Option<f64>) -> ProcessInfo {
        ProcessInfo {
            pid,
            ppid: 1,
            start_time_ticks: start,
            name: String::from("yes"),
            cmdline: String::from("yes"),
            state: 'R',
            effective_uid: 1000,
            user_name: String::from("alice"),
            nice: 0,
            thread_count: 1,
            rss_kib: 100,
            memory_percent: 0.1,
            cpu_percent_per_core: cpu,
            cpu_ticks: 0,
            is_kernel_thread: false,
        }
    }

    fn snapshot_of(processes: Vec<ProcessInfo>) -> Snapshot {
        Snapshot {
            taken_at_ms: 0,
            system: SystemInfo {
                cpu_percent: None,
                cpu_count: 4,
                memory_total_kib: 1000,
                memory_available_kib: 500,
                memory_used_kib: 500,
                load_1: 0.0,
                load_5: 0.0,
                load_15: 0.0,
                uptime_seconds: 0.0,
                process_count: 1,
            },
            processes,
        }
    }

    fn engine_with(line: &str) -> RuleEngine {
        new_rule_engine(vec![parse_rule_line(line.to_string(), 1).unwrap()])
    }

    #[test]
    fn fires_once_after_the_duration() {
        let mut engine = engine_with("if name = yes and cpu > 80 for 10s then warn");
        let busy = snapshot_of(vec![busy_process(50, 7, Some(99.0))]);
        assert_eq!(evaluate_rules(&mut engine, &busy, 0).len(), 0);
        assert_eq!(evaluate_rules(&mut engine, &busy, 9_000).len(), 0);
        assert_eq!(evaluate_rules(&mut engine, &busy, 10_000).len(), 1);
        // Still true: no second firing.
        assert_eq!(evaluate_rules(&mut engine, &busy, 20_000).len(), 0);
    }

    #[test]
    fn a_false_or_missing_reading_resets_the_clock() {
        let mut engine = engine_with("if name = yes and cpu > 80 for 10s then warn");
        let busy = snapshot_of(vec![busy_process(50, 7, Some(99.0))]);
        let idle = snapshot_of(vec![busy_process(50, 7, Some(1.0))]);
        let unknown = snapshot_of(vec![busy_process(50, 7, None)]);
        evaluate_rules(&mut engine, &busy, 0);
        evaluate_rules(&mut engine, &idle, 5_000);
        evaluate_rules(&mut engine, &busy, 6_000);
        assert_eq!(evaluate_rules(&mut engine, &busy, 15_000).len(), 0);
        evaluate_rules(&mut engine, &unknown, 15_500);
        evaluate_rules(&mut engine, &busy, 16_000);
        assert_eq!(evaluate_rules(&mut engine, &busy, 25_000).len(), 0);
        assert_eq!(evaluate_rules(&mut engine, &busy, 26_000).len(), 1);
    }

    #[test]
    fn cooldown_blocks_refiring_until_it_passes() {
        let mut engine = engine_with("if name = yes and cpu > 80 for 1s then warn cooldown 1m");
        let busy = snapshot_of(vec![busy_process(50, 7, Some(99.0))]);
        let idle = snapshot_of(vec![busy_process(50, 7, Some(1.0))]);
        evaluate_rules(&mut engine, &busy, 0);
        assert_eq!(evaluate_rules(&mut engine, &busy, 1_000).len(), 1);
        evaluate_rules(&mut engine, &idle, 2_000);
        evaluate_rules(&mut engine, &busy, 3_000);
        // True again for long enough, but inside the cooldown.
        assert_eq!(evaluate_rules(&mut engine, &busy, 10_000).len(), 0);
        // Cooldown (60 s after the first firing) has passed.
        assert_eq!(evaluate_rules(&mut engine, &busy, 61_000).len(), 1);
    }

    #[test]
    fn a_reused_pid_starts_fresh() {
        let mut engine = engine_with("if name = yes and cpu > 80 for 10s then warn");
        let old = snapshot_of(vec![busy_process(50, 7, Some(99.0))]);
        let reused = snapshot_of(vec![busy_process(50, 8, Some(99.0))]);
        evaluate_rules(&mut engine, &old, 0);
        // Same PID, different start time: the 10 s count starts again.
        assert_eq!(evaluate_rules(&mut engine, &reused, 10_000).len(), 0);
        assert_eq!(evaluate_rules(&mut engine, &reused, 20_000).len(), 1);
    }

    #[test]
    fn kernel_threads_and_zombies_never_match() {
        let mut engine = engine_with("if name = yes and cpu > 80 for 0s then warn");
        let mut kernel = busy_process(60, 1, Some(99.0));
        kernel.is_kernel_thread = true;
        let mut zombie = busy_process(61, 1, Some(99.0));
        zombie.state = 'Z';
        let snapshot = snapshot_of(vec![kernel, zombie]);
        assert_eq!(evaluate_rules(&mut engine, &snapshot, 0).len(), 0);
    }
}
