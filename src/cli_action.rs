// cli_action.rs
//
// Person B's commands: kill, renice, log, rules, watch, gui (FR-06, FR-07,
// FR-08, FR-12, FR-13, FR-15, FR-21). Like cli_view.rs, each command reads
// its options, calls the shared modules, prints plain text and returns an
// exit code (0 done, 1 nothing done, 2 usage error, 3 fatal; ADR-012).

use std::io::{self, BufRead, IsTerminal, Write};
use std::thread;
use std::time::Duration;

use crate::actions::{
    ActionOutcome, ActionStatus, PreparedRenice, PreparedSignal, SignalKind, apply_renice,
    cancel_prepared_renice, cancel_prepared_signal, parse_signal_name, prepare_renice,
    prepare_signal, prepare_signals_by_name, record_engine_event, send_prepared_signal,
    signal_name, user_context, wait_and_escalate,
};
use crate::audit::{
    AuditFilter, current_effective_uid, filter_audit_entries, format_time_utc,
    parse_relative_duration_ms, read_audit_log,
};
use crate::cli_view::parse_pid;
use crate::engine_lock::{
    EngineInfo, engine_status_text, lock_fallback_warning, read_engine_status, try_become_engine,
};
use crate::format::make_printable;
use crate::model::{EXIT_FATAL, EXIT_NO_MATCH, EXIT_SUCCESS, EXIT_USAGE};
use crate::paths::{audit_log_path, rules_file_path};
use crate::proc_reader::read_process_identity;
use crate::rule_engine::{evaluate_rules, execute_firing, new_rule_engine};
use crate::rules::{load_rules_file, rule_matches_process};
use crate::sampler::{apply_lifetime_cpu_percent, current_time_ms, new_sampler, take_snapshot};
use crate::session::DEFAULT_REFRESH_INTERVAL_MS;
use crate::users::load_user_table;

// ---------------------------------------------------------------- lpm kill

