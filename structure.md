# Code base structure

**Status:** Person A's part (P-025) and Person B's part (P-031) are both
written. The function lists with reasons are in `design/architecture.md`
§11 (Person A) and §12 (Person B); this file is the exact list as built.

## Application code

One Cargo package, one binary named `lpm` (ADR-001). One file per module,
all directly in `src/` (no sub-folders, so every `mod` line lives in `main.rs`).
66 unit tests (`cargo test`): 45 for Person A, 21 for Person B.

| File | Owner | What it holds | Functions (private ones in brackets) |
|---|---|---|---|
| `Cargo.toml` | shared | Package `lpm`, edition 2024. Crates: serde (derive), serde_json, ratatui 0.29 (with crossterm); rustix (`process`, `event`, `fs`, `param`; Linux only, K-049); eframe 0.35 (GUI, glow renderer, K-059) | — |
| `src/main.rs` | shared | `mod` lines; reads the subcommand and calls its `run_*` function | `main`, (`print_help`, `refuse_if_setuid`) |
| `src/model.rs` | shared | Plain structs and enums (below), and the exit codes `EXIT_SUCCESS`, `EXIT_NO_MATCH`, `EXIT_USAGE`, `EXIT_FATAL` | none (data only) |
| `src/proc_reader.rs` | A | Reads and parses `/proc`. Structs `StatFields`, `StatusFields`, `CpuTotals`, `MemoryTotals`, `LoadAverages`. Constants `PF_KTHREAD`, `CGROUP_LIMIT_FILES` | `list_pids`, `read_text_file`, `parse_stat`, `parse_status`, `parse_cmdline`, `read_process`, `read_process_identity`, `list_thread_ids`, `read_thread_start_time`, `parse_cpu_totals`, `count_cpus`, `parse_meminfo`, `parse_loadavg`, `parse_uptime`, `count_open_files`, `parse_cgroup`, `read_cgroup_limits`, `read_process_details`, (`is_kernel_thread_flag`, `parse_i32_field`, `parse_u32_field`, `parse_u64_field`) |
| `src/users.rs` | A | UID → user name. Struct `UserTable` | `parse_passwd`, `load_user_table`, `user_name_for_uid` |
| `src/sampler.rs` | A | CPU %, memory %, snapshots. Struct `Sampler` | `new_sampler`, `take_snapshot`, `compute_process_cpu_percent`, `compute_system_cpu_percent`, `convert_to_whole_machine`, `compute_memory_percent`, `compute_lifetime_cpu_percent`, `apply_lifetime_cpu_percent`, `current_time_ms`, (`read_clock_ticks_per_second`) |
| `src/process_view.rs` | A | Sort, filter, tree, children, groups | `sort_processes`, `compare_by_column`, `process_matches_filter`, `apply_filter`, `build_tree`, `find_children`, `group_by_user`, `group_by_name`, (`compare_processes`, `compare_numbers`, `add_with_children`, `group_by_keys`) |
| `src/format.rs` | A | Text helpers for every interface | `make_printable`, `format_kib`, `format_percent`, `format_cpu`, `command_text`, `format_uptime`, `state_description` |
| `src/export.rs` | A | CSV and JSON export | `csv_escape_field`, `csv_header`, `process_to_csv_row`, `processes_to_csv`, `processes_to_json` |
| `src/history.rs` | A | `lpm record` / `lpm history`. Structs `HistoryRow`, `HistorySummary` | `record_samples`, `history_header`, `history_row`, `parse_history_text`, `summarize_history`, (`parse_history_line`, `split_csv_line`, `summarize_one_process`) |
| `src/session.rs` | A (+B) | Shared TUI/GUI tick. Struct `InteractiveSession` (Person B added `interface_name`, `pending_escalations`, `engine_status`; `run_tick` also checks escalations and the engine), constant `DEFAULT_REFRESH_INTERVAL_MS` | `default_live_view_options`, `new_session`, `tick_is_due`, `time_until_next_tick`, `run_tick`, `rebuild_view`, `selected_index`, `selected_process`, `move_selection`, `select_first_match`, `add_message`, (`identity_of`) |
| `src/tui.rs` | A (+B) | Live terminal view (`lpm top`). Enum `TuiMode` (B added `ConfirmKill`, `ConfirmRenice`), struct `TuiState` (B added `prepared_signal`, `prepared_renice`, `quit_asked`) | `run_tui`, (`main_loop`, `wait_for_key`, `handle_key`, `handle_normal_key`, `handle_search_key`, `handle_filter_key`, `handle_details_key`, `open_details`, `page_size`, `sort_highest_first`, `next_sort_column`, `draw_screen`, `draw_summary_bar`, `view_settings_text`, `draw_process_table`, `draw_status_line`, `draw_details_popup`, `centered_area`; added by B: `request_quit`, `open_kill_preview`, `handle_confirm_kill_key`, `open_renice_preview`, `handle_confirm_renice_key`, `draw_kill_preview`, `draw_renice_preview`, `draw_popup`, `pending_text`) |
| `src/cli_view.rs` | A | Viewing subcommands | `run_list`, `run_tree`, `run_info`, `run_summary`, `run_groups`, `run_export`, `run_record`, `run_history`, `run_top`, `parse_view_options`, `parse_pid`, `print_process_table`, `print_details`, `print_summary`, `print_groups`, `print_view_help`, (`run_list_or_tree`, `default_cli_view_options`, `parse_sort_column`, `parse_state`, `parse_positive_number`, `next_value`, `wants_help`, `one_snapshot`, `visible_rows`, `usage_error`, `fatal_error`, `join_numbers`, `print_history_summaries`) |
| `src/actions.rs` | B | The only code that signals or renices: pidfd, start-time proof, escalation, renice of every thread, audit of every outcome. Enums `SignalKind`, `ActionStatus`; structs `ActionOutcome`, `ActionContext`, `PreparedSignal`, `PendingEscalation`, `PreparedRenice`; type `PidHandle`; constants `NICE_MIN`, `NICE_MAX`, `COMM_MAX_LENGTH` | `user_context`, `parse_signal_name`, `signal_name`, `status_text`, `prepare_signal`, `send_prepared_signal`, `cancel_prepared_signal`, `wait_and_escalate`, `check_pending_escalations`, `cancel_pending_escalations`, `prepare_signals_by_name`, `name_matches`, `prepare_renice`, `apply_renice`, `cancel_prepared_renice`, `record_rule_warning`, `record_engine_event`, (`open_and_check_target`, `deliver_signal`, `escalate_now`, `record_exited_before_escalation`, `target_warnings`, `count_children`, `name_of_user`, `refused`, `exited`, `base_entry`, `fill_target`, `audit_and_return`, `open_pid_handle`, `handle_has_exited`, `wait_for_exit_until`, `wait_for_exit`, `send_signal_on_handle`, `set_thread_nice`) |
| `src/audit.rs` | B | Audit log (JSON Lines): private folder and file, O_NOFOLLOW, one locked write per line, tolerant reader, filters, UTC time format. Structs `AuditEntry`, `AuditFilter`, `AuditReadResult` | `new_audit_entry`, `entry_to_line`, `append_audit_entry`, `read_audit_log`, `parse_audit_line`, `filter_audit_entries`, `format_time_utc`, `parse_relative_duration_ms`, `current_effective_uid`, `prepare_private_folder`, (`civil_from_days`, `open_log_for_append`) |
| `src/rules.rs` | B | Rules file parser (one line per rule). Enums `Metric`, `Comparison`, `RuleAction`; struct `Rule` | `load_rules_file`, `parse_rules_text`, `parse_rule_line`, `rule_matches_process`, `metric_value`, `test_passes`, `parse_size_kib`, `parse_duration_ms`, `split_rule_tokens`, (`parse_test`, `push_word`, `next_token`, `expect_word`, `check_rules_file_owner`) |
| `src/rule_engine.rs` | B | When a rule fires, and carrying out its action. Structs `RuleTracker`, `RuleEngine`, `RuleFiring` | `new_rule_engine`, `evaluate_rules`, `execute_firing` |
| `src/engine_lock.rs` | B | Only one `lpm watch` per user (flock). Structs `EngineInfo`, `EngineLock`; enum `EngineStatus` | `try_become_engine`, `read_engine_status`, `engine_status_text`, `lock_fallback_warning` |
| `src/paths.rs` | B | XDG file locations | `state_dir`, `config_dir`, `audit_log_path`, `rules_file_path`, `engine_lock_path`, `parent_folder`, (`xdg_dir`) |
| `src/gui.rs` | B | Desktop window (`lpm gui`). Enums `Page`, `PendingConfirm`; struct `GuiApp` (implements `eframe::App`) | `run_gui`, (`logic`, `ui`, `on_exit`, `draw_top_bar`, `draw_page_and_engine_buttons`, `draw_status_bar`, `draw_process_page`, `draw_view_controls`, `draw_export_controls`, `draw_process_table`, `draw_table_header`, `draw_table_rows`, `draw_side_panel`, `draw_log_page`, `draw_log_rows`, `draw_confirm_dialog`, `confirm_lines`, `carry_out_confirmed`, `cancel_confirmed`, `prepare_signal_for`, `select`, `export`, `reload_log`, `start_rule_engine`, `set_own_process_group`, `default_export_path`, `non_empty`, `truncate`) |
| `src/cli_action.rs` | B | Acting subcommands (`kill`, `renice`, `log`, `rules`, `watch`, `gui`) | `run_kill`, `run_renice`, `run_log`, `run_rules`, `run_watch`, `run_gui`, (`print_signal_preview`, `print_renice_preview`, `ask_yes_no`, `print_outcome`, `report_outcome`, `warn_if_root`, `wants_help`, `next_value`, `usage_error`) |

