# Knowledge base

Agents must read this before starting a task. Entries are either
**ESTABLISHED** (owner decision, or verified against an authoritative source)
or **HYPOTHESIS** (unverified; must not be treated as fact). Each entry has a
source. Outdated entries are struck through with a pointer to what replaced
them. They are never silently deleted.

## Owner decisions and preferences (ESTABLISHED)

| ID | Knowledge | Source |
|---|---|---|
| K-001 | The project is written in Rust. | P-001 |
| K-002 | Every decision must be run by the owner first. The owner must be able to explain every line. | P-001, CLAUDE.md |
| K-003 | Readability comes before safety and cleverness. Write beginner-level Rust (CLAUDE.md §4). | P-001 |
| K-005 | The owner wants a GUI (FR-21). | P-003 |
| K-006 | The live terminal view (FR-11) is kept alongside the GUI. | P-004 |
| K-007 | Every prompt log entry carries the sender's name. Ask if unknown. | P-002 |
| K-008 | Never add AI co-author lines to commits. Only commit when asked. | P-001, CLAUDE.md |
| K-009 | CPU % is offered in both conventions (per core like top, and share of the whole machine) with a switch. | P-008 (Q-012) |
| K-010 | Renice applies to every thread of the process. | P-008 (Q-016) |
| K-011 | Kernel threads are hidden by default, with an option to show them. | P-008 (Q-017) |
| K-012 | **Standard-tool baseline rule:** every decision must show what the standard tools (top, htop, ps, kill/pkill, renice, GNOME System Monitor, etc.) do. The default recommendation matches standard behaviour. Any deviation must be labelled DEVIATION and justified by a survey gap (G1–G6). | P-008 |
| K-013 | CPU % defaults to per core in every interface (switch available). Matches top/htop; DEVIATION from GNOME/btop default. | P-009 (Q-022) |
| K-014 | Every interface asks before killing, showing a preview; the CLI skips the question with `-y/--yes`. DEVIATION for CLI/TUI (top/htop don't ask), justified by G1; matches GNOME/KDE/btop. | P-009 (Q-013) |
| K-015 | Automatic rules may only warn, renice or pause (SIGSTOP). They never kill. | P-009 (Q-013) |
| K-016 | No protected list. LPM only refuses to kill itself (like pkill/killall); the kernel already protects PID 1. | P-009 (Q-014) |
| K-017 | SIGTERM→wait→SIGKILL escalation is optional, chosen per kill (like util-linux `kill --timeout`). | P-009 (Q-015) |
| K-018 | Killing affects only the selected process, not its children (standard behaviour). | P-009 (Q-015) |
| K-019 | Audit log at `~/.local/state/lpm/audit.log`, owner-only permissions, refusals logged too. If the log can't be written, LPM warns and still acts. Having a log is a DEVIATION justified by G6. | P-009 (Q-020) |
| K-020 | The escalation wait has no default: the user states it every time escalation is used, exactly like util-linux `kill --timeout`. Matches standard. | P-010 (Q-015) |
| K-021 | Interface matrix (Q-010, option C as modified): core FR-01–09 and FR-14 everywhere; audit log automatic everywhere, viewable and filterable in CLI and GUI; export in CLI and GUI; kill-by-name and history recording CLI only; rules in CLI `watch`, TUI and GUI; cgroup info read-only in details everywhere. | P-011 |
| K-022 | **All interfaces use shared backend services. No business logic is duplicated in an interface.** The automatic rule engine must have a defined owner and lifecycle so rules never run twice when several interfaces are open. | P-011 |
| K-023 | Job control and scheduling are surveyed but not implemented (course spec requires surveying them; standard tools leave them to the shell, cron and systemd). | P-011 (Q-011) |
| K-024 | All eight quality NFRs are added (latency, scale, input validation, stability, terminal restore, security, accessibility, testability). | P-011 (Q-018) |
| K-025 | **Constants rule:** no number is used without owner approval and a basis (measurement or cited standard default); constants are configurable where sensible; register in `design/constants.md`. | P-011, CLAUDE.md |
| K-026 | Rules: one line each; duration tracking, matching, retriggering and cooldown must be defined. cgroups: read-only. Export: CSV and JSON; serde_json is used for export and the audit log. Signals: pidfd via rustix, plus PID+start-time validation; the pidfd is taken before confirmation and kept through escalation; never silently fall back to PID-based signalling. | P-011 (Q-019) |
| K-027 | The escalation wait is given in milliseconds, exactly like util-linux `kill --timeout`. | P-012 (Q-023) |
| K-028 | **Two-person work split.** Person A (Moaz Mohamed): viewing and data (FR-01–05, 09, 11, 14, 16, 17, 19; TUI). Person B: actions and safety (FR-06, 07, 08, 12, 13, 15; GUI). Details in `roadmap.md`. | P-017 |
| K-029 | `/proc` is read and parsed with our own code, no procfs/sysinfo crate (Q-003). | P-017 |
| K-030 | The TUI uses ratatui + crossterm (Q-025). | P-017 |
| K-031 | `REFRESH_INTERVAL` = 1.5 s, configurable (top/htop default). | P-017 |
| K-032 | Kernel threads are detected by the `PF_KTHREAD` flag in `/proc/<pid>/stat`, like htop (not by an empty command line, which zombies also have). | P-018 |
| K-033 | Function lists for `proc_reader` and `users` approved (`architecture.md` §11). | P-018 |
| K-034 | Tree view: siblings follow the current sort order, like htop. | P-019 |
| K-035 | Tree view with a filter: filter first, then build the tree; a match whose parent was filtered out becomes a root. | P-019 |
| K-036 | `lpm list` shows lifetime-average CPU % like `ps` (no sampling wait). Function lists for `sampler` and `process_view` approved (`architecture.md` §11). | P-019 |
| K-037 | rustix `param` feature gives the clock-tick rate (`clock_ticks_per_second()`, the same source as `ps`); not hard-coded. `sampler` gains `compute_lifetime_cpu_percent`. | P-020 |
| K-038 | **The agent no longer needs approval for each step or decision** (CLAUDE.md §1 rewritten). It decides, records every decision with reasons, and asks only when a choice is really the owner's. Constants still need a basis. Earlier K-xxx decisions stay in force. | P-020 |


## Agent decisions (made under K-038; the owner can override any of them)

| ID | Decision | Why / alternatives | Source |
|---|---|---|---|
| K-039 | CSV export does not alter fields that start with `=`, `+`, `-`, `@`; the risk is documented (Q-033). | Standard: ps and glances CSV don't alter data. Alternative: prefix with `'`, which changes the data. | P-020 |
| K-040 | TUI keys follow htop (F3-F10, `/`, `t`, `P`, `M`, `k`, `q`, ...); Enter opens details like btop. | K-012 baseline: htop is the most-used TUI. Alternative: an own key set users must learn. | P-020 |
| K-041 | `lpm` with no arguments prints help (Q-034). | Matches kill and renice. Alternative: open the TUI like top, which surprises scripts. | P-020 |
| K-042 | Unit factors (1024, 1000, 60, 100) are definitions, not tunable constants, so they are not listed in `constants.md` (Q-035). | They can't be tuned; listing them adds noise. | P-020 |
| K-043 | Export and recording write to standard output; the user redirects to a file. | Like ps and util-linux `--json`. Alternative: an `--output` flag; more code, same result. | P-020 |
| K-044 | Build toolchain on the Windows development machine: Rust stable, GNU target (`stable-x86_64-pc-windows-gnu`), set for this folder only with `rustup override`. Build from PowerShell, not Git Bash. | The MSVC target needs Visual Studio's `link.exe` and the Windows SDK, which are missing here (several GB to install). The GNU target ships its own linker. Git Bash's own `link` command hides `link.exe`. Linux builds are unaffected. | P-021 |
| K-045 | Rust edition 2024 in `Cargo.toml`. | The current edition for Rust 1.100; nothing in our style rules depends on the edition. | P-021 |
| K-046 | `proc_reader::read_process` fills what `/proc/<pid>/` gives; the sampler fills `user_name`, `memory_percent` and `cpu_percent_per_core`. An unreadable UID is stored as `u32::MAX` and shown as "-". | One job per function: those three need the user table, total memory or a previous reading. Alternative: pass all of them into `read_process`. | P-023 |
| K-047 | Unit-test input (`/proc` text) is written inside each test instead of a `tests/fixtures/` folder. | The lines are short and the reader sees input and expected output together. Alternative: fixture files read with `include_str!`. | P-023 |
| K-048 | Function parameters: owned `String`/`Vec` for text and values; plain references (`&T`, `&mut T`) for structs and lists a function only reads (`&UserTable`, `&Vec<ProcessInfo>`) or updates in place (`&mut Sampler`). No lifetimes are needed. | Cloning the whole process list or user table on every call would be slow and no clearer. Rust Book ch. 4 covers both. | P-024 |
| K-049 | rustix is a Linux-only dependency (`[target.'cfg(target_os = "linux")'.dependencies]`). On other systems the clock-tick rate is 0, so lifetime CPU % shows "-". | rustix's `param` module only exists on Unix; this keeps `cargo test` working on Windows/macOS (NFR-14). `cargo check --target x86_64-unknown-linux-gnu` checks the Linux code. | P-024 |
| K-050 | The sampler rebuilds its counter table each tick instead of deleting entries for exited processes. | Same result (NFR-10) with no extra function. | P-024 |
| K-051 | Group totals (FR-14) are sorted by CPU %, highest first, then by name, like systemd-cgtop. | K-012 baseline. | P-024 |
| K-052 | Exit codes 0/1/2/3 as in pgrep(1), defined once in `model.rs`. `lpm` with no subcommand prints help and exits 2 (usage). | ADR-012, constants.md `EXIT_CODE_*`. | P-025 |
| K-053 | `lpm list`, `tree`, `export` sort by PID by default, like ps; `lpm top` sorts by CPU, highest first, like htop. `lpm summary` shows CPU % since boot (one reading, like vmstat's first line). | K-012 baseline. | P-025 |
| K-054 | The session keeps only the newest status message, not a list. | Only one is ever shown; a list would need a size limit with no basis (CLAUDE.md numbers rule). | P-025 |
| K-055 | Screen layout sizes (column widths, the popup margin of one tenth, the 3-line summary) are display choices, not behaviour constants, so they are not in `constants.md` (extends K-042, Q-035). PageUp/PageDown move one screen of rows, like htop, so no page-size number is needed. | They don't change what LPM does, only where text appears. | P-025 |
| K-056 | `lpm record` writes to standard output itself instead of taking a writer, and primes the CPU counters with one unrecorded snapshot so every recorded row has a CPU value. | Taking a writer would need `&mut dyn Write` (a trait object). CPU % needs two readings. | P-025 |
| K-057 | Kill and renice keys in the TUI (F9/k, F7/F8) show "needs Person B's actions module" until Person B delivers (hand-over contract §11.11). | Stub agreed in the work split. | P-025 |
| K-058 | **Rule engine ownership: E1** (Q-024). Only `lpm watch` runs rules, guarded by an exclusive `flock` on `$XDG_RUNTIME_DIR/lpm/engine.lock`. The TUI and GUI only show its status; the GUI can start it (spawned in its own process group) and stop it (an ordinary SIGTERM through the action service, with preview). | The kernel guarantees a single executor and frees the lock on a crash; a stopped engine is visible ("Rules: not running"). E2 (any window runs rules) lets a minimized GUI hold the lock while not ticking, so rules would silently stop. Standard: rules live in daemons (monit, systemd-oomd, T-028). | P-031 |
| K-059 | **GUI library: egui/eframe 0.35 with the OpenGL ("glow") renderer** (Q-002). Allowed exceptions to CLAUDE.md §4 for the GUI only: short closures for panels and layouts that each call a named function, `impl eframe::App` (a library trait), and the boxed closure `run_native` needs. `accesskit` is on for screen readers. | egui reads like plain code (`if button.clicked()`), no message plumbing. glow works in more VMs than wgpu (R-007). 0.35 is the newest eframe that builds with Rust 1.94. Alternatives: iced (lifetimes and generics in its types), gtk4-rs (`Rc<RefCell>` and clone macros), Tauri (a second language). | P-031 |
| K-060 | Renice asks for confirmation with a preview in every interface; the CLI skips it with `--yes` (Q-027). | Like kill (K-014), and GNOME's change-priority dialog. A normal user can't undo an increase (T-007). Deviation from top/htop, which don't ask, justified by G1. | P-031 |
| K-061 | The audit log records cancellations, and stores the process name, never the full command line (Q-028). | Complete record of every decision; command lines can contain passwords (SEC-27). | P-031 |
| K-062 | Quitting with SIGKILL escalations still waiting (Q-029): in the TUI the first `q` warns and the second cancels them; closing the GUI cancels them. Every cancellation is logged. | Nothing is sent behind the user's back after they leave, and the log says so. | P-031 |
| K-063 | Audit times are UTC, formatted by a small hand-written date function; `lpm log --since` takes relative times (30s, 10m, 2h, 1d); the log has no rotation or size limit (Q-030). | No date crate needed. A size limit would need a number with no basis (constants rule). | P-031 |
| K-064 | No automatic SIGCONT after SIGTERM to a stopped process; the preview warns about state T instead (Q-031). LPM refuses every signal and renice to itself, including SIGSTOP. | Matches kill and htop (K-012); SIGSTOP of itself would freeze LPM (SEC-11). | P-031 |
| K-065 | Without pidfd (old kernel or sandbox), renice is refused too, like signals (Q-032). | Every action goes through the same checks; never act without the pidfd proof. | P-031 |
| K-066 | GUI export: a path field, default `~/lpm-export.csv` (Q-036). | No file-dialog crate needed. | P-031 |
| K-067 | The preview warns when the target is PID 1 (Q-037). | As root, SIGINT to systemd reboots the machine (T-047). | P-031 |
| K-068 | Rules: at least one of name/cmdline/user is required; `user` matches the user name or effective UID (like `pgrep -u`); the file is read once when `lpm watch` starts (restart it to reload) (Q-026). | A rule can't act on every process; one read keeps the engine simple. | P-031 |
| K-069 | `--signal` takes names only (TERM, KILL, INT, HUP, STOP, CONT, with or without SIG). | Signal numbers differ between CPU architectures (T-006). | P-031 |
| K-070 | Kill by name (FR-13) skips kernel threads, zombies and LPM itself; it is all-or-nothing (if one pidfd can't be opened, nothing is sent); matches that exit meanwhile are skipped. | Like pkill, which never matches itself; SEC-25. | P-031 |
| K-071 | CLI syntax `lpm renice PID NICE` and `lpm kill PID [--signal NAME] [--escalate MS] [-y]`; without a terminal and without `--yes`, nothing is sent. | Architecture §3; scripts must opt in explicitly (C-02). | P-031 |
| K-072 | TUI kill preview keys: y/Enter SIGTERM, x SIGKILL, s SIGSTOP, c SIGCONT, digits = escalation wait in ms, n/Esc cancel. Renice preview: ] / F7 and [ / F8 change the value (like htop). | One popup covers every signal; escalation is available in all interfaces (FR-07). | P-031 |
| K-073 | `lpm watch` doesn't log an "engine_stop" line: it ends by a signal (Ctrl-C or SIGTERM) without a handler. Its end is visible in the status ("not running"). | A signal handler needs `unsafe` or another crate. | P-031 |
| K-074 | `cargo audit` is not added for now (Q-038). | It is a separate tool, not part of the program; can be added for the final report. | P-031 |

## Technical knowledge

| ID | Knowledge | Status | Source |
|---|---|---|---|
| T-001 | LPM is a real process manager, not a simulation. It reads real process data from `/proc` and asks the kernel to deliver signals and change priorities. | ESTABLISHED | proc(5): https://man7.org/linux/man-pages/man5/proc.5.html |
| T-002 | Per-process CPU % isn't stored by the kernel. It is computed from two readings of CPU time (`utime`+`stime` in `/proc/<pid>/stat`) taken an interval apart. | ESTABLISHED | proc_pid_stat(5): https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html |
| T-003 | Testing works by starting test processes with known behaviour (e.g. `sleep`, `yes > /dev/null`, SIGTERM-ignoring scripts) and checking LPM's output and actions. Parsing can be unit-tested on saved `/proc` text, even on macOS. | ESTABLISHED (approach explained in P-003, not contested) | P-003 |
| T-004 | egui/eframe is likely the simplest Rust GUI library for beginners. | HYPOTHESIS: still open. RES-002 found egui and iced have the smallest syntax burden; egui's default wgpu renderer is a risk in VMs. Needs a VM hello-world test. | discussion of P-003 |
| T-005 | Process states in `/proc/<pid>/stat`: R, S, D, Z, T (stopped by signal), t (tracing stop, 2.6.33+), X (dead), I (idle, 4.14+). | ESTABLISHED | proc_pid_stat(5) |
| T-006 | Signal numbers HUP 1, INT 2, KILL 9, TERM 15, CONT 18, STOP 19, TSTP 20 hold on x86 and ARM but differ on other architectures, so code uses names. SIGKILL and SIGSTOP cannot be caught, blocked or ignored. | ESTABLISHED | signal(7) |
| T-007 | Nice range is −20..19. Lowering nice needs CAP_SYS_NICE or a suitable RLIMIT_NICE (ceiling 20 − rlim_cur). Without that, an unprivileged increase can't be undone. Caller's effective UID must match the target's real or effective UID. | ESTABLISHED | getpriority(2), getrlimit(2), renice(1) |
| T-008 | With autogroup (2.6.38+), nice only affects scheduling relative to processes in the same session. | ESTABLISHED | sched(7) |
| T-009 | Signal permission: sender's real or effective UID must equal the target's real or saved set-UID, or the sender has CAP_KILL. Signal 0 tests existence and permission. pid < −1 signals a process group. | ESTABLISHED | kill(2) |
| T-010 | utime and stime are in clock ticks. top's %CPU is a share of elapsed time since the last update (can exceed 100% for threaded tasks). ps's %CPU is a lifetime average. CPU % can be computed without `sysconf` as process-tick delta ÷ `/proc/stat` total-tick delta. | ESTABLISHED (method: RES-002) | proc_pid_stat(5), top(1), ps(1) |
| T-011 | pidfd_open was added in Linux 5.3, pidfd_send_signal in 5.1. glibc has no wrapper. util-linux `kill --timeout` already uses pidfd for follow-up signals. | ESTABLISHED | pidfd_open(2), pidfd_send_signal(2), kill(1) |
| T-012 | By default (hidepid=0) any user can read other users' `/proc/<pid>/cmdline` and `status`. `environ` and `fd/` need a ptrace-read permission check. | ESTABLISHED | docs.kernel.org/filesystems/proc.html, proc_pid_environ(5), proc_pid_fd(5) |
| T-013 | cgroup v2: `/proc/<pid>/cgroup` line is `0::/path`. cpu.max default "max 100000". cpu.weight 1–10000 (default 100). memory.high throttles and never OOM-kills. memory.max OOM-kills if usage can't be reduced. | ESTABLISHED | docs.kernel.org/admin-guide/cgroup-v2.html, cgroups(7) |
| T-014 | `comm` (the process name) is truncated to 15 characters; pgrep/killall match on it unless `-f`. In `/proc/<pid>/stat` it is in parentheses and may contain spaces and `)`, so split at the last `)`. | ESTABLISHED | pgrep(1), proc_pid_stat(5) |
| T-015 | `kill -r` (require handler) is util-linux; `pkill -H` is procps-ng. | ESTABLISHED | kill(1), pgrep(1) |
| T-016 | Yama ptrace_scope=1 limits ptrace (so `strace -p`) to descendants unless the caller has CAP_SYS_PTRACE. | ESTABLISHED | docs.kernel.org/admin-guide/LSM/Yama.html |
| T-017 | On Linux the nice value is per thread. Renicing a PID changes only that thread unless every TID in `/proc/<pid>/task/` is reniced. | ESTABLISHED | setpriority(2) |
| T-018 | The `nix` crate (0.31) has `kill` but no `setpriority`. `rustix` has `kill_process`, `setpriority_process` and pidfd functions without `unsafe`. `sysinfo` has no nice-value getter. | ESTABLISHED (docs.rs, 2026-11-25) | RES-002 |
| T-019 | ~~A TERM-killed process may remain as a zombie (state Z) with a `/proc/<pid>` entry until reaped, so "still alive" checks must treat Z as exited.~~ Refined by T-046: decide "exited" with poll(pidfd); a zombie leader may still have live threads. | ESTABLISHED | wait(2), RES-002 |
| T-020 | Default CPU % convention: top = per core (Irix, `I` toggles); htop = per core (`PERCENT_CPU`, optional `NCPU%` column); btop = whole machine (`proc_per_core=false`); GNOME = whole machine (`solaris-mode=true`); KDE = per core. All offer both conventions somehow. | ESTABLISHED | RES-004 (top.h, htop Platform.c, btop_config.cpp, GNOME gschema, libksysguard) |
| T-021 | Renice scope: top, htop, btop, GNOME and renice(1) call `setpriority(PRIO_PROCESS, pid)` once (main thread only). KDE libksysguard renices every TID in `/proc/<pid>/task` (deliberate change, 2020, D29615). | ESTABLISHED | RES-004 |
| T-022 | Kernel threads by default: shown by top, ps, btop; hidden by htop (`hideKernelThreads=true`); GNOME and KDE show only the user's own processes by default. | ESTABLISHED | RES-004 |
| T-023 | Kill confirmation: none in top, htop, kill, pkill; btop asks Yes/No; GNOME (`kill-dialog=true`) and KDE (`askWhenKilling=true`) ask by default with an off switch; killall only with `-i`. Skip-prompt convention: `-y/--yes` (apt-get), `-f/--force` (rm). | ESTABLISHED | RES-004 |
| T-024 | ~~The kernel only delivers signals to PID 1 that init has handlers for, even from root (kill(2)). No standard tool refuses PID 1; pkill and killall only skip themselves. No tool has a configurable protected list.~~ Refined by T-047. | ESTABLISHED | kill(2), pgrep(1), killall(1) |
| T-025 | Default signal is SIGTERM everywhere (GNOME/btop also offer a separate SIGKILL action). Automatic TERM→KILL escalation exists only in util-linux `kill --timeout` (opt-in), `timeout -k`, and systemd (`TimeoutStopSec` default 90 s), not in interactive viewers. htop can tag a process with its children and signal them all; process-group signalling is standard; an ordered tree walk is not. | ESTABLISHED | RES-004 |
| T-026 | No standard process tool logs its own kill/renice actions. System-wide syscall logging is auditd's job (root). btop keeps a diagnostic log in `~/.local/state/btop.log`. | ESTABLISHED | RES-004, audit.rules(7) |
| T-027 | ps offers delimited text only; glances exports CSV/JSON (`--export`); util-linux convention for JSON is `-J/--json`. Only top (`-b`), glances and systemd-cgtop offer both a live view and scriptable output. | ESTABLISHED | RES-004 |
| T-028 | Automatic actions live in daemons: monit (alert/restart/stop/exec), systemd-oomd (SIGKILL a whole cgroup), glances (shell hooks). Job control belongs to the shell; scheduling to at/batch, cron and systemd-run timers. No everyday process viewer does either. | ESTABLISHED | RES-004 |
| T-029 | util-linux `kill --timeout <ms> <signal>` and coreutils `timeout -k` have **no default wait**; the user gives it each time. | ESTABLISHED | kill(1), kill.c, timeout(1) |
| T-030 | Default TERM→KILL waits: sysvinit init 3 s; OpenRC 5 s; runit 7 s; Docker, Podman, supervisord, Debian sendsigs 10 s; Kubernetes 30 s; systemd 90 s (Fedora 45 s); s6 never by default. 10 s is the most common. | ESTABLISHED | RES-005 |
| T-031 | htop and btop never escalate on their own. GNOME Mutter's frozen-window check is 5000 ms and only shows a prompt. | ESTABLISHED | RES-005 |
| T-032 | Default refresh: procps-ng top 1.5 s (`DEF_DELAY 1.5`; 3.0 only with `--disable-modern-top`); htop 1.5 s (`DEFAULT_DELAY 15` tenths); btop 2000 ms; GNOME 3000 ms; systemd-cgtop 1 s; glances 2 s (source) / 3 s (docs). Most common: 1.5 s (top and htop). | ESTABLISHED | RES-006 |
| T-033 | ps %CPU = lifetime average (no wait). top takes a priming reading, waits `LIB_USLEEP` (100 ms in procps-ng 4.0.4, 200 ms on master), then computes frame 1 over that gap; later frames use the time since the previous frame. | ESTABLISHED | ps(1), top(1), procps top.c/top.h |
| T-034 | rustix 1.1.6 API: `pidfd_open(Pid, PidfdFlags) -> io::Result<OwnedFd>`; `pidfd_send_signal(fd, Signal)`; `test_kill_process(Pid)` = kill(pid,0); `setpriority_process(Option<Pid>, i32)`; `getpriority_process(Option<Pid>)` returns the nice value; `Pid::from_raw(i32) -> Option<Pid>`; `event::poll`. Features `process`, `event`. | ESTABLISHED | docs.rs/rustix 1.1.6 |
| T-035 | There is no safe "signal 0" through a pidfd in rustix (`Signal` can't be 0 without `unsafe`), and pidfd_send_signal(2) doesn't document sig 0. | ESTABLISHED | docs.rs Signal, pidfd_send_signal(2) |
| T-036 | rustix pidfd functions are Linux-only; kill, priority and wait functions also compile on macOS. | ESTABLISHED | rustix process/mod.rs |
| T-037 | A pidfd becomes readable when the process exits (zombie, after its last thread exits), and HUP once reaped. Works for non-children. pidfd_send_signal gives ESRCH after the target is reaped. PIDFD_NONBLOCK needs 5.10. | ESTABLISHED | pidfd_open(2), pidfd_send_signal(2) |
| T-038 | setpriority/getpriority act on a thread; on Linux nice is per thread (sched(7)). Passing a TID affects that thread (KDE does this, T-021; not stated verbatim in the man pages). | ESTABLISHED (TID detail: SECONDARY) | sched(7), setpriority(2) |
| T-039 | serde needs `features = ["derive"]` for `#[derive(Serialize, Deserialize)]`. serde_json escapes quotes, backslash and control characters, so process names can't break a JSON line. JSON Lines can be read with `from_str` per line. Use `fs::read` + `String::from_utf8_lossy` for /proc text that may not be UTF-8. | ESTABLISHED | serde.rs, serde_json, RFC 8259 |
| T-040 | RFC 4180: quote fields containing comma, quote, CR or LF; double inner quotes; records end in CRLF. The `csv` crate is an alternative (writes `\n` by default). | ESTABLISHED | RFC 4180, docs.rs/csv |
| T-041 | flock(2): advisory, works between unrelated processes, released on unlock or when the fd is closed, including at process exit; emulated on NFS (2.6.12+). Rust std `File::lock`/`try_lock`/`unlock` (1.89+) wrap flock, so no crate is needed. | ESTABLISHED | flock(2), _exit(2), std File |
| T-042 | O_APPEND makes "move to end + write" atomic, but a write may be partial and std warns appends from several processes may interleave. One `write_all` per line under `File::lock()` avoids interleaving between LPM processes. | ESTABLISHED | open(2), write(2), std OpenOptions |
| T-043 | XDG Base Directory 0.8: `$XDG_STATE_HOME` defaults to `~/.local/state` and is meant for logs and history; create missing directories with mode 0700. | ESTABLISHED | specifications.freedesktop.org/basedir |
| T-044 | Holding a pidfd does **not** stop the PID number from being reused; the number is freed at reaping and the pidfd then fails with ESRCH. After sending, liveness must be checked through the pidfd, never `/proc/<pid>`. | ESTABLISHED (man-page wording + LWN 801319, SECONDARY) | SEC 2.1 |
| T-045 | Proof of identity: open pidfd → read `/proc/<pid>/stat` → `poll(pidfd)` not readable ⇒ the read described the pidfd's process (a PID stays allocated until reaping; a pidfd is readable only after exit). | ESTABLISHED (reasoning from pidfd_open(2), wait(2), kill(2)) | SEC 2.1 |
| T-046 | State Z in `/proc/<pid>/stat` can mean the leader thread exited while other threads still run; a pidfd becomes readable only when the last thread exits. | ESTABLISHED | pidfd_open(2), SEC-19 |
| T-047 | The kernel only delivers to PID 1 the signals init has handlers for, but systemd handles several: as root, SIGINT to PID 1 starts a reboot (ctrl-alt-del.target), SIGTERM makes it re-execute, SIGHUP reloads. From the host, SIGKILL/SIGSTOP to a container's init are forced through. No standard tool refuses PID 1. | ESTABLISHED | kill(2), systemd(1), pid_namespaces(7) |
| T-048 | `writeln!`/`write_fmt` can issue several `write(2)` calls; `println!` panics if stdout is closed (Rust ignores SIGPIPE by default). | ESTABLISHED | std io::Write, std println! docs |
| T-049 | `O_NOFOLLOW` only checks the last path component, and its numeric value differs between x86-64 and arm64, so it must come from a library constant (rustix), not a hard-coded number. | ESTABLISHED | open(2), arch fcntl.h |
| T-050 | rustix advisories: CVE-2024-43806 (fixed 0.38.19) and RUSTSEC-2026-0486 (fixed 1.1.6); require rustix ≥ 1.1.6. serde_derive shipped a precompiled binary in 1.0.172–1.0.183 (removed in 1.0.184). | ESTABLISHED | RustSec, OSV, BleepingComputer (SECONDARY) |

## Lessons learned

| ID | Lesson | Source |
|---|---|---|
| L-001 | Don't exclude features or scope on the agent's own judgement (the GUI was wrongly put under "Won't"). Propose; the owner decides. | P-003 |
| L-002 | The first survey draft relied on secondary sources and had about 12 inaccuracies (RES-001). Verify tool claims against man pages and official docs before writing them into project.md. | RES-001 |
| L-003 | A time-based ranking ("Could = only if time allows") slipped into project.md despite the owner's rule. Check new text against owner rules before proposing it. | RES-003 C-07 |
| L-004 | Decisions were presented without saying what standard tools do, so recommendations looked arbitrary and some differed from common practice without saying so. Always research and show the standard-tool baseline first (K-012). The specialist briefs, not the specialist, were at fault. | P-008 |
