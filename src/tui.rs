// tui.rs
//
// The live terminal view, `lpm top` (FR-11). (Person A, §11.9)
// Built with ratatui + crossterm (K-030). Keys follow htop (K-040).
//
// The loop: draw the screen, wait for a key until the next tick is due,
// handle the key, take a new snapshot when the refresh interval has passed.
// Everything is single-threaded (ADR-005).
//
// ratatui::init() installs a panic hook that puts the terminal back to
// normal, and ratatui::restore() does the same on a normal exit, so the
// terminal is always left usable (NFR-11).
//
// Kill and renice keys (F9/k, F7/F8) need Person B's actions module. Until
// it exists they show a message (hand-over contract, architecture §11.11).

use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::crossterm::terminal;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Row, Table, TableState};

use crate::format::{
    command_text, format_cpu, format_kib, format_percent, format_uptime, make_printable,
    state_description,
};
use crate::model::{CpuMode, ProcessDetails, SortColumn};
use crate::proc_reader::read_process_details;
use crate::process_view::find_children;
use crate::session::{
    InteractiveSession, add_message, move_selection, new_session, rebuild_view, run_tick,
    select_first_match, selected_index, selected_process, tick_is_due, time_until_next_tick,
};

// What the keyboard is doing right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TuiMode {
    // Moving around the list.
    Normal,
    // Typing a search (F3 or /): jumps to the first match.
    Search,
    // Typing a filter (F4 or \): hides everything that doesn't match.
    Filter,
    // Looking at the details popup (Enter).
    Details,
}

// The TUI's own state, apart from the shared session.
#[derive(Clone, Debug)]
pub struct TuiState {
    pub mode: TuiMode,
    // The text being typed in Search or Filter mode.
    pub input_text: String,
    // Filled when the details popup is open.
    pub details: Option<ProcessDetails>,
    pub quit: bool,
}

// Runs the live view until the user quits (FR-11).
pub fn run_tui(cpu_mode: CpuMode, refresh_interval_ms: u64) -> Result<(), String> {
    let mut session = new_session(cpu_mode, refresh_interval_ms);
    run_tick(&mut session);
    let mut tui_state = TuiState {
        mode: TuiMode::Normal,
        input_text: String::new(),
        details: None,
        quit: false,
    };

    let mut terminal = ratatui::init();
    let result = main_loop(&mut terminal, &mut tui_state, &mut session);
    ratatui::restore();
    result
}

// Draw, wait for a key, handle it, tick. Separate from run_tui so that
// ratatui::restore() always runs, even when drawing fails.
fn main_loop(
    terminal: &mut DefaultTerminal,
    tui_state: &mut TuiState,
    session: &mut InteractiveSession,
) -> Result<(), String> {
    loop {
        // The one closure ratatui needs: "draw this frame" (ADR-013).
        if let Err(error) = terminal.draw(|frame| draw_screen(frame, tui_state, session)) {
            return Err(format!("could not draw the screen: {}", error));
        }

        let wait = time_until_next_tick(session, Instant::now());
        if let Some(key) = wait_for_key(wait) {
            handle_key(tui_state, session, key);
        }
        if tui_state.quit {
            return Ok(());
        }
        if tick_is_due(session, Instant::now()) {
            run_tick(session);
        }
    }
}

// Waits up to `timeout` for a key press. None when the time ran out, so
// the loop can take the next snapshot.
fn wait_for_key(timeout: Duration) -> Option<KeyEvent> {
    match event::poll(timeout) {
        Ok(true) => match event::read() {
            // Only presses; Windows terminals also report releases.
            Ok(Event::Key(key)) if key.kind == KeyEventKind::Press => Some(key),
            _ => None,
        },
        _ => None,
    }
}

// Sends the key to the handler for the current mode.
fn handle_key(tui_state: &mut TuiState, session: &mut InteractiveSession, key: KeyEvent) {
    match tui_state.mode {
        TuiMode::Normal => handle_normal_key(tui_state, session, key),
        TuiMode::Search => handle_search_key(tui_state, session, key),
        TuiMode::Filter => handle_filter_key(tui_state, session, key),
        TuiMode::Details => handle_details_key(tui_state, key),
    }
}