Unit tests sit at the bottom of each file in a `#[cfg(test)] mod tests`
block, the way The Rust Book chapter 11 shows. The saved `/proc` text they
use is written inside the tests, so no separate fixtures folder (K-047).

## `model.rs` structs (shared, from architecture §2)

| Struct / enum | Fields |
|---|---|
| `ProcessIdentity` | `pid: i32`, `start_time_ticks: u64`, `name: String` |
| `ProcessInfo` | `pid`, `ppid`, `start_time_ticks`, `name`, `cmdline: String`, `state: char`, `effective_uid: u32`, `user_name: String`, `nice: i32`, `thread_count: u32`, `rss_kib: u64`, `memory_percent: f64`, `cpu_percent_per_core: Option<f64>`, `cpu_ticks: u64`, `is_kernel_thread: bool` |
| `SystemInfo` | `cpu_percent: Option<f64>`, `cpu_count: u32`, `memory_total_kib`, `memory_available_kib`, `memory_used_kib: u64`, `load_1`, `load_5`, `load_15: f64`, `uptime_seconds: f64`, `process_count: u32` |
| `Snapshot` | `taken_at_ms: u64`, `system: SystemInfo`, `processes: Vec<ProcessInfo>` |
| `CpuMode` | `PerCore`, `WholeMachine` |
| `SortColumn` | `Pid`, `Ppid`, `User`, `State`, `Nice`, `Cpu`, `Memory`, `Threads`, `Name` |
| `Filter` | `name_exact: Option<String>`, `name_contains: Option<String>`, `user: Option<String>`, `state: Option<char>`, `show_kernel_threads: bool` |
| `ViewOptions` | `sort_column`, `ascending: bool`, `filter: Filter`, `tree_mode: bool`, `cpu_mode: CpuMode` |
| `TreeRow` | `process: ProcessInfo`, `depth: u32` |
| `GroupTotal` | `key: String`, `process_count: u32`, `cpu_percent: f64`, `rss_kib: u64` |
| `ProcessDetails` | `info: ProcessInfo`, `status_lines: Vec<String>`, `children: Vec<i32>`, `cgroup_path: Option<String>`, `cgroup_limits: Vec<(String, String)>`, `open_file_count: Option<u32>`, `thread_ids: Vec<i32>` |

