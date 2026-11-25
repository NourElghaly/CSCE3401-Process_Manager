# Architecture decision records (ADRs)

New ADRs are always **PROPOSED**. Only the owner's explicit approval
(`APPROVE DECISION ADR-###`) makes one APPROVED. Approving a decision does not
authorize implementation.

## Index

| ID | Title | Status | Date |
|---|---|---|---|
| ADR-001 | One binary with subcommands; each process reads /proc itself | PROPOSED | 2026-11-25 |
| ADR-002 | Layered design: shared core services, thin interfaces, selection by process identity | PROPOSED | 2026-11-25 |
| ADR-003 | Read /proc with our own parsers | PROPOSED | 2026-11-25 |
| ADR-004 | CPU % from tick differences, keyed by (pid, start time) | PROPOSED | 2026-11-25 |
| ADR-005 | Single thread with ticks; no threads or async | PROPOSED | 2026-11-25 |
| ADR-006 | Rule engine ownership: `lpm watch` is the sole executor (flock) | PROPOSED (owner choice E1/E2 pending, Q-024) | 2026-11-25 |
| ADR-007 | Rule language and semantics | PROPOSED | 2026-11-25 |
| ADR-008 | Signal flow: pidfd first, proof by poll, same pidfd for escalation | PROPOSED | 2026-11-25 |
| ADR-009 | Renice every thread: check before, prove after | PROPOSED | 2026-11-25 |
| ADR-010 | Audit log: JSON Lines, one locked write per line, hardened path | PROPOSED | 2026-11-25 |
| ADR-011 | Export: CSV by hand, JSON via serde_json | PROPOSED | 2026-11-25 |
| ADR-012 | Errors as `Result<T, String>` plus an action-status enum; pgrep exit codes | PROPOSED | 2026-11-25 |
| ADR-013 | Dependencies and CLAUDE.md §4 exceptions | PROPOSED | 2026-11-25 |

Owner decisions are K-xxx in `knowledge.md`; verified facts are T-xxx;
security findings are SEC-xx (security audit, 2026-11-25, summarized in
`risks.md`).

---

## ADR-001 — One binary with subcommands; each process reads /proc itself

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** How do the CLI, TUI and GUI run and get their data?
- **Requirements:** FR-10, FR-11, FR-21, NFR-02, K-022.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **P1: one binary `lpm` with subcommands; each running copy reads /proc** | Single executable (NFR-02); no messaging between processes; the CLI works alone; same model as top, htop and ps | /proc is read once per open interface (small cost); each copy has its own CPU % baseline |
| P2: a daemon plus clients over a socket | /proc read once; one rule engine automatically | Protocol, daemon lifecycle and reconnects to write and explain; the CLI depends on the daemon |
| P3: separate binaries sharing a library | The CLI doesn't link GUI libraries | Breaks "single executable"; more build setup |

- **Recommendation:** P1.
- **Justification:** It is the simplest model that meets every requirement, and it matches the standard tools (K-012).
- **Assumptions:** The GUI library loads its display libraries at runtime, so `lpm list` starts on a machine with no display (to verify in the VM, R-007).
- **Risks:** Running several interfaces costs extra /proc reads, and they are measured (NFR-05).
- **Evidence:** Architect proposal §2a; T-027 (only top, glances and cgtop combine views); NFR-02.
- **Reconsider if:** the GUI library forces display libraries at startup, or measured overhead with several interfaces is unacceptable.

## ADR-002 — Layered design: shared core services, thin interfaces, selection by identity

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** How do we avoid duplicating logic across three interfaces (K-022), and make sure an action hits the process the user meant?
- **Requirements:** K-022, all FRs, R-009, SEC-01.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **Core services that never print or read input; interfaces only draw and confirm; one shared "session tick" for TUI and GUI; the selection is stored as (pid, start time)** | One implementation of every rule (safe kill, audit); testable without a screen; a re-sort can't move the selection to another process | Interfaces must pass everything through the core |
| Each interface with its own logic | Faster to start | Three copies drift apart (R-009); forbidden by K-022 |
| Selection by row number | Simplest | A refresh can re-sort the list so the wrong process gets killed (SEC-01, HIGH) |