// Keys while moving around the list (htop's keys, K-040).
fn handle_normal_key(tui_state: &mut TuiState, session: &mut InteractiveSession, key: KeyEvent) {
    match key.code {
        KeyCode::Up => move_selection(session, -1),
        KeyCode::Down => move_selection(session, 1),
        KeyCode::PageUp => move_selection(session, -page_size()),
        KeyCode::PageDown => move_selection(session, page_size()),
        KeyCode::Home => move_selection(session, -(session.rows.len() as i32)),
        KeyCode::End => move_selection(session, session.rows.len() as i32),
        KeyCode::F(10) | KeyCode::Char('q') => tui_state.quit = true,
        KeyCode::F(3) | KeyCode::Char('/') => {
            tui_state.mode = TuiMode::Search;
            tui_state.input_text = String::new();
        }
        KeyCode::F(4) | KeyCode::Char('\\') => {
            tui_state.mode = TuiMode::Filter;
            tui_state.input_text = match &session.view_options.filter.name_contains {
                Some(text) => text.clone(),
                None => String::new(),
            };
        }
        KeyCode::F(5) | KeyCode::Char('t') => {
            session.view_options.tree_mode = !session.view_options.tree_mode;
            rebuild_view(session);
        }
        KeyCode::F(6) | KeyCode::Char('>') | KeyCode::Char('<') => {
            session.view_options.sort_column = next_sort_column(session.view_options.sort_column);
            rebuild_view(session);
        }
        KeyCode::Char('I') => {
            session.view_options.ascending = !session.view_options.ascending;
            rebuild_view(session);
        }
        KeyCode::Char('P') => sort_highest_first(session, SortColumn::Cpu),
        KeyCode::Char('M') => sort_highest_first(session, SortColumn::Memory),
        KeyCode::Char('K') => {
            let filter = &mut session.view_options.filter;
            filter.show_kernel_threads = !filter.show_kernel_threads;
            rebuild_view(session);
        }
        KeyCode::Char('c') => {
            session.view_options.cpu_mode = match session.view_options.cpu_mode {
                CpuMode::PerCore => CpuMode::WholeMachine,
                CpuMode::WholeMachine => CpuMode::PerCore,
            };
        }
        KeyCode::Enter => open_details(tui_state, session),
        KeyCode::F(9)
        | KeyCode::Char('k')
        | KeyCode::F(7)
        | KeyCode::Char(']')
        | KeyCode::F(8)
        | KeyCode::Char('[') => add_message(
            session,
            String::from("kill/renice: needs Person B's actions module (not written yet)"),
        ),
        _ => {}
    }
}

// Typing a search: every key jumps to the first match; Enter or Esc
// goes back to the list.
fn handle_search_key(tui_state: &mut TuiState, session: &mut InteractiveSession, key: KeyEvent) {
    match key.code {
        KeyCode::Enter | KeyCode::Esc => tui_state.mode = TuiMode::Normal,
        KeyCode::Backspace => {
            tui_state.input_text.pop();
        }
        KeyCode::Char(character) => tui_state.input_text.push(character),
        _ => {}
    }
    select_first_match(session, tui_state.input_text.clone());
}

// Typing a filter: the list is filtered while typing. Enter keeps it,
// Esc removes it (like htop).
fn handle_filter_key(tui_state: &mut TuiState, session: &mut InteractiveSession, key: KeyEvent) {
    match key.code {
        KeyCode::Enter => tui_state.mode = TuiMode::Normal,
        KeyCode::Esc => {
            tui_state.mode = TuiMode::Normal;
            tui_state.input_text = String::new();
        }
        KeyCode::Backspace => {
            tui_state.input_text.pop();
        }
        KeyCode::Char(character) => tui_state.input_text.push(character),
        _ => {}
    }
    session.view_options.filter.name_contains = if tui_state.input_text.is_empty() {
        None
    } else {
        Some(tui_state.input_text.clone())
    };
    rebuild_view(session);
}

// Any of Esc, Enter or q closes the details popup.
fn handle_details_key(tui_state: &mut TuiState, key: KeyEvent) {
    match key.code {
        KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
            tui_state.mode = TuiMode::Normal;
            tui_state.details = None;
        }
        _ => {}
    }
}

// Reads the details of the selected process and opens the popup (FR-05).
fn open_details(tui_state: &mut TuiState, session: &mut InteractiveSession) {
    let process = match selected_process(session) {
        Some(process) => process,
        None => return,
    };
    let children = match &session.snapshot {
        Some(snapshot) => find_children(&snapshot.processes, process.pid),
        None => Vec::new(),
    };
    match read_process_details(process.pid, children) {
        Some(mut details) => {
            // Keep the CPU % from the live view; a fresh read has none.
            details.info.cpu_percent_per_core = process.cpu_percent_per_core;
            details.info.user_name = process.user_name.clone();
            details.info.memory_percent = process.memory_percent;
            tui_state.details = Some(details);
            tui_state.mode = TuiMode::Details;
        }
        None => add_message(session, format!("process {} has exited", process.pid)),
    }
}

