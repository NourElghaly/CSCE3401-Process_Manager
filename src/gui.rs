// gui.rs
//
// The desktop window, `lpm gui` (FR-21). (Person B)
// Built with egui/eframe 0.35 and its OpenGL ("glow") renderer, which works
// in more virtual machines than the default wgpu renderer (R-007, ADR-013).
//
// The window uses the same shared session as the TUI (session.rs, K-022):
// the same snapshot, sort, filter, tree and selection-by-identity, and the
// same action service, so every kill and renice shows the same preview and
// writes the same audit log line as the CLI and TUI.
//
// egui is "immediate mode": ui() is called every frame and simply draws
// the current state; a button press is just `if button.clicked() { ... }`.
// egui needs closures for panels and layouts; each one is kept short and
// calls a named function (allowed exception, ADR-013).

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::actions::{
    ActionStatus, NICE_MAX, NICE_MIN, PreparedRenice, PreparedSignal, SignalKind, apply_renice,
    cancel_pending_escalations, cancel_prepared_renice, cancel_prepared_signal, prepare_renice,
    prepare_signal, send_prepared_signal, signal_name, user_context,
};
use crate::audit::{
    AuditEntry, AuditFilter, filter_audit_entries, format_time_utc, read_audit_log,
};
use crate::engine_lock::{EngineStatus, engine_status_text};
use crate::export::{processes_to_csv, processes_to_json};
use crate::format::{command_text, format_cpu, format_kib, format_uptime, make_printable};
use crate::model::{CpuMode, ProcessInfo, SortColumn};
use crate::paths::audit_log_path;
use crate::session::{
    InteractiveSession, add_message, new_session, rebuild_view, run_tick, selected_process,
    tick_is_due, time_until_next_tick,
};

// Which page of the window is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Processes,
    AuditLog,
}

// An action waiting for the user's "Confirm" in the preview dialog.
#[derive(Debug)]
enum PendingConfirm {
    Signal(PreparedSignal),
    Renice(PreparedRenice),
}

// Everything the window keeps between frames.
struct GuiApp {
    session: InteractiveSession,
    page: Page,
    filter_text: String,
    // The escalation wait typed next to the kill buttons, in milliseconds.
    escalation_text: String,
    // The nice value chosen with the slider.
    renice_value: i32,
    confirm: Option<PendingConfirm>,
    // Export (FR-19): a path field with a default location (Q-036).
    export_path: String,
    // Audit log page (FR-12): filters and the lines read last.
    log_action: String,
    log_result: String,
    log_name: String,
    log_entries: Vec<AuditEntry>,
    // An `lpm watch` started from this window, so it can be reaped (E1b).
    spawned_engine: Option<Child>,
}

// Opens the window and runs until it is closed (FR-21).
pub fn run_gui(refresh_interval_ms: u64) -> Result<(), String> {
    // FR-21 acceptance: without a display, say so instead of crashing.
    if std::env::var("DISPLAY").is_err() && std::env::var("WAYLAND_DISPLAY").is_err() {
        return Err(String::from(
            "no graphical display (DISPLAY / WAYLAND_DISPLAY not set); use `lpm top` in a terminal instead",
        ));
    }
    let mut session = new_session(CpuMode::PerCore, refresh_interval_ms);
    session.interface_name = String::from("gui");
    run_tick(&mut session);
    let app = GuiApp {
        session,
        page: Page::Processes,
        filter_text: String::new(),
        escalation_text: String::new(),
        renice_value: 0,
        confirm: None,
        export_path: default_export_path(),
        log_action: String::new(),
        log_result: String::new(),
        log_name: String::new(),
        log_entries: Vec::new(),
        spawned_engine: None,
    };
    let options = eframe::NativeOptions::default();
    // eframe needs a function that builds the app; this closure just hands
    // over the one we made (exception: eframe's API, ADR-013).
    let result = eframe::run_native(
        "LPM: Linux Process Manager",
        options,
        Box::new(|_creation| Ok(Box::new(app))),
    );
    match result {
        Ok(()) => Ok(()),
        Err(error) => Err(format!("could not open the window: {}", error)),
    }
}