// lpm kill PID [--signal NAME] [--escalate MS] [-y]
// lpm kill --name NAME [--match-command] [--signal NAME] [--escalate MS] [-y]
pub fn run_kill(args: Vec<String>) -> i32 {
    let usage = "lpm kill PID | --name NAME [--match-command] [--signal NAME] [--escalate MS] [-y]";
    if wants_help(&args) {
        say(format!("Usage: {}", usage));
        say(format!(
            "Send a signal (default SIGTERM) after showing what will be affected and asking (FR-07)."
        ));
        say(format!(
            "  --signal NAME     TERM, KILL, INT, HUP, STOP or CONT"
        ));
        say(format!(
            "  --escalate MS     if it is still running after MS milliseconds, send SIGKILL"
        ));
        say(format!(
            "                    (like kill --timeout; no default wait)"
        ));
        say(format!(
            "  --name NAME       every process with exactly this name (like pkill -x)"
        ));
        say(format!(
            "  --match-command   with --name: match text anywhere in the command line"
        ));
        say(format!("  -y, --yes         don't ask (for scripts)"));
        return EXIT_SUCCESS;
    }

    let mut pid: Option<i32> = None;
    let mut name: Option<String> = None;
    let mut match_command = false;
    let mut signal = SignalKind::Term;
    let mut escalation_wait_ms: Option<u64> = None;
    let mut assume_yes = false;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].clone();
        if argument == "-y" || argument == "--yes" {
            assume_yes = true;
        } else if argument == "--match-command" {
            match_command = true;
        } else if argument == "--signal" || argument == "-s" {
            let value = match next_value(&args, index) {
                Ok(value) => value,
                Err(message) => return usage_error(message, usage),
            };
            signal = match parse_signal_name(value.clone()) {
                Some(kind) => kind,
                None => {
                    return usage_error(
                        format!(
                            "unknown signal '{}' (use TERM, KILL, INT, HUP, STOP or CONT)",
                            value
                        ),
                        usage,
                    );
                }
            };
            index += 1;
        } else if argument == "--escalate" {
            let value = match next_value(&args, index) {
                Ok(value) => value,
                Err(message) => return usage_error(message, usage),
            };
            match value.parse::<u64>() {
                Ok(milliseconds) if milliseconds > 0 => escalation_wait_ms = Some(milliseconds),
                _ => {
                    return usage_error(
                        format!(
                            "--escalate needs a wait in milliseconds above 0, not '{}'",
                            value
                        ),
                        usage,
                    );
                }
            }
            index += 1;
        } else if argument == "--name" {
            match next_value(&args, index) {
                Ok(value) => name = Some(value),
                Err(message) => return usage_error(message, usage),
            }
            index += 1;
        } else if pid.is_none() && name.is_none() && !argument.starts_with('-') {
            match parse_pid(argument) {
                Ok(number) => pid = Some(number),
                Err(message) => return usage_error(message, usage),
            }
        } else {
            return usage_error(format!("unexpected '{}'", argument), usage);
        }
        index += 1;
    }
    if escalation_wait_ms.is_some() && signal == SignalKind::Kill {
        return usage_error(
            String::from("--escalate makes no sense with SIGKILL"),
            usage,
        );
    }

    let context = user_context("cli");
    warn_if_root();
    let prepared_list = match (pid, name) {
        (Some(pid), None) => {
            match prepare_signal(pid, None, signal, escalation_wait_ms, &context) {
                Ok(prepared) => vec![prepared],
                Err(outcome) => return report_outcome(&outcome),
            }
        }
        (None, Some(name)) => {
            match prepare_signals_by_name(name, match_command, signal, escalation_wait_ms, &context)
            {
                Ok(list) => list,
                Err(outcome) => return report_outcome(&outcome),
            }
        }
        _ => return usage_error(String::from("give either a PID or --name NAME"), usage),
    };

    for prepared in &prepared_list {
        print_signal_preview(prepared);
    }
    let question = if prepared_list.len() == 1 {
        format!("Send {}? [y/N] ", signal_name(signal))
    } else {
        format!(
            "Send {} to these {} processes? [y/N] ",
            signal_name(signal),
            prepared_list.len()
        )
    };
    let confirmed = if assume_yes {
        true
    } else {
        match ask_yes_no(question) {
            Ok(answer) => answer,
            Err(message) => {
                eprintln!("lpm kill: {}", message);
                for prepared in prepared_list {
                    cancel_prepared_signal(prepared, &context);
                }
                return EXIT_NO_MATCH;
            }
        }
    };
    if !confirmed {
        for prepared in prepared_list {
            let outcome = cancel_prepared_signal(prepared, &context);
            say(format!("{}", outcome.message));
        }
        return EXIT_NO_MATCH;
    }

    let mut any_success = false;
    let mut pending_list = Vec::new();
    for prepared in prepared_list {
        let (outcome, pending) = send_prepared_signal(prepared, &context);
        print_outcome(&outcome);
        if outcome.status == ActionStatus::Success {
            any_success = true;
        }
        if let Some(pending) = pending {
            pending_list.push(pending);
        }
    }
    for pending in pending_list {
        say(format!(
            "Waiting up to {} ms for PID {} to exit...",
            pending.wait_ms, pending.target.pid
        ));
        let outcome = wait_and_escalate(pending, &context);
        // "Exited within the wait" is the good outcome here, not an error.
        if outcome.status == ActionStatus::AlreadyExited {
            say(format!("{}", outcome.message));
        } else {
            print_outcome(&outcome);
        }
    }
    if any_success {
        EXIT_SUCCESS
    } else {
        EXIT_NO_MATCH
    }
}

// ---------------------------------------------------------------- lpm renice