// How many rows PageUp / PageDown move: one screen of table rows, like
// htop. The screen height minus the 3 summary lines, the table header and
// the status line (the layout in draw_screen).
fn page_size() -> i32 {
    let lines_not_in_table = 5;
    match terminal::size() {
        Ok((_columns, rows)) => {
            let table_rows = rows as i32 - lines_not_in_table;
            if table_rows < 1 { 1 } else { table_rows }
        }
        Err(_) => 1,
    }
}

// Sorts by a column, highest first (htop's P and M keys).
fn sort_highest_first(session: &mut InteractiveSession, column: SortColumn) {
    session.view_options.sort_column = column;
    session.view_options.ascending = false;
    rebuild_view(session);
}

// The column after this one, for F6 / < / >.
fn next_sort_column(column: SortColumn) -> SortColumn {
    match column {
        SortColumn::Pid => SortColumn::Ppid,
        SortColumn::Ppid => SortColumn::User,
        SortColumn::User => SortColumn::State,
        SortColumn::State => SortColumn::Nice,
        SortColumn::Nice => SortColumn::Cpu,
        SortColumn::Cpu => SortColumn::Memory,
        SortColumn::Memory => SortColumn::Threads,
        SortColumn::Threads => SortColumn::Name,
        SortColumn::Name => SortColumn::Pid,
    }
}

// Draws the whole screen: summary at the top, the table, a status line,
// and the details popup on top when it is open.
fn draw_screen(frame: &mut Frame, tui_state: &TuiState, session: &InteractiveSession) {
    let areas = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .split(frame.area());

    draw_summary_bar(frame, areas[0], session);
    draw_process_table(frame, areas[1], session);
    draw_status_line(frame, areas[2], tui_state, session);

    if tui_state.mode == TuiMode::Details {
        if let Some(details) = &tui_state.details {
            draw_details_popup(frame, details, session);
        }
    }
}

// Three lines of system summary (FR-09) and the current view settings.
fn draw_summary_bar(frame: &mut Frame, area: Rect, session: &InteractiveSession) {
    let mut lines: Vec<Line> = Vec::new();
    match &session.snapshot {
        Some(snapshot) => {
            let system = &snapshot.system;
            lines.push(Line::from(format!(
                "Uptime {}   Load {:.2} {:.2} {:.2}   Tasks {}",
                format_uptime(system.uptime_seconds),
                system.load_1,
                system.load_5,
                system.load_15,
                system.process_count
            )));
            lines.push(Line::from(format!(
                "CPU {}% of {} cores   Memory {} used of {}",
                format_percent(system.cpu_percent),
                system.cpu_count,
                format_kib(system.memory_used_kib),
                format_kib(system.memory_total_kib)
            )));
        }
        None => lines.push(Line::from("No data yet")),
    }
    lines.push(Line::from(view_settings_text(session)));
    frame.render_widget(Paragraph::new(lines), area);
}

// "Sort: CPU, highest first | Tree: off | CPU: per core | Filter: ssh"
fn view_settings_text(session: &InteractiveSession) -> String {
    let options = &session.view_options;
    let direction = if options.ascending {
        "lowest first"
    } else {
        "highest first"
    };
    let tree = if options.tree_mode { "on" } else { "off" };
    let cpu_mode = match options.cpu_mode {
        CpuMode::PerCore => "per core",
        CpuMode::WholeMachine => "whole machine",
    };
    let filter = match &options.filter.name_contains {
        Some(text) => make_printable(text.clone()),
        None => String::from("none"),
    };
    let kernel = if options.filter.show_kernel_threads {
        "shown"
    } else {
        "hidden"
    };
    format!(
        "Sort: {:?}, {} | Tree: {} | CPU: {} | Filter: {} | Kernel threads: {}",
        options.sort_column, direction, tree, cpu_mode, filter, kernel
    )
}