impl eframe::App for GuiApp {
    // Called before every frame: refresh on schedule, check escalations,
    // reap a finished `lpm watch`, and ask to be woken for the next tick.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if tick_is_due(&self.session, Instant::now()) {
            run_tick(&mut self.session);
        }
        if let Some(child) = &mut self.spawned_engine {
            if let Ok(Some(_status)) = child.try_wait() {
                self.spawned_engine = None;
            }
        }
        let wait = time_until_next_tick(&self.session, Instant::now());
        ctx.request_repaint_after(wait.max(Duration::from_millis(1)));
    }

    // Draws the whole window every frame.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("summary").show(ui, |ui| self.draw_top_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.draw_status_bar(ui));
        if self.page == Page::Processes {
            egui::Panel::right("details")
                .default_size(320.0)
                .show(ui, |ui| self.draw_side_panel(ui));
            egui::CentralPanel::default().show(ui, |ui| self.draw_process_page(ui));
        } else {
            egui::CentralPanel::default().show(ui, |ui| self.draw_log_page(ui));
        }
        self.draw_confirm_dialog(ui.ctx().clone());
    }

    // Closing the window with SIGKILL escalations still waiting cancels
    // them and logs each cancellation (Q-029).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let context = user_context("gui");
        cancel_pending_escalations(&mut self.session.pending_escalations, &context);
    }
}