// lpm renice PID NICE [-y]
pub fn run_renice(args: Vec<String>) -> i32 {
    let usage = "lpm renice PID NICE [-y]";
    if wants_help(&args) {
        say(format!("Usage: {}", usage));
        say(format!(
            "Set the nice value (-20 highest priority .. 19 lowest) of every thread of a process (FR-08)."
        ));
        say(format!("  -y, --yes   don't ask (for scripts)"));
        return EXIT_SUCCESS;
    }
    let mut assume_yes = false;
    let mut values = Vec::new();
    for argument in &args {
        if argument == "-y" || argument == "--yes" {
            assume_yes = true;
        } else {
            values.push(argument.clone());
        }
    }
    if values.len() != 2 {
        return usage_error(String::from("renice needs a PID and a nice value"), usage);
    }
    let pid = match parse_pid(values[0].clone()) {
        Ok(pid) => pid,
        Err(message) => return usage_error(message, usage),
    };
    let new_nice = match values[1].parse::<i32>() {
        Ok(nice) => nice,
        Err(_) => return usage_error(format!("'{}' is not a whole number", values[1]), usage),
    };

    let context = user_context("cli");
    warn_if_root();
    let prepared = match prepare_renice(pid, None, new_nice, &context) {
        Ok(prepared) => prepared,
        Err(outcome) => return report_outcome(&outcome),
    };
    print_renice_preview(&prepared);
    let confirmed = if assume_yes {
        true
    } else {
        match ask_yes_no(String::from("Renice? [y/N] ")) {
            Ok(answer) => answer,
            Err(message) => {
                eprintln!("lpm renice: {}", message);
                cancel_prepared_renice(prepared, &context);
                return EXIT_NO_MATCH;
            }
        }
    };
    if !confirmed {
        let outcome = cancel_prepared_renice(prepared, &context);
        say(format!("{}", outcome.message));
        return EXIT_NO_MATCH;
    }
    let outcome = apply_renice(prepared, &context);
    report_outcome(&outcome)
}

// ---------------------------------------------------------------- lpm log