- **Recommendation:** The first option.
- **Justification:** It satisfies K-022 directly and closes SEC-01.
- **Assumptions:** Both GUI candidates let the app keep its own state struct (true for egui and iced, RES-002).
- **Risks:** The session struct can grow large, so keep it to plain fields.
- **Evidence:** Architect §A; security SEC-01.
- **Reconsider if:** the chosen GUI library forces its own state model.

## ADR-003 — Read /proc with our own parsers

- **Status:** PROPOSED (answers Q-003 if approved) · **Date:** 2026-11-25
- **Problem:** How does LPM read process information?
- **Requirements:** FR-01–05, FR-17, NFR-03, NFR-14.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **Hand-written parsers on text (`fs::read` + `from_utf8_lossy`)** | Every line is ours and explainable (oral exam); unit-testable on macOS on saved text; no crate | More code; we own the edge cases (`)` in names, units) |
| procfs crate | Less parsing code | Nested Results, traits to import; still no CPU % |
| sysinfo crate | Very little code | **No nice-value getter** (can't meet FR-01, T-018); hides the /proc logic the exam will ask about |

- **Recommendation:** Hand-written parsers.
  - Kernel threads are detected with the `PF_KTHREAD` flag in stat (value to verify) or by parent PID 2 (to decide at design step 2).
  - User names come from `/etc/passwd` parsed by hand, with the UID number as fallback.
- **Justification:** Explainability, and FR-01 can't be met with sysinfo.
- **Assumptions:** The test VM uses `/etc/passwd` users only (no LDAP).
- **Risks:** Parsing bugs, mitigated by unit tests with tricky names (`a) b (c`) and invalid UTF-8 (SEC-02).
- **Evidence:** RES-002, T-014, T-018, SEC-02.
- **Reconsider if:** the parsing code becomes too large to explain.

## ADR-004 — CPU % from tick differences, keyed by (pid, start time)

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** CPU % isn't stored by the kernel; how is it computed safely?
- **Requirements:** FR-01, FR-09, FR-15, K-009, K-013.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **Process tick change ÷ `/proc/stat` total tick change × CPU count × 100 (per core); previous values keyed by (pid, start time); underflow-safe subtraction** | No `sysconf`, so no `unsafe` (clock ticks cancel out, T-010); a reused PID can't produce a negative or huge value | Needs two readings |
| Divide by elapsed wall time × clock ticks per second | Same as top | Needs `sysconf(_SC_CLK_TCK)`, which needs libc `unsafe` |
| Key by PID only | Simpler | PID reuse gives underflow: panic or a giant CPU % that can trigger a rule (SEC-03, HIGH) |

- **Recommendation:** The first option. Store per core; convert to whole-machine only for display.
- **Justification:** Matches top and htop (T-020), and closes SEC-03.
- **Assumptions:** `/proc/stat`'s first line sums all CPUs.
- **Risks:** First-tick values are unknown, so show "-" (or a lifetime average for `lpm list`, pending `LIST_SAMPLE_INTERVAL`).
- **Evidence:** T-002, T-010, T-020, T-033, SEC-03.
- **Reconsider if:** measurements disagree with top beyond `CPU_TOLERANCE`.

## ADR-005 — Single thread with ticks; no threads or async

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** Live views must refresh and wait for escalations without freezing.
- **Requirements:** FR-07, FR-11, FR-21, R-010, CLAUDE.md §4.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **One thread. CLI may block. TUI waits for keys until the next tick. GUI uses the library's repaint timer. Escalations are deadlines checked each tick.** | No `Arc/Mutex` or async; easy to explain | A tick must finish quickly (measured, NFR-05) |
| A background thread for sampling | UI never waits for /proc | Threads plus shared state need `Arc<Mutex>`, forbidden without approval |
| async runtime | Scales | Far beyond the team's level |

- **Recommendation:** Single thread.
- **Justification:** Meets the requirements within CLAUDE.md §4.
- **Assumptions:** One tick's /proc read fits comfortably inside `REFRESH_INTERVAL` (hypothesis; measure).
- **Risks:**
  - A minimized GUI may stop ticking, so escalations can fire late, never early. Say so in the preview.
  - Rules don't run in the GUI under E1 (ADR-006).
- **Evidence:** RES-002; egui issue #5136 (SECONDARY).
- **Reconsider if:** a tick measurably exceeds `REFRESH_INTERVAL` at `STRESS_PROCESS_COUNT`.

## ADR-006 — Rule engine ownership: `lpm watch` is the sole executor (flock)

- **Status:** PROPOSED. The owner must choose E1 or E2 (Q-024).
- **Date:** 2026-11-25
- **Problem:** Rules must never run twice when several interfaces are open (K-022). Who runs them, and what happens when that process stops?
- **Requirements:** FR-15, K-015, K-021, K-022.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **E1: only `lpm watch` runs rules, guarded by an exclusive `flock` on `$XDG_RUNTIME_DIR/lpm/engine.lock`; TUI/GUI show status and events and can start (spawn) or stop (SIGTERM via the action service) the engine** | Exactly one executor, guaranteed by the kernel; the kernel releases the lock on exit or crash (T-041); the UI can't stall it; matches standard practice (rules live in daemons like monit, T-028) | Rules only run while `watch` runs; "rules in TUI/GUI" means view, start and stop (an interpretation of K-021) |
| E2: whichever interface gets the lock runs rules; the others retry each tick and take over | Literal reading of K-021; automatic handover | A minimized GUI or a Ctrl-Z'd TUI keeps the lock while not ticking, so rules silently stop; state lost at each handover; unclear which window acts |
| E3: E1 plus a systemd user service for auto-restart | Restarts after a crash | Install step; restart timing constants; can be added later |
| E4: every interface runs rules and de-duplicates through a shared file | No owner needed | Hard to prove "never twice" (rejected) |

- **Recommendation:** E1 with start and stop from the TUI/GUI (E1b).
- **Justification:**
  - The kernel guarantees a single executor.
  - Failure is visible ("Rules: NOT running") instead of silent.
  - Matches standard daemons.
- **Assumptions:**
  - `XDG_RUNTIME_DIR` is set on the test VM (normal with systemd logins).
  - Spawning `watch` in its own process group keeps it alive when the terminal closes (to verify).
- **Risks and consequences:**
  - Dropping the lock `File` early would release the lock (SEC-09), so it lives inside the engine struct.
  - NFS fallback (warn).
  - Root runs its own separate engine (warn).
- **Evidence:** flock(2), T-041, XDG spec (T-043), SEC-09, architect §C.
- **Reconsider if:** the owner reads K-021 as "the TUI and GUI must execute rules themselves". Then use E2 with a visible "rules running in this window" indicator.

## ADR-007 — Rule language and semantics

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** The owner asked for one-line rules with defined matching, duration tracking, retriggering and cooldown (K-026).
- **Requirements:** FR-15, K-015, K-025, K-026.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **monit-style line `if <matchers> <metric> <op> <value> for <duration> then <action> [cooldown <duration>]`; edge-triggered per (rule, process identity); optional per-rule cooldown with no default** | Matches monit (standard, T-028); parsed by hand; no invented defaults | One test per rule; no OR (write two rules) |
| Level-triggered (fire on every tick while true) | Simplest | Floods the audit log; a failing action errors every tick (SEC-29, SEC-31) |
| A config format such as TOML | Flexible | Needs a crate and serde; harder to read in one line |

- **Recommendation:** The first option. Full semantics are in architecture.md §5.1–5.3:
  - at least one matcher;
  - `name` is an exact comm match, at most 15 characters;
  - `user` is the effective UID;
  - reset on a false or unreadable sample;
  - fire once per true period; mark as fired even if the action failed;
  - state lost on engine restart;
  - the file must be owned by the user and not writable by others;
  - fail closed on any parse error.
- **Justification:** Owner decision a1, plus the standard baseline (monit), plus safety findings.
- **Assumptions:** CPU in rules always uses the per-core convention, regardless of the display switch.
- **Risks:**
  - A rule pausing the desktop shell or the user's terminal (SEC-11, owner decision Q-031).
  - Paused processes stay paused after the engine stops.
- **Evidence:** monit docs; SEC-08, SEC-10, SEC-29, SEC-31.
- **Reconsider if:** users need OR or several tests per rule.

## ADR-008 — Signal flow: pidfd first, proof by poll, same pidfd for escalation

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** Deliver signals to exactly the process the user saw, including through a delayed escalation, without falling back to PID signalling (K-026).
- **Requirements:** FR-06, FR-07, FR-13, K-014, K-016, K-017, K-018, K-020, K-026, K-027, NFR-01.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **open pidfd → read start time and name → `poll(pidfd)` not readable proves identity → preview and confirm while holding the pidfd → re-check → `pidfd_send_signal` → escalation with `poll(pidfd, wait)` and SIGKILL on the same pidfd → refuse if pidfd is unavailable** | Closes the PID-reuse race (with proof); matches `kill --timeout`'s use of pidfd (T-011); no `unsafe` | Needs Linux 5.3+; holds one fd per target |
| Liveness proof with "signal 0" through the pidfd | Also valid | Not documented; rustix can't express it without `unsafe` (T-035) |
| PID-based `kill(2)` with a start-time check | Works on any kernel | Race remains; forbidden by the owner (no silent fallback) |

- **Recommendation:** The first option (architecture.md §4.1).
  - Self-signalling is refused.
  - Thread IDs are refused.
  - All-or-nothing for kill-by-name.
  - After sending, liveness only through the pidfd.
- **Justification:** Proof in security audit §2.1. A PID can't be reused before reaping, and a pidfd isn't readable before exit, so "not readable after the /proc read" means the read described the pidfd's process.
- **Assumptions:** The kernel provides the documented pidfd semantics (pidfd_open(2), pidfd_send_signal(2)).
- **Risks:**
  - The same PID reused within one clock tick (SEC-26). Mitigated by also comparing comm.
  - exec between preview and send (SEC-17). Mitigated by re-checking comm.
  - Kernels older than 5.3 can't signal at all (NFR-01).
- **Evidence:** T-034 to T-037, SEC-04, SEC-05, SEC-17, SEC-18, SEC-25, LWN 801319.
- **Reconsider if:** the target environment can't run Linux 5.3+.

## ADR-009 — Renice every thread: check before, prove after

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** K-010 requires renicing every thread, but `setpriority` has no pidfd version.
- **Requirements:** FR-08, K-010.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **For each TID: read its start time → `setpriority_process(tid)` → read again; equal means it hit that thread; rescan for new threads up to `RENICE_MAX_PASSES`; report "N of M"** | Detects any wrong hit; same approach as KDE (T-021) plus verification | Detects, can't prevent, a TID reused within the tiny window |
| Main thread only | Matches top and htop | Contradicts K-010 |
| No verification | Simplest | A reused TID would be reniced silently |

- **Recommendation:** The first option. Validate −20..19 before any call. Stop on the first permission error. Warn that a normal user can't undo an increase.
- **Justification:** Best achievable without a kernel interface for it.
- **Assumptions:** Passing a TID to setpriority affects only that thread (T-038; KDE relies on it).
- **Risks:** A partial result if the process exits mid-loop, which is reported.
- **Evidence:** getpriority(2), sched(7), T-017, T-021, SEC-20.
- **Reconsider if:** the kernel adds a pidfd-based priority call.

## ADR-010 — Audit log: JSON Lines, one locked write per line, hardened path

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** Several LPM processes write one log at the same time. It must stay readable, private and safe from symlink tricks.
- **Requirements:** FR-12, K-019, K-021, K-026, NFR-12.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **Build the full line, open append, `File::lock()`, one `write_all`, close; dir 0700, file 0600, `O_NOFOLLOW` via rustix, ownership checks** | No interleaving even on short writes (T-042); std-only locking; resists the sudo + symlink attack (SEC-07) | Needs Rust 1.89+ |
| Append with one `write_all` and no lock | Simpler | Not guaranteed by POSIX; a short write can split a line |
| One log per process | No sharing | Viewing has to merge files; breaks K-019's single path |

- **Recommendation:** The first option. Location `~/.local/state/lpm/audit.log` (XDG state dir, T-043).
  - Epoch-ms UTC timestamps.
  - No full command line by default (SEC-27, Q-028).
  - Tolerant reader that skips bad lines.
  - Incremental tail for observers.
  - No rotation unless the owner decides (Q-030).
- **Justification:** Owner decisions plus security findings.
- **Assumptions:** The home directory is on a local disk on the test VM.
- **Risks:**
  - Unbounded growth (SEC-29), limited by edge-triggered rules.
  - NFS corrupts appends (SEC-30), so a warning is documented.
- **Evidence:** open(2), write(2), flock(2), std `OpenOptions`, SEC-06, SEC-07.
- **Reconsider if:** the owner wants rotation or NFS support.

## ADR-011 — Export: CSV by hand, JSON via serde_json

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** FR-19 needs CSV and JSON output in the CLI and GUI.
- **Requirements:** FR-16, FR-19, K-026.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **CSV by hand with RFC 4180 quoting; JSON with serde_json (already used by the audit log)** | About 10 lines for CSV, fully explainable; one JSON library for everything | We test the quoting ourselves |
| csv crate | Proven | Another crate with a serde-based API |

- **Recommendation:** The first option. Flags `--csv` and `--json`. Document that exports contain command lines.
- **Justification:** Owner decision c2 (serde_json reused); explainability.
- **Assumptions:** Users open CSV in spreadsheets (formula-injection question Q-033).
- **Risks:** Quoting bugs, covered by unit tests with commas, quotes and newlines.
- **Evidence:** RFC 4180 (T-040), T-027, T-039.
- **Reconsider if:** CSV edge cases grow beyond simple quoting.

## ADR-012 — Errors as `Result<T, String>` plus an action-status enum; pgrep exit codes

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** How do functions report failures in beginner-readable Rust?
- **Requirements:** NFR-03, NFR-04, NFR-09, FR-10.
- **Alternatives:**

| Option | Advantages | Disadvantages |
|---|---|---|
| **`Result<T, String>`; `ActionOutcome {status, message}` where callers must branch; CLI exit codes 0/1/2/3 as in pgrep(1); stdout write errors handled** | Plain `match` everywhere; standard exit codes; no panic on a closed pipe (SEC-13) | String errors can't be matched (fine where they're only shown) |
| One error enum per module | Precise | Boilerplate; pushes towards `From` conversions |
| anyhow / thiserror | Concise | Crates, macros and `Box<dyn Error>` against CLAUDE.md §4 |