`ProcessInfo` derives `Clone`, `Debug` and serde's `Serialize` (for JSON
export). Person B adds their own structs (`ActionOutcome`, `AuditEntry`, …)
to `model.rs` together with Person A (work split, `roadmap.md`).

## Repository files (non-code)

| File | Purpose |
|---|---|
| `CLAUDE.md` | Rules for AI agents working on the project |
| `project.md` | Survey findings and functional requirements (owner-controlled) |
| `structure.md` | This file |
| `changelog.md` | Log of every change |
| `prompt.md` | Log of every prompt given to an agent |
| `README.md` | Project title |
| `Project - Fall 2026.pdf` | Course specification |
| `.gitignore` | Files git ignores |

## Agent system and design state (not application code)

| Path | Purpose |
|---|---|
| `.claude/agents/master.md` | Master orchestrator agent (main session) |
| `.claude/agents/architect.md`, `researcher.md`, `requirements-analyst.md`, `design-critic.md`, `security-auditor.md`, `feasibility-analyst.md`, `knowledge-curator.md` | Read-only design specialists |
| `.claude/profiles/design-research.json` | Strict read-only session profile (only the logs are writable) |
| `.claude/profiles/design-edit.json` | Design-document editing profile (`design/*.md` and the logs) |
| `.claude/hooks/design-guard.sh` | Blocks every write outside the profile's allowlist, and all shell commands |
| `.claude/hooks/session-context.sh` | Gives agents the current time, the profile and the phase on each prompt |
| `design/STATUS.md` | Current phase, authorized scope, approvals, milestones, blockers |
| `design/decisions.md` | Architecture decision records (ADRs) |
| `design/architecture.md` | Architecture, and the function list (§11) |
| `design/research.md` | Research findings with VERIFIED/SECONDARY/ASSUMPTION labels |
| `design/risks.md` | Risk register |
| `design/reviews.md` | Design reviews and the evaluation framework |
| `design/questions.md` | Open questions for the owner |
| `design/knowledge.md` | Knowledge base: owner decisions, agent decisions, verified facts, lessons |
| `design/roadmap.md` | Phase roadmap and work split |
| `design/constants.md` | Register of every numeric constant: value, basis, status |
| `design/test-spec.md` | Test specification: fixtures, unit, functional, safety and non-functional tests |