// lpm log [--since 10m] [--action A] [--result R] [--trigger user|rule] [--pid N] [--name X] [--json]
pub fn run_log(args: Vec<String>) -> i32 {
    let usage = "lpm log [--since 30s|10m|2h|1d] [--action A] [--result R] [--trigger user|rule] [--pid N] [--name X] [--json]";
    if wants_help(&args) {
        say(format!("Usage: {}", usage));
        say(format!(
            "Show LPM's audit log: every signal, renice and rule action (FR-12)."
        ));
        say(format!(
            "  actions: signal, escalation, renice, warn, engine_start"
        ));
        say(format!(
            "  results: success, already_exited, refused, permission_denied, cancelled, failed"
        ));
        say(format!(
            "  --json   print the matching lines exactly as stored"
        ));
        return EXIT_SUCCESS;
    }
    let mut filter = AuditFilter {
        since_ms: None,
        action: None,
        result: None,
        trigger: None,
        target_pid: None,
        target_name: None,
    };
    let mut as_json = false;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].clone();
        if argument == "--json" {
            as_json = true;
            index += 1;
            continue;
        }
        let value = match next_value(&args, index) {
            Ok(value) => value,
            Err(message) => return usage_error(message, usage),
        };
        if argument == "--since" {
            match parse_relative_duration_ms(value) {
                Ok(duration) => filter.since_ms = Some(current_time_ms().saturating_sub(duration)),
                Err(message) => return usage_error(message, usage),
            }
        } else if argument == "--action" {
            filter.action = Some(value);
        } else if argument == "--result" {
            filter.result = Some(value);
        } else if argument == "--trigger" {
            if value != "user" && value != "rule" {
                return usage_error(String::from("--trigger is 'user' or 'rule'"), usage);
            }
            filter.trigger = Some(value);
        } else if argument == "--pid" {
            match parse_pid(value) {
                Ok(pid) => filter.target_pid = Some(pid),
                Err(message) => return usage_error(message, usage),
            }
        } else if argument == "--name" {
            filter.target_name = Some(value);
        } else {
            return usage_error(format!("unknown option '{}'", argument), usage);
        }
        index += 2;
    }

    let path = audit_log_path();
    let read_result = match read_audit_log(path.clone()) {
        Ok(result) => result,
        Err(message) => {
            eprintln!("lpm log: {}", message);
            return EXIT_FATAL;
        }
    };
    let entries = filter_audit_entries(&read_result.entries, &filter);
    let mut out = io::stdout();
    if read_result.skipped_bad_lines > 0 {
        eprintln!(
            "lpm log: skipped {} damaged line(s) in {}",
            read_result.skipped_bad_lines, path
        );
    }
    if entries.is_empty() {
        eprintln!("lpm log: no matching entries in {}", path);
        return EXIT_NO_MATCH;
    }
    if as_json {
        for entry in &entries {
            match serde_json::to_string(entry) {
                Ok(text) => {
                    if writeln!(out, "{}", text).is_err() {
                        return EXIT_SUCCESS;
                    }
                }
                Err(_) => continue,
            }
        }
        return EXIT_SUCCESS;
    }
    let header = format!(
        "{:<23} {:<5} {:<7} {:<12} {:<18} {:<24} {:<17} {}",
        "TIME", "FROM", "TRIGGER", "ACTION", "DETAIL", "TARGET", "RESULT", "MESSAGE"
    );
    if writeln!(out, "{}", header).is_err() {
        return EXIT_SUCCESS;
    }
    for entry in &entries {
        let detail = match (&entry.signal, entry.nice_before, entry.nice_after) {
            (Some(signal), _, _) => signal.clone(),
            (None, Some(before), Some(after)) => format!("nice {} -> {}", before, after),
            (None, None, Some(after)) => format!("nice -> {}", after),
            _ => String::from("-"),
        };
        let target = match (entry.target_pid, &entry.target_name) {
            (Some(pid), Some(name)) => format!("{} {}", pid, make_printable(name.clone())),
            (Some(pid), None) => pid.to_string(),
            _ => String::from("-"),
        };
        let line = format!(
            "{:<23} {:<5} {:<7} {:<12} {:<18} {:<24} {:<17} {}",
            format_time_utc(entry.time_ms),
            entry.interface,
            entry.trigger,
            entry.action,
            detail,
            target,
            entry.result,
            make_printable(entry.message.clone())
        );
        if writeln!(out, "{}", line).is_err() {
            return EXIT_SUCCESS;
        }
    }
    EXIT_SUCCESS
}

// ---------------------------------------------------------------- lpm rules

// lpm rules [check] [--file FILE] [--show-matches]
pub fn run_rules(args: Vec<String>) -> i32 {
    let usage = "lpm rules [check] [--file FILE] [--show-matches]";
    if wants_help(&args) {
        say(format!("Usage: {}", usage));
        say(format!(
            "Check the rules file and show whether the rule engine is running (FR-15)."
        ));
        say(format!("Default file: {}", rules_file_path()));
        say(format!("Rule format, one per line:"));
        say(format!(
            "  if name = yes and cpu > 80 for 10s then renice 10"
        ));
        say(format!(
            "  if cmdline contains \"backup.sh\" and mem >= 25 for 1m then pause cooldown 10m"
        ));
        say(format!("  if user = alice and rss > 2G for 30s then warn"));
        say(format!(
            "  --show-matches   list the running processes each rule matches now"
        ));
        return EXIT_SUCCESS;
    }
    let mut path = rules_file_path();
    let mut show_matches = false;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].clone();
        if argument == "check" {
            // "lpm rules check" and "lpm rules" do the same thing.
        } else if argument == "--show-matches" {
            show_matches = true;
        } else if argument == "--file" {
            match next_value(&args, index) {
                Ok(value) => path = value,
                Err(message) => return usage_error(message, usage),
            }
            index += 1;
        } else {
            return usage_error(format!("unexpected '{}'", argument), usage);
        }
        index += 1;
    }

    say(format!("{}", engine_status_text(&read_engine_status())));
    let rules = match load_rules_file(path.clone()) {
        Ok(rules) => rules,
        Err(message) => {
            eprintln!("lpm rules: {}", message);
            return EXIT_NO_MATCH;
        }
    };
    say(format!("{}: {} rule(s), all valid", path, rules.len()));
    let mut snapshot = None;
    if show_matches {
        let users = load_user_table();
        let mut sampler = new_sampler();
        match take_snapshot(&mut sampler, &users) {
            Ok(mut taken) => {
                apply_lifetime_cpu_percent(&mut taken);
                snapshot = Some(taken);
            }
            Err(message) => {
                eprintln!("lpm rules: {}", message);
                return EXIT_FATAL;
            }
        }
    }
    for rule in &rules {
        say(format!("  line {}: {}", rule.line_number, rule.text));
        if let Some(taken) = &snapshot {
            let mut count = 0;
            for process in &taken.processes {
                if !process.is_kernel_thread
                    && process.state != 'Z'
                    && rule_matches_process(rule, process)
                {
                    say(format!(
                        "      matches PID {} {}",
                        process.pid,
                        make_printable(process.name.clone())
                    ));
                    count += 1;
                }
            }
            if count == 0 {
                say(format!("      matches no running process"));
            }
        }
    }
    EXIT_SUCCESS
}

