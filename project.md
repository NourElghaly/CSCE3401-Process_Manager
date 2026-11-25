# Linux Process Manager (LPM) — Project Definition

> **Owner-controlled file.** Agents may only edit this file when the owner
> explicitly says to change `project.md` (see `CLAUDE.md`).
>
> **Status:** the survey (sections 1–7) was checked against primary sources
> (P-013). Section 9 shows each requirement's approval status.

The sections follow the Phase I survey document required by the course spec
(`Project - Fall 2026.pdf`), so this file can be turned into the PDF and slides.

---

## 0. Cover page details (to fill in)

- **Project title:** Linux Process Manager (LPM)
- **Course:** CSCE 3401 – Operating Systems, Fall 2026
- **Language:** Rust (the spec mentions a bonus for Rust)
- **Team members (3–4), IDs and roles:** _TBD by owner_

---

## 1. Background: the Linux process model

**What a process is.** A process is a running instance of a program. The
kernel gives each one:

- a **PID** (process ID) and a **PPID** (the parent's PID), so processes form a tree with `systemd`/`init` (PID 1) at the root;
- an owner (**UID/GID**), which decides what it can access and who can signal it;
- a **state**: `R` running/runnable, `S` sleeping (interruptible), `D` uninterruptible sleep (usually waiting on disk I/O), `T` stopped by a signal, `t` stopped by a debugger (tracing stop, Linux 2.6.33+), `Z` zombie (finished but not yet collected by its parent), `X` dead, `I` idle kernel thread (Linux 4.14+);
- a **priority / nice value** from −20 (highest priority) to 19 (lowest). Users can make their own processes *nicer* (lower priority). Raising priority needs the `CAP_SYS_NICE` capability (root has it) or a suitable `RLIMIT_NICE` resource limit, so a normal user who lowers a priority usually can't raise it back. On Linux the nice value belongs to each **thread**, and with "autogroup" (2.6.38+) it only ranks processes within the same session;
- memory (virtual size and resident set size, **RSS**), threads, open file descriptors, a working directory and environment;
- membership in a **process group** and **session** (used by shell job control) and a **cgroup** (used to limit resources).

**Life cycle.** A parent calls `fork()` to create a copy of itself, the child
calls `exec()` to load a new program, and the child eventually calls `exit()`.
The parent collects the exit status with `wait()`. Until it does, the child
remains a **zombie**. If the parent dies first, the child becomes an **orphan**
and is re-parented to PID 1 (or to a "subreaper" such as a systemd user manager).

**Signals.** Signals are the main way to control a running process:

| Signal | Number | Default effect | Typical use |
|---|---|---|---|
| SIGHUP | 1 | terminate | many daemons reload their config on it |
| SIGINT | 2 | terminate | Ctrl-C |
| SIGKILL | 9 | terminate, **cannot be caught** | last resort |
| SIGTERM | 15 | terminate | polite "please exit"; default of `kill` |
| SIGSTOP | 19 | stop, cannot be caught | pause a process |
| SIGCONT | 18 | continue | resume a stopped process |
| SIGTSTP | 20 | stop | Ctrl-Z |

These numbers hold on x86 and ARM but differ on some other architectures
(Alpha, SPARC, MIPS, PARISC), so programs should use signal names, not
numbers. The kernel only delivers to PID 1 the signals that init has
installed handlers for, even when root sends them.

**Where the information comes from: `/proc`.** Linux exposes every process as
a directory `/proc/<pid>/`. All tools surveyed below (ps, top, htop, …) read
these files:

- `/proc/<pid>/stat`: one line of space-separated fields (PID, name, state, PPID, CPU time in clock ticks, nice, threads, start time, memory, …). Format in `proc_pid_stat(5)`.
- `/proc/<pid>/status`: the same kind of information in readable `Key: value` form, including the UID.
- `/proc/<pid>/cmdline`: the full command line.
- `/proc/<pid>/cgroup`: which cgroup the process belongs to.
- `/proc/stat`, `/proc/meminfo`, `/proc/loadavg`, `/proc/uptime`: system-wide totals.

**CPU % is not stored anywhere.** The kernel only counts the CPU time each
process has used so far (in clock ticks). Tools turn that into a percentage in
two different ways:

- **`top` and `htop`** read the counters twice, an interval apart, and show the
  share of that interval the process spent running. That is why they need a
  refresh interval (1.5 s by default in both).
- **`ps`** divides the total CPU time by how long the process has existed,
  giving a **lifetime average** with no waiting.

There are also two conventions. **Per core** ("Irix mode", the default in top,
htop and KDE): a busy single-threaded process shows 100%, and a machine with 4
cores can total 400%. **Whole machine** ("Solaris mode", the default in btop
and GNOME System Monitor): the same process shows 25% on 4 cores, and the
total is at most 100%.

**Common operations:** list/inspect, find by name, send a signal (stop,
continue, terminate, kill), change priority, run in the background or
foreground (job control), schedule, limit resources (cgroups), trace (strace).

---

## 2. Survey of existing tools

### 2.1 Listing and monitoring

| Tool | Purpose | Typical use | Strengths | Limitations |
|---|---|---|---|---|
| **ps** | Snapshot of processes | `ps aux`, `ps -ef`, `ps -eo pid,ppid,user,%cpu,%mem,cmd --sort=-%cpu`, `ps --forest` | Installed everywhere; output is easy to pipe into `grep`/`awk`; any columns | Snapshot only; confusing mix of BSD (`aux`) and UNIX (`-ef`) option styles |
| **top** | Live, refreshing process table | Find what is eating CPU/RAM; `top -b -n 1` in scripts | Installed everywhere; batch mode; can kill (`k`, no confirmation; pressing Enter at the PID prompt picks the first task shown) and renice (`r`) | Plain interface; renice changes only the main thread; no history |
| **htop** | Interactive, colored `top` | Scroll, search (F3), filter (F4), tree (F5), renice (F7/F8), kill with a signal menu (F9), tag a process and its children, strace (`s`) and lsof (`l`) of the selected process | Much easier than top; mouse support; no need to type PIDs; kernel threads hidden by default | Must be installed; not scriptable; F7 (raise priority) is root-only; signals are sent with no confirmation; no history; no alerts |
| **btop / btop++** | Graph-heavy monitor | Dashboards of CPU, memory, disk, network plus a process list; send any signal; renice (since v1.4.6) | Best-looking terminal monitor; mouse support; themes; asks Yes/No before sending a signal | Must be installed; not scriptable; no recorded history |
| **atop** | Monitor that records history | `atop -r /var/log/atop/atop_YYYYMMDD -b 15:30` to replay what happened at 15:30 | Logs to disk (every 10 minutes, kept 28 days by default) and replays later; can kill (`k`); with process accounting enabled (needs root) it also shows processes that exited between samples | Dense, hard-to-read screen; logging needs a background service |
| **glances** | All-in-one monitor (Python) | Quick health view, web/server mode for remote viewing, CSV/JSON export (`--export`) | Many plugins; color-coded thresholds (careful/warning/critical) that can **run shell commands** when crossed; event log; remote/web mode; kill key (`k`) | Uses more resources than C/C++ tools; Python dependency; threshold actions are shell commands, not built-in process actions |
| **below** (Meta) | "Time-traveling" resource monitor | Record continuously, then go back to an incident | History and cgroup-centric view | Separate daemon; less common |
| **pstree** | Process tree | `pstree -p` before killing a parent | Shows parent/child relations clearly | View only |
| **bottom (btm), zenith** | Rust terminal monitors | Like htop/btop | Show that Rust is a good fit for this kind of tool (prior art for us) | Monitoring-focused like btop |

### 2.2 Controlling processes

| Tool | Purpose | Typical use | Strengths | Limitations |
|---|---|---|---|---|
| **kill** (util-linux) | Send a signal to a PID | `kill 1234` (SIGTERM), `kill -9 1234`, `kill -STOP 1234`, `kill --timeout 5000 KILL 1234` (SIGTERM, then SIGKILL after 5000 ms if still alive) | Simple, exact; `--timeout` escalates using a pidfd, so the follow-up can't hit a reused PID; `-r` only signals processes that handle the signal | You need the PID first; `kill -9` is overused; `kill -TERM -1234` (with a minus) signals a whole **process group**; `--timeout` has no default, the wait must be typed each time |
| **timeout** (coreutils) | Run a command with a time limit | `timeout -k 10 60 ./job` (TERM after 60 s, KILL 10 s later) | Built-in escalation | Only for commands it starts itself |
| **pgrep / pkill / pidwait** | Find / signal / wait for processes by name or pattern | `pgrep -u alice python`, `pkill -x firefox`, `pkill -f "script.py"`, `pgrep -P 1234` (children of 1234), `pgrep -r D` (by state) | Scriptable, filter by user/terminal/parent/state; never matches itself; `pkill -H` only signals processes with a handler | Names are matched against the kernel's 15-character `comm`, so long names need `-f`; patterns can match more than you meant; no preview before `pkill` acts |
| **killall** (psmisc) | Signal by exact name | `killall nginx`, `killall -i nginx` (asks first) | Simple; never kills itself | On some non-Linux Unix systems (e.g. Solaris) `killall` kills *every* process, a known trap |
| **nice / renice** | Set / change priority | `nice -n 10 make -j8`, `renice -n 5 -p 1234` (util-linux: `-n` sets an absolute value) | Simple CPU fairness | Only affects CPU; changes only the thread whose ID is given (the main thread); raising priority needs `CAP_SYS_NICE` |
| **ionice** | I/O priority | `ionice -c3 rsync …` for backups | Keeps background I/O from hurting interactive work | Effect depends on the I/O scheduler |
| **Shell job control** | `&`, `jobs`, `fg`, `bg`, Ctrl-Z, `nohup`, `disown` | Run things in the background, pause/resume | Built in | Only for processes started from that shell |
| **cron / at / systemd timers** | Scheduling | Nightly backups, one-off delayed jobs | Reliable, standard | Separate from process viewers |

### 2.3 Services and resource control (systemd / cgroups)

| Tool | Purpose | Typical use | Strengths | Limitations |
|---|---|---|---|---|
| **systemctl** | Manage services | `systemctl status/restart nginx`, `systemctl set-property app.service CPUQuota=50%` | Supervises, restarts on crash, logs to journal | Only for systemd units, not arbitrary processes |
| **systemd-cgls** | Show the cgroup tree | See which service owns which processes | Groups processes by service/user session | Static snapshot; does **not** show the effective limits on each group (a Red Hat feature request asks for this) |
| **systemd-cgtop** | Live resource use per cgroup | Which service is using the CPU; `systemd-cgtop -b` for scripts | Per-service totals instead of per process; batch mode | No per-process detail; no actions; memory/IO figures need accounting enabled |
| **systemd-run** | Run a command in a new cgroup with limits | `systemd-run --scope -p MemoryMax=500M ./job` | Easy hard limits on one command | Have to know the property names |

cgroups v2 controls that come up most: `cpu.max` (hard CPU cap), `cpu.weight`
(relative share), `memory.high` (soft limit that throttles), `memory.max` (hard
limit that triggers the OOM killer).

### 2.4 Debugging

| Tool | Purpose | Typical use | Strengths | Limitations |
|---|---|---|---|---|
| **strace** | Trace system calls | `strace -p 1234` on a hung process: the last call that never returns (e.g. a `futex` wait or `read`) shows where it is stuck; `strace -c` for a summary | Works on any binary, no source code needed | Slows the target down; needs ptrace permission (with Yama `ptrace_scope=1`, the default on many distributions, only descendants can be traced unless you have `CAP_SYS_PTRACE`); setuid programs lose their privileges while traced |
| **lsof** | List open files and sockets | "Who is holding this file / port?" | Answers questions no process viewer does | Slow on large systems |

### 2.5 Graphical tools

| Tool | Notes |
|---|---|
| **GNOME System Monitor** | Default on GNOME/Ubuntu. Process list, End (SIGTERM) / Kill (SIGKILL), priority, resource graphs. Asks for confirmation before killing (can be turned off). Shows only your own processes by default; CPU % divided by CPU count by default. |
| **KDE Plasma System Monitor** (replaced KSysGuard, which is no longer maintained) | Default on KDE. Customizable pages. Asks before killing; renices **every thread** of a process (since 2020). |
| **Mission Center** | Written in Rust with GTK4 and libadwaita. Can view and control system services (systemd or OpenRC). |
| **Resources** | Modern GNOME-style monitor focused on showing the essentials at a glance. |
| **Stacer** | Task manager bundled with system cleaner, package and startup managers. |

GUI tools are easy to learn but need a desktop session. Most Linux servers
don't have one, so they are reached over SSH.

---

## 3. User practices and workflows

- **Interactive management:** open `htop` (or `top`), sort by CPU or memory, find the culprit, F9 → SIGTERM. If it doesn't exit, kill it again with SIGKILL. Renice long builds.
- **Automation:** shell scripts and cron jobs built from `ps`/`pgrep` + `awk` + `kill`, for example "restart the worker if it uses more than 2 GB". This is fragile: it depends on parsing text and matching names.
- **Monitoring:** watch live with `htop`/`btop`/`glances`; record history with `atop` or `below` for post-incident analysis ("what was running at 3 am?").
- **Debugging:** find the process with `ps`/`pgrep`, check its state (`D` means stuck on I/O), attach `strace -p`, check open files with `lsof`, look at `/proc/<pid>/status`.
- **Containment:** limit services with systemd properties (`CPUQuota`, `MemoryMax`), run one-off jobs with `systemd-run`, lower priority with `nice`/`ionice`, and pause with SIGSTOP/SIGCONT.

---

## 4. Common and desirable capabilities

| Capability | How common today | Notes |
|---|---|---|
| Live process list, sort | Universal (top, htop, btop, GUIs) | Expected baseline |
| Filter / search | Common (htop, btop, GUIs; `pgrep` in CLI) | |
| Tree / dependency view | Common (`ps --forest`, `pstree`, htop F5) | |
| Send signals | Common | Usually without any preview of the effects. Terminal tools never confirm; GNOME, KDE and btop ask first |
| Renice | Common (top, htop, btop, GUIs) | Almost all change only the main thread; KDE changes every thread |
| Grouping (per user, per app, per service) | Partial (systemd-cgls/cgtop per service; GUIs per app) | Rare in terminal process viewers |
| cgroup integration | Partial (cgroup column in htop; systemd tools) | Viewing is common; setting limits is a separate tool |
| Job scheduling | Separate tools (cron, at, timers) | |
| Job control | Shell only | |
| Persistent policies / rules | In separate daemons: monit (`if cpu > … for … cycles then restart`), systemd-oomd (kills a cgroup under memory pressure), systemd unit properties; otherwise custom scripts | Never in an everyday process viewer |
| Historical data | Rare (atop, below, sar) | Not in the everyday tools |
| Alerts | glances thresholds (colour, plus shell commands when crossed); monit; monitoring stacks | Actions are shell commands or service restarts, not built-in process actions |
| Multi-host coordination | Out of scope for these tools (Ansible, Prometheus, …) | |
| Scriptable output | ps, pgrep, `top -b`, `systemd-cgtop -b`, glances `--export csv/json` | Most interactive tools (htop, btop, GUIs) are not scriptable |
| Action logging | None of top, htop, btop, GNOME, KDE records what was killed or reniced | System-wide logging needs auditd (root) |

---

## 5. UI/UX preferences

| Interface | Advantages | Disadvantages | Who uses it |
|---|---|---|---|
| **CLI** (one command, prints, exits) | Scriptable, works over SSH, pipes into other tools, line-by-line output works well with screen readers | Need to remember flags; no live view | Admins, scripts, automation |
| **TUI** (full-screen terminal, like htop) | Live and interactive, works over SSH, very light | Must learn keybindings; full-screen redraws are hard for screen readers | Admins and developers, servers |
| **GUI** | Easy to discover, mouse, graphs | Needs a desktop; not available on most servers; heavier | Desktop users |

Most of the sources point the same way: servers are managed with CLI and TUI
tools, desktops with GUIs, and power users want both a live view and
scriptable commands. Only a few tools offer both in one program (`top` with
batch mode, glances, systemd-cgtop), and none of them offers a GUI as well;
people usually switch between `ps`/`pgrep` and `htop`.

---

## 6. Security, safety and pitfalls

**Things that go wrong:**

1. **Killing the wrong process:** a typo in the PID, a `pkill` pattern that matches more than intended (`pkill -f python` kills every Python process), or a stray minus sign that targets a whole process group.
2. **PID reuse:** the PID you looked up can exit and be reused by a new, unrelated process before you send the signal.
3. **Reaching for SIGKILL first:** the process gets no chance to save data, release locks or remove temp files.
4. **Killing a parent and orphaning its children:** the workers keep running and holding resources.
5. **Killing critical processes:** PID 1, `sshd` (you lose your remote session), the display server, or the shell you are typing in.
6. **Expecting signals to work on `D`-state processes:** a process in a truly uninterruptible sleep ignores even SIGKILL until the I/O finishes. Some kernel waits are "killable" (TASK_KILLABLE, Linux 2.6.25+) and do end on SIGKILL.
7. **Privilege problems:** running the whole tool as root through `sudo` gives every action full power. A setuid binary is a privilege-escalation risk.
8. **Leaking information:** command lines are readable by every user, and some programs are started with passwords as arguments.

**Safeguards people want or that already exist:**

- Send SIGTERM first, wait, and only then send SIGKILL. util-linux `kill --timeout`, coreutils `timeout -k` and systemd (90 s by default) do this; interactive viewers don't.
- Preview what will be affected (the matched processes and their children) before acting. Use exact name matching by default.
- Ask for confirmation (GNOME, KDE and btop do; top and htop don't). Never let a tool kill itself (`pkill` and `killall` refuse to). The kernel already shields PID 1: it only receives signals it has handlers for.
- Only signal processes that handle the signal: `pkill -H` / `--require-handler` (procps-ng) and `kill -r` (util-linux).
- **pidfd** (`pidfd_open`, Linux 5.3+; `pidfd_send_signal`, 5.1+) is a stable handle to one exact process, so a signal can't hit a different process that reused the PID. util-linux `kill --timeout` uses it.
- Run as a normal user by default and explain "permission denied" clearly instead of telling people to use sudo.
- Keep an audit log of every action taken.

---

## 7. Gap analysis and opportunity statement

| # | Gap | Evidence |
|---|---|---|
| G1 | **No safe-kill workflow in an interactive tool.** No process viewer combines a preview of what will be affected, confirmation, optional TERM → KILL escalation and an audit log. Escalation exists only in command-line tools (`kill --timeout`, `timeout -k`) and systemd. | Sections 2.2 and 6 |
| G2 | **Live, scriptable and graphical in one tool is rare.** Most live tools aren't scriptable (htop, btop, GUIs); the few that are (top `-b`, glances, systemd-cgtop) have no GUI. Users switch between `ps`/`pgrep` and `htop`. | Section 5 |
| G3 | **No history in everyday tools.** You need atop or below, which are separate tools with their own learning curve. | Section 2.1 |
| G4 | **Rules with built-in safe actions live only in separate daemons.** monit and systemd-oomd act on services or cgroups, and glances only runs shell commands. No everyday process manager lets a user write "if X uses too much CPU for a while, renice or pause it"; people write fragile cron + ps + awk scripts. | Sections 3 and 4 |
| G5 | **Little grouping in terminal tools.** Totals per user or per program name are hard to get. | Section 4 |
| G6 | **No record of actions.** Nothing logs who killed or reniced what, and when. | Section 6 |

**Opportunity statement (draft):** LPM will be one Rust program that works
as a scriptable command-line tool, a live terminal view, and a desktop GUI. It will
put safety first when acting on processes (preview, confirmation, optional
escalation, signalling through pidfd so a reused PID is never hit, audit log)
and add lightweight history and rules that everyday tools lack.

---

## 8. Constraints that shape the requirements

- **Team experience:** beginner Rust. The code must stay simple (see `CLAUDE.md`).
- **Readable code (was NFR-06, moved here by P-013):** the code follows the readability rules in `CLAUDE.md` §4. This is a rule for the team, not a quality of the product.
- **No unapproved numbers:** every threshold, interval, timeout or tolerance needs owner approval and a basis (`CLAUDE.md` §1, `design/constants.md`). Requirements below use named placeholders such as `REFRESH_INTERVAL` until a value is approved.
- **Standard behaviour first:** LPM matches what standard tools (top, htop, ps, kill, renice, GNOME System Monitor, …) do, unless a difference is labelled as a deviation and justified by a survey gap (owner rule K-012).
- **Platform:** the tool reads `/proc`, which only exists on Linux. Development is on macOS (arm64), so running and testing needs a Linux machine or a Linux VM with a desktop (needed to show the GUI).
- **Grading weights (Phase II):** requirements met 3, design 4, correctness and efficiency 4, testing and benchmarks 3, robustness 3, innovation and usability 2, docs 1, demo 1.

---

## 9. Functional and non-functional requirements

Priority uses MoSCoW: **Must** (needed for the tool to work and to meet the
course spec), **Should** (closes one of the survey gaps G1–G6), **Could**
(useful, but not needed to meet the course spec or close a survey gap),
**Won't** (deliberately left out).

**Status** column: **APPROVED** (with the owner's prompt ID), **PROPOSED**
(not yet approved), **MERGED**, **WON'T**. How each requirement is built is
in `design/architecture.md` and `design/decisions.md`. Test cases are in
`design/test-spec.md`.

**Interfaces:** CLI = one command that prints and exits; TUI = live terminal
view; GUI = desktop window. All three use the same shared backend; no
business logic lives in an interface (K-022).

### Must

| ID | Requirement | Interfaces | Gap | Status |
|---|---|---|---|---|
| FR-01 | **List processes** read from `/proc`: PID, PPID, user, state, nice, CPU %, memory (RSS and %), thread count, command. CPU % is per core by default (like top and htop) with a switch to whole-machine. Kernel threads are hidden by default with an option to show them (like htop). | CLI, TUI, GUI | baseline | APPROVED (P-008, P-009, P-011) |
| FR-02 | **Sort** the list by any column, ascending or descending. | CLI, TUI, GUI | baseline | APPROVED (P-011) |
| FR-03 | **Filter** by name (exact or substring), user and state. | CLI, TUI, GUI | baseline | APPROVED (P-011) |
| FR-04 | **Tree view** of parent/child relationships. | CLI, TUI, GUI | G1 | APPROVED (P-011) |
| FR-05 | **Process details** for one process: full command line, status fields, children, number of open files (or "-" if not readable), and read-only cgroup information. | CLI, TUI, GUI | baseline | APPROVED (P-011) |
| FR-06 | **Send a signal** (TERM, KILL, INT, HUP, STOP, CONT) to a process. Every signal is delivered through a **pidfd** (Linux 5.3+), after checking the process's start time, so a reused PID is never hit. LPM never falls back to signalling by PID number; if pidfd is unavailable it refuses with a clear message. LPM refuses to signal itself (like `pkill`/`killall`). | CLI, TUI, GUI | G1 | APPROVED (P-009, P-011) |
| FR-07 | **Safe kill:** before any signal, show a preview (PID, name, user, state, command, children count) and ask for confirmation; the CLI skips the question only with `-y`/`--yes`. Optional escalation per kill: SIGTERM, wait the time the user gives (in milliseconds, no default, like `kill --timeout`), then SIGKILL through the same pidfd if the process is still alive. Only the selected process is signalled, not its children. | CLI, TUI, GUI | G1 | APPROVED (P-009, P-010, P-011, P-012) |
| FR-08 | **Renice** a process: every thread of the process gets the new nice value (like KDE; a deviation from top/htop, see K-010). Clear messages when not permitted, including that a normal user can't undo an increase. | CLI, TUI, GUI | baseline | APPROVED (P-008, P-011) |
| FR-09 | **System summary:** total CPU %, memory used/total, load average, uptime, process count. | CLI, TUI, GUI | baseline | APPROVED (P-011) |
| FR-10 | **Command-line mode:** the CLI features above as subcommands with plain-text output, `--help` for every subcommand, and documented exit codes. | CLI | G2 | APPROVED (P-011) |
| FR-11 | **Live terminal view** that refreshes every `REFRESH_INTERVAL` and accepts keys to sort, filter, see details, kill (with the FR-07 preview) and renice. | TUI | G2 | APPROVED (P-004, P-011) |
| FR-21 | **GUI:** a desktop window with the live process list and system summary; sort, filter, details, kill (with the FR-07 preview and confirmation) and renice with the mouse. | GUI | G2 | APPROVED (P-003, P-011) |

### Should

| ID | Requirement | Interfaces | Gap | Status |
|---|---|---|---|---|
| FR-12 | **Audit log:** every signal, renice and rule action (including refusals) is written automatically to `~/.local/state/lpm/audit.log` as one JSON object per line, readable only by the user. If the log can't be written, LPM warns and still acts. The log can be **viewed and filtered** in the CLI and GUI. | written by all; viewed in CLI, GUI | G6 | APPROVED (P-009, P-011) |
| FR-13 | **Kill by name** with exact matching by default and a preview of every match before acting. | CLI | G1 | APPROVED (P-011) |
| FR-14 | **Group view:** totals of CPU and memory per user and per program name. | CLI, TUI, GUI | G5 | APPROVED (P-011) |
| FR-15 | **Rules:** a file of one-line rules ("if this process matches and a measurement crosses a threshold for a duration, then warn / renice / pause"). Actions never kill. Each rule fires once each time its condition becomes true and stays true for the duration, with an optional cooldown written in the rule. Rules are never executed twice when several LPM interfaces are open (owner and lifecycle defined in ADR-006). | CLI (`watch`), TUI, GUI | G4 | APPROVED (P-009, P-011); exact grammar PROPOSED (ADR-007) |
| FR-16 | **Session history:** record samples of chosen processes to a CSV file and show min/avg/max. | CLI | G3 | APPROVED (P-011) |
| FR-19 | **Export** the process list as CSV or JSON. | CLI, GUI | G2 | APPROVED (P-011) |

### Could

| ID | Requirement | Interfaces | Gap | Status |
|---|---|---|---|---|
| FR-17 | Show cgroup v2 information and resource limits for a process. **Read-only:** LPM never changes limits (like htop). | details view in CLI, TUI, GUI | G5 | APPROVED (P-011) |
| FR-18 | Launch a command with a chosen nice value (like the `nice` command). | CLI | containment (§3) | PROPOSED |
| FR-20 | PID-reuse-safe signalling using pidfd. | — | §6 | MERGED into FR-06/FR-07 (now mandatory, P-011) |

### Won't (this project)

| Item | Reason | Status |
|---|---|---|
| Job control (`jobs`, `fg`, `bg` for LPM-started programs) | The course spec asks the survey to cover it, which §2.2 and §4 do. Standard process managers leave it to the shell. | WON'T (P-011) |
| Job scheduling (run later or on a timer) | Covered in the survey; standard process managers leave it to `at`, cron and systemd timers. | WON'T (P-011) |
| Changing cgroup limits | Owner chose read-only cgroup information (P-011); systemd does this. | WON'T (P-011) |
| A protected-process list | Owner chose standard behaviour: LPM only refuses to signal itself; the kernel shields PID 1 (P-009). | WON'T (P-009) |
| Multi-host management, system-call tracing (strace-like), replacing systemd service management | Out of scope. | WON'T |

### Non-functional requirements

| ID | Requirement | Status |
|---|---|---|
| NFR-01 | Runs on Linux with kernel **5.3 or newer** (needed for pidfd). On older kernels, viewing still works and signalling is refused with a clear message. cgroup v2 is needed only for the cgroup information in FR-17. | PROPOSED |
| NFR-02 | Single executable built with `cargo build --release`. | PROPOSED |
| NFR-03 | Never crashes when a process disappears between reads, when a `/proc` file can't be read, or when process names contain invalid or control characters. It skips the process or shows "-". | PROPOSED |
| NFR-04 | Works as a normal user. Actions that need more privileges explain why they failed, without telling the user to use sudo. | PROPOSED |
| NFR-05 | Low overhead: LPM's own CPU and memory use are measured and reported next to top/htop/ps; targets `OVERHEAD_TARGET_CPU` and `OVERHEAD_TARGET_MEM` are set after a first measurement. | PROPOSED |
| NFR-06 | Moved to §8 Constraints. | MOVED (P-013) |
| NFR-07 | **Latency:** `lpm list` and the time from confirmation to signal are measured; target `LATENCY_TARGET` set after measurement. | APPROVED (P-011) |
| NFR-08 | **Scale:** correct and responsive with `STRESS_PROCESS_COUNT` extra processes running. | APPROVED (P-011) |
| NFR-09 | **Input validation:** every user input (PID, signal name, nice value, wait, rule file, filters) is checked; bad input gives a clear message and a non-zero exit code, never a crash. | APPROVED (P-011) |
| NFR-10 | **Stability:** the TUI, GUI and `watch` run for `STABILITY_RUN_DURATION` without crashing and without memory growing steadily. | APPROVED (P-011) |
| NFR-11 | **Terminal restore:** quitting the TUI, pressing Ctrl-C or a crash always leaves the terminal usable. | APPROVED (P-011) |
| NFR-12 | **Security:** never installed setuid; the audit log directory and file are readable only by the user; symlinks at the log path are refused; a visible warning when running as root. | APPROVED (P-011) |
| NFR-13 | **Accessibility:** colour is never the only signal; colour is turned off when output isn't a terminal or `NO_COLOR` is set. | APPROVED (P-011) |
| NFR-14 | **Testability:** the `/proc` parsing code has automatic unit tests that run on saved text (also on macOS); a Linux test script runs the cases in `design/test-spec.md`. | APPROVED (P-011) |

---

## 10. Summary (draft)

Existing tools are good at showing processes but weak at acting on them safely,
remembering what happened, and automating simple reactions. They also split
"live" and "scriptable" into different programs. The recommended direction is a
single Rust tool with a CLI, a live view and a GUI, built on direct `/proc` parsing,
whose distinguishing features are safe kill, an audit log, simple rules, and
lightweight history.

---

## 11. References

Course-provided:
- Course spec: `Project - Fall 2026.pdf` (resource links listed on page 3)

Manual pages (primary sources):
- proc(5), proc_pid_stat(5): https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html
- proc_pid_status(5): https://man7.org/linux/man-pages/man5/proc_pid_status.5.html
- ps(1): https://man7.org/linux/man-pages/man1/ps.1.html
- top(1): https://man7.org/linux/man-pages/man1/top.1.html
- kill(1), pgrep/pkill(1): https://man7.org/linux/man-pages/man1/kill.1.html, https://man7.org/linux/man-pages/man1/pgrep.1.html
- nice(1), renice(1), getpriority(2): https://man7.org/linux/man-pages/man2/getpriority.2.html
- signal(7): https://man7.org/linux/man-pages/man7/signal.7.html
- cgroups(7): https://man7.org/linux/man-pages/man7/cgroups.7.html
- pidfd_open(2): https://man7.org/linux/man-pages/man2/pidfd_open.2.html
- strace(1): https://man7.org/linux/man-pages/man1/strace.1.html
- kill(2): https://man7.org/linux/man-pages/man2/kill.2.html
- pidfd_send_signal(2): https://man7.org/linux/man-pages/man2/pidfd_send_signal.2.html
- sched(7) (autogroup, per-thread nice): https://man7.org/linux/man-pages/man7/sched.7.html
- getrlimit(2) (RLIMIT_NICE): https://man7.org/linux/man-pages/man2/getrlimit.2.html
- renice(1): https://man7.org/linux/man-pages/man1/renice.1.html
- killall(1): https://man7.org/linux/man-pages/man1/killall.1.html
- timeout(1): https://man7.org/linux/man-pages/man1/timeout.1.html
- htop(1): https://man7.org/linux/man-pages/man1/htop.1.html
- systemd-cgtop(1): https://www.freedesktop.org/software/systemd/man/latest/systemd-cgtop.html
- systemd.kill(5) and systemd-system.conf(5) (stop timeout): https://www.freedesktop.org/software/systemd/man/latest/systemd.kill.html
- Yama ptrace_scope: https://docs.kernel.org/admin-guide/LSM/Yama.html
- cgroup v2: https://docs.kernel.org/admin-guide/cgroup-v2.html

Tool source code and official project documentation (primary sources):
- procps-ng (top, ps, pgrep): https://gitlab.com/procps-ng/procps
- htop: https://github.com/htop-dev/htop
- btop (changelog: renice in v1.4.6): https://github.com/aristocratos/btop
- atop manual (atoptool, not pcp-atop): https://raw.githubusercontent.com/Atoptool/atop/master/man/atop.1
- glances actions and export: https://glances.readthedocs.io/en/latest/aoa/actions.html, https://glances.readthedocs.io/en/latest/gw/csv.html
- monit: https://mmonit.com/monit/documentation/monit.html
- systemd-oomd: https://man7.org/linux/man-pages/man8/systemd-oomd.service.8.html
- GNOME System Monitor settings schema: https://gitlab.gnome.org/GNOME/gnome-system-monitor
- KDE libksysguard (renice of every thread, D29615): https://invent.kde.org/plasma/libksysguard
- KDE: KSysGuard no longer maintained: https://bugs.kde.org/show_bug.cgi?id=487190
- Mission Center: https://missioncenter.io/
- below: https://github.com/facebookincubator/below
- LWN, TASK_KILLABLE: https://lwn.net/Articles/288056/

Documentation and articles (secondary sources; treat as practitioner opinion):
- Arch Wiki, Control groups: https://wiki.archlinux.org/title/Control_groups
- Red Hat, cgroups v2 with systemd: https://docs.redhat.com/en/documentation/red_hat_enterprise_linux/8/html/managing_monitoring_and_updating_the_kernel/assembly_configuring-resource-management-using-systemd_managing-monitoring-and-updating-the-kernel
- Red Hat bug 2210307 (systemd-cgls doesn't show limits): https://bugzilla.redhat.com/show_bug.cgi?id=2210307
- Chris Down, safer signal sending with `pkill --require-handler` (2025): https://chrisdown.name/2025/05/13/safer-signal-sending-with-pkill-require-handler.html
- Signal and process-control footguns: https://grokdatum.github.io/grokdevops-wiki/library/topics/linux-signals-and-process-control/footguns
- strace for hung processes: https://stackharbor.com/en/knowledge-base/strace-debug-hung-process/
- top vs htop: https://linuxhandbook.com/top-vs-htop/, https://www.tecmint.com/htop-vs-top/
- htop vs btop: https://scrowten.github.io/blog/2026/terminal-system-monitors-htop-btop
- top, htop, atop, glances compared (Linux Magazine): https://www.linux-magazine.com/Issues/2014/167/Real-Time-Monitoring-Tools
- atop history and replay: https://oneuptime.com/blog/post/2026-03-02-how-to-use-atop-for-advanced-system-monitoring-on-ubuntu/view
- below, a time-traveling resource monitor: https://fedoramagazine.org/below-a-time-traveling-resource-monitor/
- GUI task managers: https://itsfoss.com/gui-task-managers-linux/, https://itsfoss.com/mission-center-vs-resources/
- Rust system monitor (ratatui + sysinfo): https://thenewstack.io/building-a-real-time-system-monitor-in-rust-terminal/
- bottom (Rust): https://docs.rs/crate/bottom/latest
