# Architecture

**Status: PROPOSED (round 1, 2026-11-25).** Nothing here is approved. Each
section names the ADR in `decisions.md` that holds the reasoning and the
alternatives. Sources: architect proposal, security audit (SEC-xx IDs), and
research RES-001 to RES-006 (facts T-xxx in `knowledge.md`).

All numbers are named placeholders from `constants.md` (owner rule K-025).
The file and function layout comes later, in waterfall step 3 (`structure.md`).

---

## 1. Overview

- **One program, `lpm`, with subcommands** (ADR-001). Each running copy reads
  `/proc` itself, like top, htop and ps do. There is no daemon that the
  interfaces have to talk to.
- **Layered** (ADR-002). The three interfaces (CLI, TUI, GUI) only read input,
  draw output and ask for confirmation. Everything else lives in shared **core
  services** that never print and never read the keyboard (K-022).
- **Single-threaded** (ADR-005). No threads, no async. Live views run a "tick"
  every `REFRESH_INTERVAL`.
- **Every signal goes through one action service** (ADR-008). It opens a pidfd,
  proves the pidfd belongs to the process the user saw, shows the preview, and
  sends through that same pidfd. It never falls back to the PID number.
- **Rules run in exactly one place** per user (ADR-006, open question Q-024).

```
   +---------+      +----------------+      +----------------+
   |  cli    |      |  tui           |      |  gui           |   interfaces: parse input,
   | (+watch)|      |  (keys)        |      |  (mouse)       |   draw, confirm. No logic.
   +----+----+      +-------+--------+      +-------+--------+
        |                   +---- shared session tick ---+
        |                                |
 =======+================================+=================  core services
        |         |          |           |           |          |          |
   +----v---+ +---v-----+ +--v------+ +--v--------+ +v-------+ +v-------+ +v--------+
   |sampler | |process_ | |actions  | |rules +    | |engine_ | |audit   | |export / |
   |(CPU %, | |view     | |(pidfd,  | |rule_engine| |lock    | |(write, | |history  |
   |snapshot| |(sort,   | |signal,  | |           | |(flock) | |read,   | |(CSV,    |
   |)       | |filter,  | |renice,  | |           | |        | |filter) | |JSON)    |
   |        | |tree,    | |escalate)| |           | |        | |        | |         |
   |        | |groups)  | |         | |           | |        | |        | |         |
   +----+---+ +---+-----+ +----+----+ +-----+-----+ +---+----+ +---+----+ +----+----+
        |         |            |            |           |          |          |
   +----v---------v------------v------------v-----------v----------v----------v---+
   | proc_reader (read + parse /proc text) | model (plain structs) | users | paths |
   +-------------------------------------------------------------------------------+
```
Rule actions call `actions`. `actions` calls `audit`. Nothing calls an interface.

---

## 2. Modules (names are proposals)