impl GuiApp {
    // Summary (FR-09), page buttons, and the rule-engine controls (FR-15).
    fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        if let Some(snapshot) = &self.session.snapshot {
            let system = &snapshot.system;
            ui.label(format!(
                "CPU {}%   Memory {} used of {}   Load {:.2} {:.2} {:.2}   Up {}   {} processes",
                format_cpu(system.cpu_percent, CpuMode::PerCore, 1),
                format_kib(system.memory_used_kib),
                format_kib(system.memory_total_kib),
                system.load_1,
                system.load_5,
                system.load_15,
                format_uptime(system.uptime_seconds),
                system.process_count
            ));
        }
        ui.horizontal(|ui| self.draw_page_and_engine_buttons(ui));
    }

    fn draw_page_and_engine_buttons(&mut self, ui: &mut egui::Ui) {
        if ui
            .selectable_label(self.page == Page::Processes, "Processes")
            .clicked()
        {
            self.page = Page::Processes;
        }
        if ui
            .selectable_label(self.page == Page::AuditLog, "Audit log")
            .clicked()
        {
            self.page = Page::AuditLog;
            self.reload_log();
        }
        ui.separator();
        ui.label(engine_status_text(&self.session.engine_status));
        match self.session.engine_status.clone() {
            EngineStatus::NotRunning => {
                if ui.button("Start rules").clicked() {
                    self.start_rule_engine();
                }
            }
            EngineStatus::Running(info) | EngineStatus::Stopped(info) => {
                if ui.button("Stop rules").clicked() {
                    // Stopping the engine is an ordinary SIGTERM with the
                    // usual preview (architecture §5.4).
                    self.prepare_signal_for(
                        info.pid,
                        Some(info.start_time_ticks),
                        SignalKind::Term,
                    );
                }
            }
        }
    }

    // The newest message and how many escalations are waiting.
    fn draw_status_bar(&mut self, ui: &mut egui::Ui) {
        let message = match &self.session.last_message {
            Some(text) => make_printable(text.clone()),
            None => String::from("Select a process to see its details and actions."),
        };
        let waiting = self.session.pending_escalations.len();
        if waiting > 0 {
            ui.label(format!(
                "{}   |   {} SIGKILL escalation(s) waiting",
                message, waiting
            ));
        } else {
            ui.label(message);
        }
    }

    // View controls, export, and the process table.
    fn draw_process_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| self.draw_view_controls(ui));
        ui.horizontal(|ui| self.draw_export_controls(ui));
        ui.separator();
        self.draw_process_table(ui);
    }

    // Filter (FR-03), tree (FR-04), kernel threads (K-011), CPU mode (K-009).
    fn draw_view_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Filter:");
        if ui.text_edit_singleline(&mut self.filter_text).changed() {
            self.session.view_options.filter.name_contains = if self.filter_text.is_empty() {
                None
            } else {
                Some(self.filter_text.clone())
            };
            rebuild_view(&mut self.session);
        }
        let mut changed = false;
        changed |= ui
            .checkbox(&mut self.session.view_options.tree_mode, "Tree")
            .changed();
        changed |= ui
            .checkbox(
                &mut self.session.view_options.filter.show_kernel_threads,
                "Kernel threads",
            )
            .changed();
        let mut whole_machine = self.session.view_options.cpu_mode == CpuMode::WholeMachine;
        if ui
            .checkbox(&mut whole_machine, "CPU % of whole machine")
            .changed()
        {
            self.session.view_options.cpu_mode = if whole_machine {
                CpuMode::WholeMachine
            } else {
                CpuMode::PerCore
            };
        }
        if changed {
            rebuild_view(&mut self.session);
        }
    }

    // Export the visible list as CSV or JSON to a file (FR-19, Q-036).
    fn draw_export_controls(&mut self, ui: &mut egui::Ui) {
        ui.label("Export to:");
        ui.text_edit_singleline(&mut self.export_path);
        if ui.button("CSV").clicked() {
            self.export(false);
        }
        if ui.button("JSON").clicked() {
            self.export(true);
        }
    }

    // The table: clickable column headers sort (FR-02); clicking a row
    // selects that process by identity (SEC-01).
    fn draw_process_table(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| self.draw_table_header(ui));
        let row_height = ui.text_style_height(&egui::TextStyle::Monospace) + 4.0;
        let row_count = self.session.rows.len();
        // show_rows only draws the rows that are on screen, so thousands of
        // processes stay fast (NFR-08).
        egui::ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            row_height,
            row_count,
            |ui, visible| self.draw_table_rows(ui, visible),
        );
    }

    fn draw_table_header(&mut self, ui: &mut egui::Ui) {
        let columns = [
            ("PID", SortColumn::Pid, 70.0),
            ("USER", SortColumn::User, 90.0),
            ("S", SortColumn::State, 24.0),
            ("NI", SortColumn::Nice, 34.0),
            ("CPU%", SortColumn::Cpu, 60.0),
            ("MEM", SortColumn::Memory, 70.0),
            ("THR", SortColumn::Threads, 40.0),
            ("COMMAND", SortColumn::Name, 300.0),
        ];
        for (title, column, width) in columns {
            let marker = if self.session.view_options.sort_column == column {
                if self.session.view_options.ascending {
                    " ^"
                } else {
                    " v"
                }
            } else {
                ""
            };
            let button = egui::Button::new(format!("{}{}", title, marker));
            if ui.add_sized([width, 18.0], button).clicked() {
                if self.session.view_options.sort_column == column {
                    self.session.view_options.ascending = !self.session.view_options.ascending;
                } else {
                    self.session.view_options.sort_column = column;
                    // Numbers start highest first, names A to Z (like htop).
                    self.session.view_options.ascending =
                        column == SortColumn::Name || column == SortColumn::User;
                }
                rebuild_view(&mut self.session);
            }
        }
    }

    fn draw_table_rows(&mut self, ui: &mut egui::Ui, visible: std::ops::Range<usize>) {
        let cpu_count = match &self.session.snapshot {
            Some(snapshot) => snapshot.system.cpu_count,
            None => 1,
        };
        let mut clicked: Option<ProcessInfo> = None;
        for index in visible {
            let row = &self.session.rows[index];
            let process = &row.process;
            let is_selected = match &self.session.selected {
                Some(selected) => {
                    selected.pid == process.pid
                        && selected.start_time_ticks == process.start_time_ticks
                }
                None => false,
            };
            let text = format!(
                "{:>7} {:<10} {} {:>3} {:>6} {:>8} {:>4}  {}{}",
                process.pid,
                truncate(make_printable(process.user_name.clone()), 10),
                process.state,
                process.nice,
                format_cpu(
                    process.cpu_percent_per_core,
                    self.session.view_options.cpu_mode,
                    cpu_count
                ),
                format_kib(process.rss_kib),
                process.thread_count,
                "  ".repeat(row.depth as usize),
                command_text(process)
            );
            let label =
                egui::Button::selectable(is_selected, egui::RichText::new(text).monospace());
            if ui.add(label).clicked() {
                clicked = Some(process.clone());
            }
        }
        if let Some(process) = clicked {
            self.select(process);
        }
    }

    // The right panel: details of the selected process and its actions.
    fn draw_side_panel(&mut self, ui: &mut egui::Ui) {
        let process = match selected_process(&self.session) {
            Some(process) => process,
            None => {
                ui.label("No process selected.");
                return;
            }
        };
        ui.heading(format!(
            "{} (PID {})",
            make_printable(process.name.clone()),
            process.pid
        ));
        ui.label(format!("Command: {}", command_text(&process)));
        ui.label(format!(
            "User {}   State {}   Nice {}   Threads {}",
            make_printable(process.user_name.clone()),
            process.state,
            process.nice,
            process.thread_count
        ));
        ui.label(format!(
            "Memory {} ({:.1}%)",
            format_kib(process.rss_kib),
            process.memory_percent
        ));
        ui.separator();

        ui.label("Send a signal (a preview is shown first):");
        ui.horizontal(|ui| {
            ui.label("Escalate to SIGKILL after (ms):");
            ui.text_edit_singleline(&mut self.escalation_text);
        });
        let mut chosen: Option<SignalKind> = None;
        ui.horizontal(|ui| {
            if ui.button("End (SIGTERM)").clicked() {
                chosen = Some(SignalKind::Term);
            }
            if ui.button("Kill (SIGKILL)").clicked() {
                chosen = Some(SignalKind::Kill);
            }
            if ui.button("Pause (SIGSTOP)").clicked() {
                chosen = Some(SignalKind::Stop);
            }
            if ui.button("Continue (SIGCONT)").clicked() {
                chosen = Some(SignalKind::Cont);
            }
        });
        if let Some(signal) = chosen {
            self.prepare_signal_for(process.pid, Some(process.start_time_ticks), signal);
        }
        ui.separator();

        ui.label("Change priority (every thread):");
        ui.add(egui::Slider::new(&mut self.renice_value, NICE_MIN..=NICE_MAX).text("nice"));
        if ui.button("Renice...").clicked() {
            let context = user_context("gui");
            match prepare_renice(
                process.pid,
                Some(process.start_time_ticks),
                self.renice_value,
                &context,
            ) {
                Ok(prepared) => self.confirm = Some(PendingConfirm::Renice(prepared)),
                Err(outcome) => add_message(&mut self.session, outcome.message),
            }
        }
    }

    // The audit log page (FR-12): filters, a reload button, newest first.
    fn draw_log_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Action:");
            ui.add(egui::TextEdit::singleline(&mut self.log_action).desired_width(90.0));
            ui.label("Result:");
            ui.add(egui::TextEdit::singleline(&mut self.log_result).desired_width(120.0));
            ui.label("Name:");
            ui.add(egui::TextEdit::singleline(&mut self.log_name).desired_width(120.0));
            if ui.button("Apply / reload").clicked() {
                self.reload_log();
            }
        });
        ui.label(format!(
            "{} entries from {}",
            self.log_entries.len(),
            audit_log_path()
        ));
        ui.separator();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| self.draw_log_rows(ui));
    }

    fn draw_log_rows(&mut self, ui: &mut egui::Ui) {
        let mut index = self.log_entries.len();
        while index > 0 {
            index -= 1;
            let entry = &self.log_entries[index];
            let target = match (entry.target_pid, &entry.target_name) {
                (Some(pid), Some(name)) => format!("{} {}", pid, make_printable(name.clone())),
                _ => String::from("-"),
            };
            let detail = match &entry.signal {
                Some(signal) => signal.clone(),
                None => match entry.nice_after {
                    Some(nice) => format!("nice -> {}", nice),
                    None => String::from("-"),
                },
            };
            ui.label(
                egui::RichText::new(format!(
                    "{}  {:<4} {:<5} {:<11} {:<10} {:<22} {:<17} {}",
                    format_time_utc(entry.time_ms),
                    entry.interface,
                    entry.trigger,
                    entry.action,
                    detail,
                    target,
                    entry.result,
                    make_printable(entry.message.clone())
                ))
                .monospace(),
            );
        }
    }

    // The preview dialog (FR-07): nothing happens until "Confirm".
    fn draw_confirm_dialog(&mut self, ctx: egui::Context) {
        if self.confirm.is_none() {
            return;
        }
        let mut answer: Option<bool> = None;
        let lines = self.confirm_lines();
        egui::Modal::new(egui::Id::new("confirm")).show(&ctx, |ui| {
            for line in &lines {
                ui.label(line);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Confirm").clicked() {
                    answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
            });
        });
        match answer {
            Some(true) => self.carry_out_confirmed(),
            Some(false) => self.cancel_confirmed(),
            None => {}
        }
    }

    // The text of the preview: target, plan and warnings.
    fn confirm_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match &self.confirm {
            Some(PendingConfirm::Signal(prepared)) => {
                lines.push(format!(
                    "Send {} to PID {} ({}), user {}, state {}?",
                    signal_name(prepared.signal),
                    prepared.target.pid,
                    make_printable(prepared.target.name.clone()),
                    make_printable(prepared.user_name.clone()),
                    prepared.state
                ));
                lines.push(format!(
                    "Command: {}",
                    make_printable(prepared.cmdline.clone())
                ));
                if let Some(wait) = prepared.escalation_wait_ms {
                    lines.push(format!(
                        "Then SIGKILL after {} ms if it is still running.",
                        wait
                    ));
                }
                for warning in &prepared.warnings {
                    lines.push(format!("Warning: {}", warning));
                }
            }
            Some(PendingConfirm::Renice(prepared)) => {
                lines.push(format!(
                    "Renice PID {} ({}) from {} to {} on all {} thread(s)?",
                    prepared.target.pid,
                    make_printable(prepared.target.name.clone()),
                    prepared.current_nice,
                    prepared.new_nice,
                    prepared.thread_ids.len()
                ));
                for warning in &prepared.warnings {
                    lines.push(format!("Warning: {}", warning));
                }
            }
            None => {}
        }
        lines
    }

    fn carry_out_confirmed(&mut self) {
        let context = user_context("gui");
        match self.confirm.take() {
            Some(PendingConfirm::Signal(prepared)) => {
                let (outcome, pending) = send_prepared_signal(prepared, &context);
                if let Some(pending) = pending {
                    self.session.pending_escalations.push(pending);
                }
                add_message(&mut self.session, outcome.message);
            }
            Some(PendingConfirm::Renice(prepared)) => {
                let outcome = apply_renice(prepared, &context);
                let succeeded = outcome.status == ActionStatus::Success;
                add_message(&mut self.session, outcome.message);
                if succeeded {
                    run_tick(&mut self.session);
                }
            }
            None => {}
        }
    }

    fn cancel_confirmed(&mut self) {
        let context = user_context("gui");
        let outcome = match self.confirm.take() {
            Some(PendingConfirm::Signal(prepared)) => cancel_prepared_signal(prepared, &context),
            Some(PendingConfirm::Renice(prepared)) => cancel_prepared_renice(prepared, &context),
            None => return,
        };
        add_message(&mut self.session, outcome.message);
    }

    // Opens a pidfd and checks the target, then shows the preview.
    fn prepare_signal_for(&mut self, pid: i32, expected_start: Option<u64>, signal: SignalKind) {
        let wait = match self.escalation_text.trim().parse::<u64>() {
            Ok(wait) if wait > 0 && signal != SignalKind::Kill => Some(wait),
            _ => None,
        };
        let context = user_context("gui");
        match prepare_signal(pid, expected_start, signal, wait, &context) {
            Ok(prepared) => self.confirm = Some(PendingConfirm::Signal(prepared)),
            Err(outcome) => add_message(&mut self.session, outcome.message),
        }
    }

    // Selecting a row: remember the identity, and preset the nice slider.
    fn select(&mut self, process: ProcessInfo) {
        self.renice_value = process.nice;
        self.session.selected = Some(crate::model::ProcessIdentity {
            pid: process.pid,
            start_time_ticks: process.start_time_ticks,
            name: process.name,
        });
    }

    // Writes the visible list to the export path (FR-19).
    fn export(&mut self, as_json: bool) {
        let mut list = Vec::new();
        for row in &self.session.rows {
            list.push(row.process.clone());
        }
        let cpu_count = match &self.session.snapshot {
            Some(snapshot) => snapshot.system.cpu_count,
            None => 1,
        };
        let text = if as_json {
            match processes_to_json(&list) {
                Ok(text) => text,
                Err(error) => {
                    add_message(&mut self.session, error);
                    return;
                }
            }
        } else {
            processes_to_csv(&list, self.session.view_options.cpu_mode, cpu_count)
        };
        let message = match std::fs::write(&self.export_path, text) {
            Ok(()) => format!(
                "Exported {} processes to {} (command lines may contain private data)",
                list.len(),
                self.export_path
            ),
            Err(error) => format!("could not write {}: {}", self.export_path, error),
        };
        add_message(&mut self.session, message);
    }

    // Re-reads the audit log and applies the filter fields.
    fn reload_log(&mut self) {
        let filter = AuditFilter {
            since_ms: None,
            action: non_empty(self.log_action.clone()),
            result: non_empty(self.log_result.clone()),
            trigger: None,
            target_pid: None,
            target_name: non_empty(self.log_name.clone()),
        };
        match read_audit_log(audit_log_path()) {
            Ok(result) => self.log_entries = filter_audit_entries(&result.entries, &filter),
            Err(error) => add_message(&mut self.session, error),
        }
    }

    // E1b: starts `lpm watch` as a separate process in its own process
    // group, so it keeps running after this window closes (ADR-006).
    fn start_rule_engine(&mut self) {
        let program = match std::env::current_exe() {
            Ok(path) => path,
            Err(error) => {
                add_message(
                    &mut self.session,
                    format!("could not find the lpm program: {}", error),
                );
                return;
            }
        };
        let mut command = Command::new(program);
        command
            .arg("watch")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        set_own_process_group(&mut command);
        match command.spawn() {
            Ok(child) => {
                add_message(
                    &mut self.session,
                    format!("started the rule engine (PID {})", child.id()),
                );
                self.spawned_engine = Some(child);
            }
            Err(error) => add_message(
                &mut self.session,
                format!("could not start `lpm watch`: {}", error),
            ),
        }
    }
}

// Puts a started program in its own process group, so closing the
// terminal or window that started it doesn't stop it.
#[cfg(unix)]
fn set_own_process_group(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
}

#[cfg(not(unix))]
fn set_own_process_group(_command: &mut Command) {}

// The default export file: lpm-export in the home folder (Q-036).
fn default_export_path() -> String {
    match std::env::var("HOME") {
        Ok(home) => format!("{}/lpm-export.csv", home),
        Err(_) => String::from("lpm-export.csv"),
    }
}

fn non_empty(text: String) -> Option<String> {
    if text.trim().is_empty() {
        None
    } else {
        Some(text.trim().to_string())
    }
}

// Shortens text to `width` characters for a fixed-width column.
fn truncate(text: String, width: usize) -> String {
    let mut result = String::new();
    for character in text.chars() {
        if result.chars().count() >= width {
            break;
        }
        result.push(character);
    }
    result
}