// The process table. The selected row is shown in reverse video, not by
// colour alone (NFR-13).
fn draw_process_table(frame: &mut Frame, area: Rect, session: &InteractiveSession) {
    let cpu_count = match &session.snapshot {
        Some(snapshot) => snapshot.system.cpu_count,
        None => 1,
    };
    let cpu_mode = session.view_options.cpu_mode;

    let mut rows: Vec<Row> = Vec::new();
    for tree_row in &session.rows {
        let process = &tree_row.process;
        // Tree mode: indent the command like ps --forest.
        let mut command = String::new();
        if tree_row.depth > 0 {
            command.push_str(&"  ".repeat(tree_row.depth as usize));
            command.push_str("\\_ ");
        }
        command.push_str(&command_text(process));

        rows.push(Row::new(vec![
            process.pid.to_string(),
            make_printable(process.user_name.clone()),
            process.state.to_string(),
            process.nice.to_string(),
            format_cpu(process.cpu_percent_per_core, cpu_mode, cpu_count),
            format!("{:.1}", process.memory_percent),
            format_kib(process.rss_kib),
            process.thread_count.to_string(),
            command,
        ]));
    }

    let widths = [
        Constraint::Length(7),
        Constraint::Length(10),
        Constraint::Length(2),
        Constraint::Length(4),
        Constraint::Length(6),
        Constraint::Length(5),
        Constraint::Length(7),
        Constraint::Length(4),
        Constraint::Min(10),
    ];
    let header = Row::new(vec![
        "PID", "USER", "S", "NI", "CPU%", "MEM%", "RSS", "THR", "COMMAND",
    ])
    .style(Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED));
    let table = Table::new(rows, widths)
        .header(header)
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED));

    // A fresh TableState each frame; ratatui scrolls so the selected row
    // is visible.
    let mut table_state = TableState::default();
    table_state.select(selected_index(session));
    frame.render_stateful_widget(table, area, &mut table_state);
}

// The bottom line: what is being typed, the newest message, or key help.
fn draw_status_line(
    frame: &mut Frame,
    area: Rect,
    tui_state: &TuiState,
    session: &InteractiveSession,
) {
    let text = match tui_state.mode {
        TuiMode::Search => format!("Search: {}_   (Enter/Esc: done)", tui_state.input_text),
        TuiMode::Filter => format!(
            "Filter: {}_   (Enter: keep, Esc: clear)",
            tui_state.input_text
        ),
        TuiMode::Details => String::from("Esc/Enter: close details"),
        TuiMode::Normal => match &session.last_message {
            Some(message) => make_printable(message.clone()),
            None => String::from(
                "F3 / Search  F4 \\ Filter  F5 t Tree  F6 Sort  I Invert  P M  K Kernel  c CPU  Enter Details  F9 k Kill  q Quit",
            ),
        },
    };
    frame.render_widget(
        Paragraph::new(text).style(Style::new().add_modifier(Modifier::REVERSED)),
        area,
    );
}

// The details popup (FR-05, FR-17), drawn over the middle of the screen.
fn draw_details_popup(frame: &mut Frame, details: &ProcessDetails, session: &InteractiveSession) {
    let info = &details.info;
    let cpu_count = match &session.snapshot {
        Some(snapshot) => snapshot.system.cpu_count,
        None => 1,
    };
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(format!(
        "Name: {}   PID: {}   Parent: {}",
        make_printable(info.name.clone()),
        info.pid,
        info.ppid
    )));
    lines.push(Line::from(format!("Command: {}", command_text(info))));
    lines.push(Line::from(format!(
        "State: {} ({})   User: {}   Nice: {}   Threads: {}",
        info.state,
        state_description(info.state),
        make_printable(info.user_name.clone()),
        info.nice,
        info.thread_count
    )));
    lines.push(Line::from(format!(
        "CPU: {}%   Memory: {} ({:.1}%)",
        format_cpu(
            info.cpu_percent_per_core,
            session.view_options.cpu_mode,
            cpu_count
        ),
        format_kib(info.rss_kib),
        info.memory_percent
    )));
    let open_files = match details.open_file_count {
        Some(count) => count.to_string(),
        None => String::from("- (not readable)"),
    };
    lines.push(Line::from(format!(
        "Open files: {}   Children: {}",
        open_files,
        details.children.len()
    )));
    let cgroup = match &details.cgroup_path {
        Some(path) => make_printable(path.clone()),
        None => String::from("-"),
    };
    lines.push(Line::from(format!("Cgroup: {}", cgroup)));
    for (file_name, value) in &details.cgroup_limits {
        lines.push(Line::from(format!(
            "  {}: {}",
            file_name,
            make_printable(value.clone())
        )));
    }
    lines.push(Line::from(""));
    for status_line in &details.status_lines {
        lines.push(Line::from(make_printable(status_line.clone())));
    }

    let area = centered_area(frame.area());
    let block = Block::default()
        .borders(Borders::ALL)
        .title(format!(" Details: PID {} ", info.pid));
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

// A rectangle in the middle of the screen, with a margin of one tenth of
// the width and height on each side, for the popup.
fn centered_area(screen: Rect) -> Rect {
    let margin_x = screen.width / 10;
    let margin_y = screen.height / 10;
    Rect {
        x: screen.x + margin_x,
        y: screen.y + margin_y,
        width: screen.width.saturating_sub(margin_x * 2),
        height: screen.height.saturating_sub(margin_y * 2),
    }
}
