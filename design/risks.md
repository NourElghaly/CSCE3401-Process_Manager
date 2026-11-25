# Risk register

Severity: CRITICAL / HIGH / MEDIUM / LOW. Status: OPEN, MITIGATED, ACCEPTED (by owner), CLOSED.

| ID | Risk | Severity | Source | Mitigation (proposed) | Status |
|---|---|---|---|---|---|
| R-001 | `/proc` exists only on Linux; development is on macOS (arm64). Features can't be run or tested on the Mac. | HIGH | project.md §8 | Linux VM with a desktop (needed for the GUI). Parsing unit tests on saved `/proc` text can run on macOS. | OPEN |
| R-002 | Every Rust GUI library uses closures or other patterns that the CLAUDE.md style rules restrict. | MEDIUM | discussion of P-003 | Owner approves a specific, documented exception for the chosen library. Pick the library with the least advanced syntax. | OPEN |
| R-003 | Processes exit between listing `/proc` and reading their files. `.unwrap()` there would crash the tool (robustness is graded). | HIGH | project.md NFR-03 | Handle every `/proc` read with `match` / `if let` and skip vanished processes. | OPEN |
| R-004 | PID reuse: a PID can be recycled between lookup and signal, so the wrong process could be killed. | MEDIUM | project.md §6, K-026 | Mitigated by design (ADR-008): pidfd, start-time re-read, poll proof, same pidfd for escalation, no fallback. | OPEN (mitigated by design, not yet implemented) |
| R-005 | Design starts before the requirements are approved (waterfall step 1 is incomplete). Design work may need rework. | MEDIUM | STATUS.md B-1 | Owner approves the requirements first, or accepts the risk (Q-001). | CLOSED (P-006: requirements first) |
| R-006 | Agents' design-session restrictions can be bypassed by launching Claude Code without the design profile. | LOW | installation C-004 | Always launch with the profile commands in STATUS/README notes; the owner controls launches. | ACCEPTED (inherent) |
| R-007 | The GUI library may not render in an Apple Silicon Linux VM (egui's default wgpu fails on some software/virgl adapters). | HIGH | RES-002 | Build hello-world programs of the candidate libraries in the chosen VM before choosing; keep a fallback renderer (egui `glow`, iced tiny-skia). | OPEN |
| R-008 | Acting on the wrong process: PID reuse, 15-character `comm` truncation, zombie leaders with live threads, renice affecting only some threads, exec between preview and send. | MEDIUM | RES-001/002, SEC-14/17/19 | Re-check start time and comm before every action; decide "exited" with poll(pidfd), not state Z; compare long names with the program path; ADR-009 for renice. | OPEN |
| R-009 | Three interfaces duplicate logic and drift apart (especially safe kill). | HIGH | RES-002 | One shared core that never prints or reads input; interfaces only render and collect input (architecture step, Q-008). | OPEN |
| R-010 | A blocking wait in graceful kill freezes the TUI or GUI. | MEDIUM | RES-002 | Pending escalations stored with a deadline and checked each refresh tick; no threads. | OPEN |
| R-011 | TUI/GUI selection follows a row, not a process, so a re-sort can kill the wrong process. | HIGH | SEC-01 | Selection stored as (pid, start time) (ADR-002); test F-22. | OPEN |
| R-012 | Process names with invalid UTF-8 or control characters: crash, hidden processes, terminal escape injection. | HIGH | SEC-02 | `fs::read` + `from_utf8_lossy`; one `make_printable` before display; tests U-03, U-04, S-08. | OPEN |
| R-013 | CPU and rule state keyed by PID: underflow panic or a false huge CPU % that triggers a rule. | HIGH | SEC-03, SEC-10 | Key by (pid, start time); underflow-safe subtraction (ADR-004); test U-05. | OPEN |
| R-014 | Kernel older than 5.3, or a sandbox blocking pidfd. | MEDIUM | SEC-05 | Detect at the first action, refuse with a message, viewing still works (NFR-01); test S-04. | OPEN |
| R-015 | Interleaved audit lines from several LPM processes. | MEDIUM | SEC-06 | One locked `write_all` per full line (ADR-010); tolerant reader; test S-06. | OPEN |
| R-016 | Log or rules file under a user-controlled HOME when run with sudo (symlink attack; root trusting a planted rules file). | MEDIUM | SEC-07, SEC-08 | 0700/0600, `O_NOFOLLOW`, ownership checks; rules file must be owned by the user and not writable by others; test S-07, F-32. | OPEN |
| R-017 | Rule engine runs twice or silently stops (lock dropped early, NFS, no handover). | MEDIUM | SEC-09 | ADR-006: lock File kept in the engine struct; runtime-dir lock; observers show status; test F-33, F-34. | OPEN |
| R-018 | SIGSTOP of LPM itself, its terminal or the desktop shell freezes the UI; rule pauses outlive LPM. | MEDIUM | SEC-11 | Owner decisions in Q-031. | OPEN |
| R-019 | Pending escalation lost when the user quits the TUI/GUI. | MEDIUM | SEC-12 | Ask on quit; log cancellation (Q-029). | OPEN |
| R-020 | CLI crashes when its output pipe closes (`lpm list \| head`). | MEDIUM | SEC-13 | Handle write errors (ADR-012); test F-20. | OPEN |
| R-021 | Root signals to PID 1 or a container init that has handlers (SIGINT to systemd means reboot). | MEDIUM | SEC-16 | Preview note for PID 1 (Q-037). | OPEN |
| R-022 | Renice per-thread races (TID reuse, new threads, partial failure). | LOW | SEC-20 | ADR-009: check before, prove after; rescan up to `RENICE_MAX_PASSES`; report counts. | OPEN |
| R-023 | Running out of file descriptors with many targets. | LOW | SEC-25 | All-or-nothing abort before confirmation. | OPEN |
| R-024 | A minimized GUI stops ticking, so escalations fire late. | LOW | egui #5136 (SECONDARY) | Say "may fire late, never early" in the preview; verify in the VM. | OPEN |
| R-025 | Command-line secrets copied to the audit log or exports. | LOW | SEC-27 | Log name and start time, not the full command line (Q-028); document for exports. | OPEN |