// ---------------------------------------------------------------- lpm watch

// lpm watch [--file FILE] [--interval MS]: runs the rule engine until Ctrl-C.
pub fn run_watch(args: Vec<String>) -> i32 {
    let usage = "lpm watch [--file FILE] [--interval MS]";
    if wants_help(&args) {
        say(format!("Usage: {}", usage));
        say(format!(
            "Run the rules (FR-15). Only one `lpm watch` runs per user; stop it with Ctrl-C."
        ));
        say(format!(
            "  --interval MS   how often to check (default {} ms, like top and htop)",
            DEFAULT_REFRESH_INTERVAL_MS
        ));
        return EXIT_SUCCESS;
    }
    let mut path = rules_file_path();
    let mut interval_ms = DEFAULT_REFRESH_INTERVAL_MS;
    let mut index = 0;
    while index < args.len() {
        let argument = args[index].clone();
        let value = match next_value(&args, index) {
            Ok(value) => value,
            Err(message) => return usage_error(message, usage),
        };
        if argument == "--file" {
            path = value;
        } else if argument == "--interval" {
            match value.parse::<u64>() {
                Ok(number) if number > 0 => interval_ms = number,
                _ => {
                    return usage_error(
                        format!("--interval needs milliseconds above 0, not '{}'", value),
                        usage,
                    );
                }
            }
        } else {
            return usage_error(format!("unknown option '{}'", argument), usage);
        }
        index += 2;
    }

    // Fail closed: any mistake in the file stops the engine (SEC-31).
    let rules = match load_rules_file(path.clone()) {
        Ok(rules) => rules,
        Err(message) => {
            eprintln!("lpm watch: {}", message);
            return EXIT_USAGE;
        }
    };
    if rules.is_empty() {
        eprintln!("lpm watch: {} has no rules", path);
        return EXIT_NO_MATCH;
    }
    if let Some(warning) = lock_fallback_warning() {
        eprintln!("lpm watch: warning: {}", warning);
    }
    warn_if_root();

    let own_pid = std::process::id() as i32;
    let own_start = match read_process_identity(own_pid) {
        Ok(identity) => identity.start_time_ticks,
        Err(message) => {
            eprintln!("lpm watch: {}", message);
            return EXIT_FATAL;
        }
    };
    let info = EngineInfo {
        pid: own_pid,
        start_time_ticks: own_start,
        started_ms: current_time_ms(),
        rules_file: path.clone(),
        rule_count: rules.len(),
    };
    // The lock must stay alive until the program ends, so it is kept in a
    // named variable (a plain `_` would drop it at once, SEC-09).
    let _engine_lock = match try_become_engine(info) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            eprintln!(
                "lpm watch: the rule engine is already running. {}",
                engine_status_text(&read_engine_status())
            );
            return EXIT_NO_MATCH;
        }
        Err(message) => {
            eprintln!("lpm watch: {}", message);
            return EXIT_FATAL;
        }
    };

    let context = user_context("watch");
    let started = record_engine_event(
        &context,
        "engine_start",
        format!(
            "rule engine started with {} rule(s) from {}",
            rules.len(),
            path
        ),
    );
    say(format!(
        "{} (every {} ms; lock {}; Ctrl-C to stop)",
        started.message, interval_ms, _engine_lock.path
    ));

    let users = load_user_table();
    let mut sampler = new_sampler();
    let mut engine = new_rule_engine(rules);
    loop {
        match take_snapshot(&mut sampler, &users) {
            Ok(snapshot) => {
                let firings = evaluate_rules(&mut engine, &snapshot, current_time_ms());
                for firing in &firings {
                    let outcome = execute_firing(&engine, firing, "watch");
                    say(format!(
                        "{}  {}",
                        format_time_utc(current_time_ms()),
                        outcome.message
                    ));
                }
            }
            Err(message) => eprintln!("lpm watch: could not read /proc: {}", message),
        }
        thread::sleep(Duration::from_millis(interval_ms));
    }
}

