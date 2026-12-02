// main.rs
//
// Entry point of the lpm program (shared by Person A and Person B).
// It reads the first argument (the subcommand) and calls the matching
// run_* function with the rest of the arguments. All real work happens in
// the modules; this file only dispatches (structure.md).

mod actions;
mod audit;
mod cli_action;
mod cli_view;
mod engine_lock;
mod export;
mod format;
mod gui;
mod history;
mod model;
mod paths;
mod proc_reader;
mod process_view;
mod rule_engine;
mod rules;
mod sampler;
mod session;
mod tui;
mod users;

use std::env;
use std::process::exit;

use crate::model::{EXIT_FATAL, EXIT_SUCCESS, EXIT_USAGE};

fn main() {
    // NFR-12: LPM must never run with borrowed privileges.
    if refuse_if_setuid() {
        eprintln!("lpm: refusing to run: it is installed setuid (real and effective user differ)");
        exit(EXIT_FATAL);
    }

    let all_args: Vec<String> = env::args().collect();
    // No subcommand: print help, like kill and renice (K-041).
    if all_args.len() < 2 {
        print_help();
        exit(EXIT_USAGE);
    }
    let subcommand = all_args[1].clone();
    let rest = all_args[2..].to_vec();

    let exit_code = match subcommand.as_str() {
        // Person A: viewing and data.
        "list" => cli_view::run_list(rest),
        "tree" => cli_view::run_tree(rest),
        "info" => cli_view::run_info(rest),
        "summary" => cli_view::run_summary(rest),
        "groups" => cli_view::run_groups(rest),
        "export" => cli_view::run_export(rest),
        "record" => cli_view::run_record(rest),
        "history" => cli_view::run_history(rest),
        "top" => cli_view::run_top(rest),
        // Person B: actions and safety.
        "kill" => cli_action::run_kill(rest),
        "renice" => cli_action::run_renice(rest),
        "log" => cli_action::run_log(rest),
        "rules" => cli_action::run_rules(rest),
        "watch" => cli_action::run_watch(rest),
        "gui" => cli_action::run_gui(rest),
        "help" | "--help" | "-h" => {
            print_help();
            EXIT_SUCCESS
        }
        _ => {
            eprintln!("lpm: unknown command '{}'", subcommand);
            print_help();
            EXIT_USAGE
        }
    };
    exit(exit_code);
}

// The list of subcommands. Each one also has --help.
fn print_help() {
    println!("lpm - Linux Process Manager");
    println!();
    println!("Usage: lpm <command> [options]   (lpm <command> --help for details)");
    println!();
    println!("Viewing:");
    println!("  list       list processes (like ps)");
    println!("  tree       processes as a parent/child tree");
    println!("  info PID   everything about one process");
    println!("  summary    uptime, load, CPU, memory");
    println!("  groups     totals per user or program name");
    println!("  top        live view (like htop)");
    println!();
    println!("Data:");
    println!("  export     process list as CSV or JSON");
    println!("  record     record samples to CSV");
    println!("  history    min/avg/max from a recording");
    println!();
    println!("Acting:");
    println!("  kill PID   send a signal after a preview (or --name NAME)");
    println!("  renice     change the priority of every thread");
    println!("  log        the audit log of every action");
    println!("  rules      check the rules file");
    println!("  watch      run the rules (one per user)");
    println!("  gui        desktop window");
}

// True when the program runs setuid: the real user and the effective user
// differ (SEC-15, NFR-12).
#[cfg(target_os = "linux")]
fn refuse_if_setuid() -> bool {
    rustix::process::getuid() != rustix::process::geteuid()
}

// There is no setuid on systems without rustix; nothing to refuse.
#[cfg(not(target_os = "linux"))]
fn refuse_if_setuid() -> bool {
    false
}