- **Recommendation:** The first option. Refuse to run if installed setuid (SEC-15).
- **Justification:** Readability plus the standard exit codes (K-012).
- **Assumptions:** None beyond the above.
- **Risks:** Inconsistent messages, mitigated by a message checklist in review.
- **Evidence:** pgrep(1), std `println!` docs, SEC-13, SEC-15.
- **Reconsider if:** callers need to branch on many error kinds.

## ADR-013 — Dependencies and CLAUDE.md §4 exceptions

- **Status:** PROPOSED · **Date:** 2026-11-25
- **Problem:** Which crates are used, and which advanced syntax is allowed because of them?
- **Requirements:** K-026, FR-11, FR-21, CLAUDE.md §4.
- **Alternatives and choices:**

| Item | Proposal | Alternatives considered |
|---|---|---|
| rustix ≥ 1.1.6 (`process`, `event`, `fs`, `param`) | Approved in substance by K-026; `param` added by the owner in P-020 for `clock_ticks_per_second()` (lifetime CPU % in `lpm list`, like ps); ADR records version and features. Fixes RUSTSEC-2026-0486. | nix (no setpriority), libc (`unsafe`) |
| serde (derive) + serde_json | Approved in substance by K-026 | Hand-written JSON (escaping risk) |
| TUI | ratatui + crossterm, **approved by owner (P-017, Q-025)** | crossterm only (more code, manual terminal restore) |
| GUI | **pending Q-002** after a VM hello-world test of egui and iced (R-007) | gtk4-rs, Slint, Tauri (heavier syntax or a second language) |
| CLI parsing | By hand with `std::env::args` + `match` | clap (derive macros) |
| Toolchain | Rust ≥ 1.89 via rustup, for `File::lock` | rustix `flock` instead |

- **Recommendation:** As in the table. Record each allowed exception (closures in GUI/TUI calls, library traits, derive macros) in one list in CLAUDE.md once the owner approves.
- **Justification:** Owner decisions plus RES-002 evidence.
- **Assumptions:** Ubuntu arm64 VM, rustup available.
- **Risks:** Supply chain. Pin versions with `Cargo.lock`; `cargo audit` needs owner approval (SEC-34).
- **Evidence:** RES-002, RES-006, SEC-34.
- **Reconsider if:** a VM test shows a GUI candidate fails to render.

---

## Template (copy for each new ADR)

```
## ADR-### — <title>

- **Status:** PROPOSED | APPROVED | REJECTED | SUPERSEDED (by ADR-###)
- **Date proposed / decided:**
- **Owner decision ref:** (prompt ID)

### Problem
### Relevant requirements
### Alternatives
| Option | Advantages | Disadvantages |
|---|---|---|
### Recommendation
### Technical justification
### Assumptions
### Risks and consequences
### Supporting evidence
### Reconsider if
```