// ---------------------------------------------------------------- lpm gui

// lpm gui [--interval MS]
pub fn run_gui(args: Vec<String>) -> i32 {
    let usage = "lpm gui [--interval MS]";
    if wants_help(&args) {
        say(format!("Usage: {}", usage));
        say(format!(
            "Open the desktop window (FR-21). Needs a graphical session (X11 or Wayland)."
        ));
        return EXIT_SUCCESS;
    }
    let mut interval_ms = DEFAULT_REFRESH_INTERVAL_MS;
    if args.len() == 2 && args[0] == "--interval" {
        match args[1].parse::<u64>() {
            Ok(number) if number > 0 => interval_ms = number,
            _ => {
                return usage_error(
                    format!("--interval needs milliseconds above 0, not '{}'", args[1]),
                    usage,
                );
            }
        }
    } else if !args.is_empty() {
        return usage_error(String::from("unknown options"), usage);
    }
    warn_if_root();
    match crate::gui::run_gui(interval_ms) {
        Ok(()) => EXIT_SUCCESS,
        Err(message) => {
            eprintln!("lpm gui: {}", message);
            EXIT_FATAL
        }
    }
}

// ---------------------------------------------------------------- helpers

fn print_signal_preview(prepared: &PreparedSignal) {
    say(format!(
        "PID {}  {}  (user {}, state {})",
        prepared.target.pid,
        make_printable(prepared.target.name.clone()),
        make_printable(prepared.user_name.clone()),
        prepared.state
    ));
    if !prepared.cmdline.is_empty() {
        say(format!(
            "  command: {}",
            make_printable(prepared.cmdline.clone())
        ));
    }
    match prepared.escalation_wait_ms {
        Some(wait) => say(format!(
            "  plan: {}, then SIGKILL after {} ms if it is still running",
            signal_name(prepared.signal),
            wait
        )),
        None => say(format!("  plan: {}", signal_name(prepared.signal))),
    }
    for warning in &prepared.warnings {
        say(format!("  warning: {}", warning));
    }
}

fn print_renice_preview(prepared: &PreparedRenice) {
    say(format!(
        "PID {}  {}  (user {})",
        prepared.target.pid,
        make_printable(prepared.target.name.clone()),
        make_printable(prepared.user_name.clone())
    ));
    if !prepared.cmdline.is_empty() {
        say(format!(
            "  command: {}",
            make_printable(prepared.cmdline.clone())
        ));
    }
    say(format!(
        "  plan: nice {} -> {} on all {} thread(s)",
        prepared.current_nice,
        prepared.new_nice,
        prepared.thread_ids.len()
    ));
    for warning in &prepared.warnings {
        say(format!("  warning: {}", warning));
    }
}