| Module | Job | Used by | Main data (plain structs, owned types) |
|---|---|---|---|
| `model` | Shared structs and enums | all | **ProcessIdentity** {pid, start_time_ticks, comm}. **ProcessInfo** {pid, ppid, start_time_ticks, name, cmdline, state, effective_uid, user_name, nice, thread_count, rss_kib, memory_percent, cpu_percent_per_core: Option, is_kernel_thread}. **SystemInfo** {cpu_percent: Option, cpu_count, memory_total_kib, memory_available_kib, memory_used_kib, load averages, uptime_seconds, process_count}. **Snapshot** {taken_at, system, processes}. **CpuMode** {PerCore, WholeMachine} |
| `proc_reader` | Read and parse `/proc` files. Parse functions take text so they can be unit-tested on macOS (T-003, NFR-14). Reads bytes with `fs::read` and converts with `from_utf8_lossy` (SEC-02). Splits `stat` at the last `)` (T-014). A vanished process is skipped; an unreadable optional field becomes None, shown as "-" (NFR-03). | all | **ProcessDetails** {info, status_lines, children, cgroup_path, cgroup limits (read-only, FR-17), open_file_count: Option, thread_ids} |
| `users` | UID → user name from `/etc/passwd`, parsed by hand; falls back to the number | all | **UserTable** |
| `sampler` | Keeps the previous CPU counters, **keyed by (pid, start time)**, never by PID alone (SEC-03). CPU % = process tick change ÷ `/proc/stat` total tick change × CPU count × 100, stored per core and converted for display (K-009, K-013). Uses subtraction that can't underflow and guards every division. | all | **Sampler** {previous_process_ticks, previous_total_ticks} |
| `process_view` | Sort, filter, tree, group totals, hide kernel threads (FR-02/03/04/14, K-011) | all | **ViewOptions**, **Filter**, **TreeRow**, **GroupTotal** |
| `actions` | The only code that touches pidfds, signals and `setpriority` (§4) | all, rule engine | **SignalKind**, **PreparedSignal** (holds the pidfd), **PreparedRenice**, **PendingEscalation** {target, pidfd, deadline}, **ActionOutcome** {status, message}, **ActionStatus** {Success, AlreadyExited, Refused, PermissionDenied, Cancelled, Failed}, **ActionContext** {interface, trigger: User or Rule, rule line} |
| `rules` | Parse the rules file, with line-numbered errors (§5) | watch, TUI, GUI, `lpm rules check` | **Rule**, **Metric**, **Comparison**, **RuleAction** {Warn, Renice(n), Pause} |
| `rule_engine` | Evaluate rules each tick and keep per-(rule, process identity) state (§5) | the engine owner only | **RuleTracker** {true_since, fired_this_period, last_fired_at}, **RuleEngine** |
| `engine_lock` | Make sure only one rule engine runs (§5) | watch (owner); TUI/GUI (observers) | **EngineInfo**, **EngineStatus** {NotRunning, Running, Stopped} |
| `audit` | Write, read, filter and follow the audit log (§6) | all | **AuditEntry**, **AuditFilter**, **AuditTail** |
| `export` | CSV written by hand (RFC 4180 quoting), JSON through serde_json (§7) | CLI, GUI | **ExportDocument** |
| `history` | FR-16: record samples to CSV; min/avg/max | CLI | **HistorySummary** |
| `paths` | File locations (XDG): rules `~/.config/lpm/rules.conf`, log `~/.local/state/lpm/`, lock `$XDG_RUNTIME_DIR/lpm/` | all | — |
| `session` | The shared TUI/GUI tick: sample → build view → check pending escalations → read engine status → read new rule events from the log | TUI, GUI | **InteractiveSession** {sampler, snapshot, view options, **selected: ProcessIdentity** (never a row number, SEC-01), pending escalations, engine status, rule events, messages, next tick time} |
| `cli`, `tui`, `gui` | Argument parsing and drawing only. Every name and command line is passed through one `make_printable` function before display, which replaces control characters (SEC-02). | — | — |

---

## 3. Process model (ADR-001)

One binary with subcommands. The names are proposals:

- **Viewing:** `lpm list`, `lpm tree`, `lpm info <pid>`, `lpm summary`, `lpm groups`
- **Acting:** `lpm kill <pid> [--signal NAME] [--escalate <ms>] [-y]`, `lpm kill --name X`, `lpm renice <pid> <nice> [-y]`
- **Logs and data:** `lpm log [filters]`, `lpm export --csv|--json`, `lpm record`, `lpm history`
- **Rules:** `lpm rules check`, `lpm watch`
- **Live views:** `lpm top` (the TUI), `lpm gui`

How each part refreshes:
- Every LPM process has its own sampler.
- The TUI, GUI and `watch` take a snapshot every `REFRESH_INTERVAL`.
- `lpm list` needs two readings, `LIST_SAMPLE_INTERVAL` apart, or shows a lifetime average like `ps` (constant pending).

---

## 4. Acting on a process (ADR-008, ADR-009)

### 4.1 Sending a signal

The same flow serves the CLI, TUI, GUI and rules (K-026).

1. **Target.** The identity (pid, start time, name) from the snapshot the user saw. For the CLI with a bare PID, the identity is read fresh. For kill-by-name, every match is taken from one fresh snapshot.
2. **Self-check.** If the target is LPM's own process: Refused (K-016).
3. **Thread check.** If `Tgid` in `/proc/<pid>/status` differs from the PID: Refused ("that is a thread of process N").
4. **`pidfd_open(pid)`** (rustix). Error handling:
   - process gone (ESRCH): AlreadyExited;
   - kernel too old (ENOSYS): Refused, "this kernel lacks pidfd (needs Linux 5.3+); LPM never signals by PID number";
   - blocked by a sandbox (EPERM): Refused, "blocked by a sandbox";
   - too many open files (EMFILE): see the all-or-nothing rule below.
5. **Prove the pidfd is the right process** (SEC 2.1).
   - Read the start time and name from `/proc/<pid>/stat`.
   - Then `poll(pidfd, no wait)`. If it is readable, the process has already ended: AlreadyExited.
   - If the start time differs from the snapshot: Refused ("PID was reused").
   - **Why this proves it:** a PID stays with its process until that process is reaped, and the pidfd only becomes readable once the process ends. "Not readable" after the read therefore means the process held that PID the whole time, so the `/proc` read described it.
   - LPM does **not** use "signal 0", which rustix can't express safely (T-035).
