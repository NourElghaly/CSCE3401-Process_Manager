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