// Prints one line. If the reader closed the pipe (`lpm rules | head -1`),
// the error is ignored instead of crashing the program like println! would
// (SEC-13, found in the Linux test, C-027).
fn say(text: String) {
    let _ = writeln!(io::stdout(), "{}", text);
}

// Asks a yes/no question on the terminal. Without a terminal (a script or a
// pipe) there is nobody to ask, so it refuses instead of guessing (C-02).
fn ask_yes_no(question: String) -> Result<bool, String> {
    if !io::stdin().is_terminal() {
        return Err(String::from(
            "no terminal to ask for confirmation; add --yes to confirm in scripts",
        ));
    }
    let _ = write!(io::stdout(), "{}", question);
    if io::stdout().flush().is_err() {
        return Err(String::from("could not show the question"));
    }
    let mut answer = String::new();
    match io::stdin().lock().read_line(&mut answer) {
        Ok(_) => {
            let answer = answer.trim().to_lowercase();
            Ok(answer == "y" || answer == "yes")
        }
        Err(error) => Err(format!("could not read the answer: {}", error)),
    }
}

fn print_outcome(outcome: &ActionOutcome) {
    if outcome.status == ActionStatus::Success {
        say(format!("{}", outcome.message));
    } else {
        eprintln!("lpm: {}", outcome.message);
    }
}

// Prints the outcome and turns it into an exit code.
fn report_outcome(outcome: &ActionOutcome) -> i32 {
    print_outcome(outcome);
    if outcome.status == ActionStatus::Success {
        EXIT_SUCCESS
    } else {
        EXIT_NO_MATCH
    }
}

// NFR-12: a visible warning when LPM acts as root.
fn warn_if_root() {
    if current_effective_uid() == 0 {
        eprintln!("lpm: warning: running as root, so every process can be signalled or reniced");
    }
}

// True when the user asked for help on this command.
fn wants_help(args: &Vec<String>) -> bool {
    for argument in args {
        if argument == "--help" || argument == "-h" {
            return true;
        }
    }
    false
}

// The value after an option, e.g. "TERM" in "--signal TERM".
fn next_value(args: &Vec<String>, index: usize) -> Result<String, String> {
    if index + 1 < args.len() {
        Ok(args[index + 1].clone())
    } else {
        Err(format!("{} needs a value", args[index]))
    }
}

fn usage_error(message: String, usage: &str) -> i32 {
    eprintln!("lpm: {}", message);
    eprintln!("Usage: {}", usage);
    EXIT_USAGE
}

// Unit test U-12 (input validation) for Person B's commands.
#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        let mut list = Vec::new();
        for item in items {
            list.push(item.to_string());
        }
        list
    }

    #[test]
    fn bad_kill_options_are_usage_errors() {
        assert_eq!(run_kill(strings(&["abc"])), EXIT_USAGE);
        assert_eq!(run_kill(strings(&["--signal", "FOO", "1"])), EXIT_USAGE);
        assert_eq!(run_kill(strings(&["--escalate", "0", "1"])), EXIT_USAGE);
        assert_eq!(
            run_kill(strings(&["--escalate", "100", "--signal", "KILL", "1"])),
            EXIT_USAGE
        );
        assert_eq!(run_kill(strings(&[])), EXIT_USAGE);
    }

    #[test]
    fn bad_renice_and_log_options_are_usage_errors() {
        assert_eq!(run_renice(strings(&["1"])), EXIT_USAGE);
        assert_eq!(run_renice(strings(&["1", "x"])), EXIT_USAGE);
        assert_eq!(run_log(strings(&["--since", "5w"])), EXIT_USAGE);
        assert_eq!(run_log(strings(&["--trigger", "robot"])), EXIT_USAGE);
    }
}