6. **Preview** in every interface: PID, name, user, state, command, signal, escalation plan, children count ("children are not affected", K-018). Warnings:
   - state D: the signal may wait for the I/O to finish;
   - state T: a stopped process can't run its TERM handler (Q-031);
   - another user's process: likely to be refused.
7. **Confirm.** The CLI's `-y`/`--yes` skips the question; rules never ask (K-014, K-015). Cancelling is logged (Q-028).
8. **Re-check after confirmation.** Poll again, and compare the name (SEC-17): if the process ran a different program in the meantime, show the preview again.
9. **`pidfd_send_signal(pidfd, signal)`.** Errors:
   - not allowed (EPERM): PermissionDenied, with a plain explanation (no "use sudo");
   - gone (ESRCH): AlreadyExited;
   - PID namespace mismatch (EINVAL): a namespace message.
10. **Audit append.** If the log can't be written, warn; the action has already happened (K-019).
11. **Escalation** (K-017, K-020, K-027), only if the user asked for it and gave a wait in milliseconds:
    - **CLI:** wait with `poll(pidfd, wait)`.
    - **TUI/GUI:** store a PendingEscalation with a deadline and poll it each tick, without blocking.
    - If the pidfd becomes readable, the process exited and nothing more is sent.
    - Otherwise send SIGKILL through the **same pidfd**. ESRCH at that point just means it exited in time.
    - Quitting with pending escalations: Q-029.
12. **After sending,** "still alive?" is answered **only** through the pidfd, never through `/proc/<pid>`. A pidfd does not stop the PID number from being reused (SEC-04).

**Kill by name (FR-13):**
- Steps 2–5 for every match, holding all the pidfds.
- One combined preview and one confirmation, then steps 8–10 for each.
- **All or nothing:** if any pidfd can't be opened, abort before the confirmation and say why (SEC-25).
- A name longer than the 15-character kernel limit is also compared against the program path (SEC-14).

### 4.2 Renice of every thread (K-010)

`setpriority` has no pidfd version, so this uses "check before, prove after". It **detects** a wrong hit; it can't prevent one.

1. Steps 2–5, keeping the pidfd for "is the process still alive?".
2. List `/proc/<pid>/task/`.
3. Preview and confirm (Q-027). Show the old and new value and the thread count. Warn that a normal user can't undo an increase.
4. For each thread:
   - read its start time;
   - call `setpriority_process(thread id, value)`;
   - read the start time again. If it matches, the call hit that thread. If not, report "thread exited during renice".
   - Stop on the first permission error, because it applies to every thread.
5. Look again for threads created during the loop, up to `RENICE_MAX_PASSES` times. The baseline is KDE's single pass.
6. Report "N of M threads changed" and write one audit entry.

The nice value is checked against the range −20..19 before any call. Whether renice is allowed on kernels without pidfd is Q-032.

---

## 5. Rules: language, semantics, ownership (ADR-006, ADR-007)

### 5.1 One line per rule (a1)

Written in the style of monit:

```
if <matchers> <metric> <op> <value> for <duration> then <action> [cooldown <duration>]

matchers : name = <exact name> | cmdline contains "<text>" | user = <name or uid>
           (at least one; joined with "and"; each kind at most once)
metric   : cpu (percent, always per core) | mem (percent of total memory) | rss (with K/M/G)
op       : >  >=  <  <=
duration : number followed by s or m
action   : warn | renice <nice value> | pause      (never kill, K-015)
```

`#` starts a comment. A name longer than the kernel's 15 characters is a
parse error that suggests `cmdline contains` instead.

### 5.2 Matching

- All matchers must hold.
- Kernel threads, zombies and LPM's own process are never matched.
- `user` means the effective user, like `pgrep -u` (Q-026).

### 5.3 Duration, firing, retriggering and cooldown

State is kept per (rule, process identity), where identity = (pid, start time). A reused PID is therefore a new process with fresh state (SEC-10).

On every tick, for each matched process:

1. **No reading, or the condition is false:** reset `true_since` and `fired_this_period`. "No reading" includes CPU on the first tick, because CPU needs two readings.
2. **The condition is true:**
   - If `true_since` isn't set, set it to now.
   - **Fire** when all of these hold: it hasn't fired in this period, `now − true_since ≥ duration`, and either there is no cooldown or the cooldown has passed since the last firing.
   - Firing calls the action service, then marks "fired this period" and stores the time, **even if the action failed**. That way a permission error is logged once, not on every tick (SEC-31).

What follows from this:
- **Edge-triggered:** a rule fires at most once per continuous "true" period.
- **Cooldown** is optional, written per rule, and has no default (K-025).
- Without a cooldown, a rule fires again only after the condition has become false and then stayed true for the full duration again.

Other behaviour:
- **Process exits:** its state is deleted.
- **Engine restart:** all state is lost and durations start again. A paused process stays paused; rules never resume processes.
- **Actions:**
  - `warn` only writes an audit entry and prints a line.
  - `renice` and `pause` go through the action service exactly like a user action (pidfd, checks, audit), without preview or confirmation. Writing the rule is the approval.
- **Rules file:** read when the engine starts. A parse error means the engine refuses to start (fail closed).
  - The file must be owned by the user and not writable by others. If it isn't, it is refused (SEC-08), which protects `sudo lpm watch` from a planted rules file.
  - `lpm rules check` shows which current processes each rule would match.

### 5.4 Who runs the rules: proposal E1, an owner decision (Q-024)

The goal is that rules never run twice when several LPM interfaces are open, which is your requirement in K-022.

- **E1 (architect's recommendation): `lpm watch` is the only process that runs rules.**
  - It takes an exclusive kernel lock (`flock`) on `$XDG_RUNTIME_DIR/lpm/engine.lock` (local, per user, 0700).
  - A second `lpm watch` sees the lock is taken, says "already running as PID N", and exits.
  - The kernel releases the lock automatically when the owner exits or crashes, so no stale lock is left behind.
  - The lock `File` is stored in the engine struct for its whole life (SEC-09). Dropping it early would release the lock and let rules run twice.
  - **The TUI and GUI are observers.** They show "Rules: running in PID N since …" or "Rules: NOT running", the rule list, and live rule events read from the audit log.
  - **E1b:** they can also start the engine (spawn `lpm watch`) and stop it (a normal SIGTERM through the action service).
- **E2 (the auditor's variant): any interface may run the rules.** Whoever holds the lock runs them; the others retry each tick and take over when it is free.
  - Downside: a minimized GUI may stop ticking (reported egui issue #5136) while still holding the lock, so rules silently stop.
  - Rule state is also lost at every handover.

Edge cases:
- **Root:** root gets its own engine; LPM warns when it runs as root.
- **NFS:** if `XDG_RUNTIME_DIR` is unset, the lock falls back to the state directory with a warning, because NFS emulates `flock` (T-041).

---

## 6. Audit log (ADR-010)

- **Location** (K-019): `~/.local/state/lpm/audit.log`.
  - The directory is created with mode 0700 and the file with 0600.
  - Before use, check that the directory isn't a symlink and is owned by the user, without group or other write bits.
  - Open with `O_NOFOLLOW` through `rustix::fs::open`, not a hard-coded flag number, which differs between x86-64 and arm64.
  - Check the opened file is a regular file owned by the user.
  - If any check fails: warn and still act (K-019, SEC-07).
- **Format:** JSON Lines, one `AuditEntry` per line, through serde_json with derive (K-026). Fields:
  - time (epoch ms, UTC), LPM's PID, interface, the acting user;
  - trigger (user or rule) and rule line;
  - action, signal, escalation wait (ms), nice before and after, threads changed and failed;
  - target PID, start time, name, user;
  - result and message.
  - The full command line is **not** stored by default, because it can contain secrets (SEC-27; Q-028).
- **Writing:** build the whole line, including `\n`, in one String. Then open in append mode, take `File::lock()`, do **one** `write_all`, and close. Never use `writeln!` or `BufWriter`, which can split the line into several writes (SEC-06).
- **Reading:** parse line by line with `serde_json::from_str`; skip and count bad lines.
  - The filter is a plain `for` loop over time range, action, result, trigger, PID and name.
  - Observers read incrementally from a saved offset. They don't consume an unfinished last line, and they reset if the file shrank.
- **Viewing:** `lpm log` with filters in the CLI, and a filterable table in the GUI (K-021). The TUI shows rule events only.
- **Size:** no rotation unless the owner decides otherwise (`AUDIT_LOG_MAX_SIZE`, Q-030).

---

## 7. Export (ADR-011)

- **CSV is written by hand** with RFC 4180 quoting: wrap any field containing a comma, quote, CR or LF in quotes, and double the inner quotes. That's about ten lines, with unit tests and no crate.
- **JSON uses serde_json**, the same library as the audit log.
- **Flags:** `--csv` and `--json`, following util-linux's `--json` convention.
- **Exported files contain command lines.** The documentation must say so. Whether to guard against spreadsheet formula injection is Q-033.

---

## 8. Errors and exit codes (ADR-012)

- `Result<T, String>` for parsing, files, configuration and export. Messages say what failed, where, and why.
- Actions return `ActionOutcome { status, message }`. Interfaces turn the status into colours or exit codes.
- **CLI exit codes follow pgrep(1):** 0 = done or matched; 1 = no match, or nothing could be signalled; 2 = usage error; 3 = fatal.
- **Printing:** the CLI prints with `writeln!` and handles the result, so `lpm list | head` doesn't crash (SEC-13).
- **No panics on runtime data:** `.unwrap()` only where failure is impossible (Q-005).
- **TUI terminal restore:** comes from `ratatui::init`'s panic hook (NFR-11), if ratatui is chosen (Q-025).
- **setuid check:** if LPM's real and effective users differ (it was installed setuid), it refuses to run (SEC-15, NFR-12).

---

## 9. Dependencies and needed exceptions to CLAUDE.md §4 (ADR-013)

| Item | Why | What the team must explain |
|---|---|---|
| **rustix** ≥ 1.1.6, features `process`, `event`, `fs`, `param` | pidfd, poll, setpriority, `O_NOFOLLOW` open (K-026); clock ticks per second (K-037) | Library generics and an elided lifetime in its function signatures; we write neither. No `unsafe` in our code. |
| **serde** (derive) + **serde_json** | Audit log and JSON export (K-026) | `#[derive(Serialize, Deserialize)]` is a library macro that writes the code for us |
| **TUI library** (Q-025) | FR-11 | ratatui: one `terminal.draw(...)` closure; crossterm: library macros |
| **GUI library** (Q-002) | FR-21 | Closures, implementing a library trait, `Box<dyn>` (egui) or lifetimes in types (iced) |
| **Rust ≥ 1.89** | `File::lock` / `try_lock` for the engine lock and the audit log | Install with rustup |
| std extension traits (`OpenOptionsExt`, `DirBuilderExt`, `MetadataExt`, `CommandExt`) | File modes, owner checks, spawning `watch` | Imported with `use`, not defined by us |
| **Not used** | threads, async, `Arc/Mutex`, `Rc/RefCell`, `unsafe`, clap (the CLI is parsed by hand), the csv crate, anyhow/thiserror, date crates (Q-030) | — |

---

## 10. Requirement coverage

| Requirement | Where it lives |
|---|---|
| FR-01–05, FR-09, FR-14 | proc_reader, sampler, process_view, users |
| FR-06, FR-07, FR-13 | actions §4.1 |
| FR-08 | actions §4.2 |
| FR-10 | cli |
| FR-11 | tui + session |
| FR-21 | gui + session |
| FR-12 | audit §6 |
| FR-15 | rules, rule_engine, engine_lock §5 |
| FR-16 | history |
| FR-17 | proc_reader (read-only cgroup) |
| FR-19 | export §7 |
| NFR-01 | pidfd detection at the first action (§4.1 step 4) |
| NFR-03, NFR-09 | proc_reader, `make_printable`, input checks |
| NFR-11 | tui (ratatui panic hook) |
| NFR-12 | §6 checks, setuid refusal, root warning |
| NFR-13 | `make_printable` and the `NO_COLOR` check in the interfaces |
| NFR-14 | proc_reader takes text input |

---

## 11. Function list (waterfall step 2)

Approved per module by the owner. Owner of each module per the work split
in `roadmap.md`. Signatures are written informally; exact types are fixed in
`structure.md` (step 3). Where the code differs from these tables (extra
helpers, a dropped or moved function), `structure.md` lists what was
actually built and `knowledge.md` K-046 to K-057 say why.

### 11.1 `proc_reader` (Person A), APPROVED (P-018)

| Function | What it does | Why |
|---|---|---|
| `list_pids()` | Lists the number-named folders in `/proc` | Starting point for FR-01 |
| `read_text_file(path)` | Reads bytes and converts them with `from_utf8_lossy`; returns an error instead of crashing | NFR-03, SEC-02 |
| `parse_stat(text)` | Splits at the last `)`, then reads pid, name, state, ppid, utime, stime, nice, threads, start time and flags | FR-01, sampler, Person B's PID-reuse check (T-014) |
| `parse_status(text)` | Reads the effective UID, `Tgid` and `VmRSS` (kB) | FR-01 user and memory; Person B's thread check |
| `parse_cmdline(bytes)` | Turns NUL separators into spaces; empty means no command line | FR-01, FR-05 |
| `read_process(pid)` | Combines the three above; `None` if the process vanished | FR-01, NFR-03 |
| `read_process_identity(pid)` | Returns (pid, start time, name) | Hand-over to Person B (signal flow step 5) |
| `list_thread_ids(pid)`, `read_thread_start_time(pid, tid)` | Read `/proc/<pid>/task/` | Hand-over to Person B (FR-08) |
| `parse_cpu_totals(text)`, `count_cpus(text)` | Read the first `cpu` line and count the `cpuN` lines in `/proc/stat` | Sampler CPU %, FR-09 |
| `parse_meminfo(text)` | Reads `MemTotal` and `MemAvailable` | Memory %, FR-09 |
| `parse_loadavg(text)`, `parse_uptime(text)` | Read the load average and uptime | FR-09 |
| `count_open_files(pid)` | Counts entries in `/proc/<pid>/fd`; `None` if unreadable ("-") | FR-05 |
| `parse_cgroup(text)`, `read_cgroup_limits(path)` | Read the v2 `0::/path` line, then `cpu.max`, `memory.max`, `memory.high` | FR-17 (read-only) |
| `read_process_details(pid, children)` | Collects the `ProcessDetails` for one process; the caller passes the children from `process_view::find_children` | FR-05, FR-17. Added during implementation (P-023): nothing else built `ProcessDetails` |

Kernel threads are detected by the `PF_KTHREAD` bit in the `stat` flags
field, like htop (K-032, constant `PF_KTHREAD`). Memory comes from `VmRSS`
(kB) and CPU % is a ratio of tick counts, so neither the page size nor the
clock-tick rate is needed.

### 11.2 `users` (Person A), APPROVED (P-018)

| Function | What it does | Why |
|---|---|---|
| `parse_passwd(text)` | Builds the UID → name table from `/etc/passwd` text | FR-01 user column, FR-03 user filter, FR-14 per-user groups |
| `user_name_for_uid(table, uid)` | Returns the name, or the number if the UID isn't found | Same as `ps` when a UID has no name |
| `load_user_table()` | Reads `/etc/passwd` and calls `parse_passwd`; empty table if unreadable | Added during implementation (P-024): something has to read the file |

### 11.3 `sampler` (Person A), APPROVED (P-019)

| Function | What it does | Why |
|---|---|---|
| `new_sampler()` | Creates a sampler with no previous readings; first tick shows "-" for CPU %, like top's first screen | FR-01 |
| `take_snapshot(sampler, user_table)` | Reads every process and the system totals, computes CPU %, saves counters for the next tick | FR-01, FR-09; the one call the TUI, CLI and GUI make |
| `compute_process_cpu_percent(previous_ticks, current_ticks, total_tick_change, cpu_count)` | Tick change ÷ total tick change × CPU count × 100; subtraction can't go below zero; `None` instead of dividing by zero | FR-01, per core by default (K-013) |
| `compute_system_cpu_percent(previous_totals, current_totals)` | Busy share of the interval; busy = everything except `idle` and `iowait`, like htop | FR-09 |
| `convert_to_whole_machine(percent, cpu_count)` | Divides by the CPU count | K-009 switch |
| `compute_memory_percent(rss_kib, total_kib)` | RSS ÷ total × 100, guarded division | FR-01 |
| ~~`forget_exited_processes`~~ | Dropped in P-024: `take_snapshot` replaces the whole counter table each tick, which forgets exited processes by itself (K-050) | NFR-10 |
| `apply_lifetime_cpu_percent(snapshot)`, `read_clock_ticks_per_second()` | Fill every process with the lifetime CPU % for `lpm list`; tick rate from rustix (0 when not on Linux) | K-036, K-037; added in P-024 |
| `current_time_ms()` | Moved here from `history` (§11.7), because `take_snapshot` needs it first | P-024 |
| `compute_lifetime_cpu_percent(process_ticks, start_time_ticks, uptime_seconds, ticks_per_second)` | CPU seconds ÷ seconds since start × 100; `None` if started less than a tick ago | `lpm list` lifetime average (K-036), approved P-020 |

Previous counters are keyed by (pid, start time) (SEC-03).

### 11.4 `process_view` (Person A), APPROVED (P-019)

| Function | What it does | Why |
|---|---|---|
| `sort_processes(list, column, ascending)` | Sorts with `sort_by` and a short closure | FR-02 |
| `compare_by_column(a, b, column)` | Compares two processes on one column; missing values ("-") sort last | Keeps the closure to one line |
| `process_matches_filter(process, filter)` | Name (exact or substring), user, state, hide-kernel-threads | FR-03, K-011 |
| `apply_filter(list, filter)` | Keeps matching processes (plain `for` loop) | FR-03 |
| `build_tree(list)` | Rows of process + depth, depth-first; siblings follow the current sort order (like htop); a process whose parent isn't in the list is a root | FR-04 |
| `find_children(list, pid)` | PIDs of direct children | FR-05; Person B's kill preview |
| `group_by_user(list)`, `group_by_name(list)` | Process count, total CPU %, total RSS per group | FR-14 |

Tree with a filter: filter first, then build the tree from what's left (K-035).

### 11.5 `format` (Person A), DECIDED by agent (P-020, K-038)

Shared text helpers for the CLI, TUI and GUI, so no interface formats data
its own way (K-022).

| Function | What it does | Why |
|---|---|---|
| `make_printable(text)` | Replaces control characters with `?`, like ps | SEC-02, NFR-03: a process name can't mess up the terminal |
| `format_kib(kib)` | `512K`, `12.3M`, `1.2G` (powers of 1024, like top) | Memory columns |
| `format_percent(value)` | One decimal place, or `-` for `None` | CPU % before the second reading (NFR-03) |
| `format_uptime(seconds)` | `3 days, 04:05:06` | FR-09 |
| `state_description(state_char)` | `R` → `running`, … (proc_pid_stat(5) list) | FR-05 details, FR-03 help text |

### 11.6 `export` (Person A), DECIDED by agent (P-020)

| Function | What it does | Why |
|---|---|---|
| `csv_escape_field(text)` | RFC 4180: quote a field with a comma, quote, CR or LF, and double inner quotes | ADR-011, no csv crate |
| `csv_header()` | The column names in one line | FR-19 |
| `process_to_csv_row(process, cpu_mode)` | One process as one CSV line | FR-19 |
| `processes_to_csv(list, cpu_mode)` | Header plus every row | FR-19 |
| `processes_to_json(list)` | `serde_json::to_string_pretty` of the list | FR-19, K-026 |

Output goes to standard output and the user redirects it
(`lpm export --csv > ps.csv`), like `ps` and util-linux `--json` (K-043). The
GUI (Person B) writes the same text with `std::fs::write`. Spreadsheet formula
injection (Q-033): documented, not altered, like ps and glances (K-039).

### 11.7 `history` (Person A), DECIDED by agent (P-020)

`lpm record` writes samples; `lpm history` summarizes a recording (FR-16).

| Function | What it does | Why |
|---|---|---|
| `record_samples(filter, interval_ms, count, writer)` | Takes a snapshot every interval and writes one CSV row per matching process; flushes after each sample, so Ctrl-C loses nothing (no signal handler needed). Stops after `count` samples, or runs until Ctrl-C if no count, like `top -b -n` | FR-16 |
| `history_header()` | `time_ms,pid,start_time,name,cpu_percent,rss_kib` | FR-16 |
| `history_row(time_ms, process)` | One row, fields escaped with `csv_escape_field` | FR-16 |
| `parse_history_text(text)` | Reads rows back; skips and counts bad lines | FR-16 |
| `summarize_history(rows)` | Min/avg/max CPU % and RSS for each (pid, start time) | FR-16 |
| `current_time_ms()` | Moved to `sampler` (P-024) | — |

`HISTORY_SAMPLE_INTERVAL` defaults to `REFRESH_INTERVAL`, changeable with
`--interval <ms>` (like `top -d`).

### 11.8 `session` (Person A), DECIDED by agent (P-020)

The shared TUI/GUI tick (§2). Person B's GUI uses it too.

| Function | What it does | Why |
|---|---|---|
| `new_session(cpu_mode, refresh_interval)` | Creates an `InteractiveSession` with a new sampler and default view | FR-11, FR-21 |
| `tick_is_due(session, now)`, `time_until_next_tick(session, now)` | When to take the next snapshot; how long to wait for a key | Single-threaded loop (ADR-005) |
| `run_tick(session)` | Snapshot → `rebuild_view` → Person B's escalation check and rule status (stubs until B delivers) | FR-11, FR-21 |
| `rebuild_view(session)` | Filter → sort → tree (if on) into `session.rows` | FR-02/03/04 |
| `selected_process(session)` | Finds the selected process **by identity**, never by row number | SEC-01: the list moves between ticks |
| `move_selection(session, steps)` | Moves up/down and stores the new identity | Keyboard navigation |
| `add_message(session, text)` | Adds a status-line message (action results, errors) | Feedback after kill/renice |

### 11.9 `tui` (Person A), DECIDED by agent (P-020)

ratatui + crossterm (K-030). Keys follow htop, plus Enter for details like
btop, because htop has no details view (K-040).

| Function | What it does | Why |
|---|---|---|
| `run_tui(cpu_mode, refresh_interval)` | `ratatui::init()`, main loop, `ratatui::restore()` | FR-11, NFR-11 (init's panic hook restores the terminal) |
| `wait_for_key(timeout)` | `crossterm::event::poll` + `read`; `None` on timeout | Refresh while waiting for keys |
| `handle_key(tui_state, session, key)` | Sends the key to the handler for the current mode | FR-11 |
| `handle_normal_key`, `handle_filter_key`, `handle_signal_menu_key`, `handle_escalation_key`, `handle_confirm_key`, `handle_renice_key` | One handler per mode (`TuiMode`) | Keeps each function short |
| `draw_screen(frame, tui_state, session)` | Calls the draw functions below | FR-11 |
| `draw_summary_bar`, `draw_process_table`, `draw_status_line` | Top bar (FR-09), list or tree, messages and key help | FR-11 |
| `draw_details_popup`, `draw_signal_menu`, `draw_confirm_popup`, `draw_text_input` | Details (FR-05/17), signal choice, kill/renice preview (FR-07), filter/nice/wait input | FR-05, FR-07, FR-08 |

Keys: arrows/PgUp/PgDn move; `F3` or `/` search by name, `F4` or `\` filter;
`F5` or `t` tree; `F6` or `<`/`>` sort column, `I` invert; `P`/`M` sort by
CPU/memory; `K` show/hide kernel threads; `F7`/`]` and `F8`/`[` renice; `F9`
or `k` kill (signal menu → optional escalation wait → preview → confirm);
`c` CPU-mode switch; Enter details; `F10` or `q` quit.

### 11.10 `cli_view` (Person A), DECIDED by agent (P-020)

Person A's CLI subcommands. `main.rs` (shared) only dispatches.

| Function | What it does | Why |
|---|---|---|
| `run_list`, `run_tree`, `run_info`, `run_summary`, `run_groups`, `run_export`, `run_record`, `run_history`, `run_top` | One function per subcommand; each returns an exit code | FR-10 |
| `parse_view_options(args)` | `--sort <column>`, `--ascending`, `--name <exact>`, `--match <text>`, `--user <name>`, `--state <letter>`, `--all` (kernel threads), `--whole-machine` | FR-02, FR-03, K-009, K-011 |
| `parse_pid(text)` | Checks a PID is a positive whole number | NFR-09 |
| `print_process_table`, `print_tree`, `print_details`, `print_summary`, `print_groups` | Plain-text output with `writeln!`; a closed pipe ends quietly (`lpm list \| head`) | FR-10, SEC-13 |
| `print_view_help(subcommand)` | `--help` text for each subcommand | FR-10 |

Exit codes follow pgrep(1) (ADR-012). `lpm` with no arguments prints help,
like `kill` and `renice` (Q-034, K-041).

### 11.11 Hand-over contract with Person B

Person A provides: `proc_reader::read_process_identity`, `list_thread_ids`,
`read_thread_start_time`, `read_process`, `process_view::find_children`,
`sampler::take_snapshot`, the `session` functions, `format::make_printable`.

Person A needs from Person B (stubs until delivered; exact names come from
B's function list): prepare a signal for an identity (returns the preview data
or a refusal), send a prepared signal with optional escalation, check pending
escalations, prepare and apply a renice, and read the rule engine status.

### 12. Person B's modules, as built (P-031)

The exact functions are listed in `structure.md`; the reasons for each design
choice are in `knowledge.md` K-058 to K-074 and ADR-006 to ADR-013.

| Module | Why it exists | Main entry points |
|---|---|---|
| `actions` | The only code that touches pidfds, signals and `setpriority`, so every interface and every rule goes through the same checks and the same audit line (§4, K-022). | `prepare_signal` → `send_prepared_signal` / `cancel_prepared_signal`; `wait_and_escalate` (CLI) and `check_pending_escalations` (TUI/GUI tick); `prepare_signals_by_name`; `prepare_renice` → `apply_renice` |
| `audit` | FR-12: one JSON line per action in a private, symlink-proof file, written with one locked write so concurrent LPM processes can't mix lines (§6). | `append_audit_entry`, `read_audit_log`, `filter_audit_entries`, `format_time_utc` |
| `rules` | FR-15: the one-line rule language, parsed by hand, fail-closed with line numbers (§5.1). | `load_rules_file`, `parse_rule_line`, `rule_matches_process` |
| `rule_engine` | FR-15: per-(rule, pid, start time) timing: duration, edge-triggering, optional cooldown (§5.3). Pure logic, unit-tested with hand-made snapshots. | `evaluate_rules`, `execute_firing` |
| `engine_lock` | ADR-006 option **E1 (decided, K-058)**: only one `lpm watch` per user, guaranteed by `flock`; observers read its status. | `try_become_engine`, `read_engine_status` |
| `paths` | XDG locations for the rules file, the audit log and the lock. | `audit_log_path`, `rules_file_path`, `engine_lock_path` |
| `cli_action` | The `kill`, `renice`, `log`, `rules`, `watch` and `gui` subcommands. | `run_*` |
| `gui` | FR-21: egui/eframe window on the shared session (K-059). | `run_gui` |

Hand-over contract (§11.11) as delivered: the session's `run_tick` now also
calls `check_pending_escalations` and `read_engine_status`; the TUI's kill and
renice keys open previews built by `prepare_signal` / `prepare_renice`.
