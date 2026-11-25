# Research log

Findings from research tasks, labelled **VERIFIED** (authoritative source,
with URL), **SECONDARY** (blog or forum, with URL), or **ASSUMPTION**. Verified
findings that matter long-term are copied into `knowledge.md`.

## Existing research

- The Phase I survey (tools, practices, pitfalls, gaps) lives in `project.md`
  sections 1–7 with references in section 11. RES-001 below checked it against
  primary sources and lists the corrections it needs.

## Research entries

| ID | Date | Question | Finding summary | Label | Sources |
|---|---|---|---|---|---|
| RES-001 | 2026-11-25 | Are the survey's claims (project.md §1–6) correct? | Core OS facts are correct. About 12 claims need correcting or nuancing, and gaps G1 and G4 are overstated (see below). | VERIFIED unless marked | man7.org, docs.kernel.org, tool repos (listed below) |
| RES-002 | 2026-11-25 | How hard is each requirement, and what dependencies do they force? | The core can be written in plain std Rust. The GUI is the main strain on CLAUDE.md §4. Signals and renice need a crate, `unsafe`, or running external commands. VM graphics is the main GUI risk. | VERIFIED from docs.rs and official docs unless marked | listed below |
| RES-003 | 2026-11-25 | Are the requirements complete, testable and consistent with the course spec? | Most requirements aren't testable as written. 15 requirements are missing, 23 are ambiguous, 9 contradict something, and 3 are unnecessary or traced to the wrong spec item. Proposed acceptance criteria exist for every requirement. | Analysis (ASSUMPTIONS marked) | project.md, course PDF, CLAUDE.md |
| RES-004 | 2026-11-25 | What do standard tools do by default for each open decision (K-012 baseline)? | Captured in knowledge.md T-020 to T-028, sourced from tool source code and man pages. Of the owner's lesson-1 choices: CPU % with a switch matches all tools; kernel threads hidden matches htop/GNOME/KDE; renice every thread is a DEVIATION from top/htop/btop/GNOME/renice(1) but matches KDE. | VERIFIED (a few ASSUMPTIONs listed in T-entries' sources) | htop-dev/htop, procps-ng, aristocratos/btop, GNOME/gnome-system-monitor, KDE libksysguard and plasma-systemmonitor, util-linux, man7 |
| RES-005 | 2026-11-25 | What wait between SIGTERM and SIGKILL do standard tools use? | `kill --timeout` and `timeout -k` have no default (user must give it). Tools with a default range 3–90 s; 10 s is the most common (Docker, Podman, supervisord, Debian sendsigs). Details in T-029 to T-031. | VERIFIED | kill(1), timeout(1), systemd-system.conf(5), docs.docker.com, docs.podman.io, kubernetes.io, supervisord.org, smarden.org/runit, OpenRC start-stop-daemon(8), Debian sendsigs source |
| RES-006 | 2026-11-25 | Standard refresh intervals; ps/top CPU sampling; rustix, serde_json, CSV, flock, O_APPEND and XDG facts for the architecture | Refresh: top and htop 1.5 s (most common). rustix covers pidfd, kill and renice without `unsafe`, but has no safe pidfd "signal 0". std `File::lock` gives flock without a crate. One locked `write_all` per audit line. Details: T-032 to T-043. | VERIFIED (ASSUMPTIONs noted in the T-entries) | procps-ng, htop, btop, GNOME, glances sources; docs.rs rustix, serde_json, csv; man7; RFC 4180/8259; XDG spec |

---

## RES-001: Survey verification (researcher, round 1)

### Corrections the survey needs (project.md is owner-only; proposed for approval)

| # | Section | Survey says | Correction | Source |
|---|---|---|---|---|
| 1 | §1 states | R S D T Z I | Add `t` (tracing stop, 2.6.33+) and `X` (dead). `I` exists since 4.14. `T` means stopped by a signal. | proc_pid_stat(5) https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html |
| 2 | §1 nice | "only root can raise priority" | The privilege is CAP_SYS_NICE, or a suitable RLIMIT_NICE (ceiling 20 − rlim_cur, since 2.6.12). An unprivileged increase can't be undone. With autogroup (2.6.38+), nice only matters within a session. | getpriority(2), getrlimit(2), renice(1), sched(7) |
| 3 | §1 signals | numbers listed | Correct for x86 and ARM; different on Alpha/SPARC/MIPS/PARISC. Code should use signal names, not numbers. | signal(7) |
| 4 | §1 CPU % | "read twice … divide by total CPU time" | Clarify: top shows a share of elapsed time since the last update (above 100% possible for threaded tasks in Irix mode). **ps shows a lifetime average**, not a two-sample value. | top(1), ps(1) |
| 5 | §2.1 top | "you must type the PID to kill" | Wrong. Pressing Enter on a blank prompt targets the first task shown. | top(1) |
| 6 | §2.1 htop | — | F7 (raise priority) is superuser-only. htop also has `s` (strace) and `l` (lsof). The man page mentions no kill confirmation beyond the signal menu. | htop(1) |
| 7 | §2.1 btop | "more about looking than managing" | Outdated. btop sends any signal, and has renice since v1.4.6. | https://github.com/aristocratos/btop CHANGELOG |
| 8 | §2.1 atop | "shows processes that exited" | Only with process accounting, which needs root. Logs every 10 minutes and keeps 28 days by default. Has a `k` kill key. Note that man7/Arch `atop.1` documents pcp-atop, a different program. | https://raw.githubusercontent.com/Atoptool/atop/master/man/atop.1 |
| 9 | §2.1 glances | thresholds, event log | Understated. Glances runs **shell actions** on warning/critical thresholds (`critical_action=`). Its `k` key kills (standalone mode). | https://glances.readthedocs.io/en/latest/aoa/actions.html |
| 10 | §6 | "procps-ng: `pkill --require-handler` / `kill -r`" | `pkill -H` is procps-ng. **`kill -r` is util-linux.** | pgrep(1), kill(1) |
| 11 | §6 | "D state ignores even SIGKILL" | Nuance: TASK_KILLABLE sleeps (2.6.25+) are interrupted by fatal signals. Only true uninterruptible sleeps ignore SIGKILL. | https://lwn.net/Articles/288056/ (SECONDARY) |
| 12 | §2.4 strace | "-f on forking servers has caused hangs" | Not verifiable in the man page. Verified instead: a traced process runs slower, and setuid programs lose privileges while traced. | strace(1) |
| 13 | §2.3 cgtop | "no actions" | Correct, but it has a batch mode `-b` that the survey missed. | systemd-cgtop(1) |
| 14 | §2.5 Mission Center | "styled after Windows 11 Task Manager" | Unverified in official sources (Rust + GTK4 + service control are verified). | Mission Center Cargo.toml, missioncenter.io |
| 15 | §2.5 KSysGuard | client/server remote monitoring | Unverified. Replacement by Plasma System Monitor is verified. | bugs.kde.org 487190 |

### Gap claims weakened by existing tools

- **G1 (no TERM→KILL escalation):** util-linux `kill --timeout` (since 2.35)
  escalates using pidfd. `timeout -k`, systemd stop (TimeoutStopSec) and
  `killall -i` (confirm) also exist. **What's still missing:** an interactive
  viewer that combines a preview of children/matches, a protected list,
  escalation and an audit log.
- **G4 (no rules or alerts):** glances runs shell commands on thresholds.
  **What's still missing:** per-process rules with built-in actions (renice,
  stop) in an everyday tool.

### Tools and facts the survey missed
util-linux `kill --timeout`; `timeout -k`; `systemctl kill`; `pidwait`;
pgrep `-r` (by state) and `-P` (by parent); **process names (`comm`)
truncated to 15 characters**, which pgrep/killall match against; systemd-cgtop
`-b`; htop `s`/`l`; autogroup weakening nice; `environ` and `fd/` of other
users' processes are ptrace-protected. Not verified yet: `chrt`, `taskset`,
`prlimit`, `pidstat`/`sar`, `fuser`, `oom_score_adj`.

---

## RES-002: Feasibility and dependency evidence (feasibility analyst, round 1)

### Implementation facts that shape the requirements
- `comm` in `/proc/<pid>/stat` is in parentheses and may contain spaces and
  `)`. Split at the **last** `)`.
- Units: `rss` in stat is in pages; utime/stime are clock ticks. Avoid
  `sysconf` (which needs `unsafe` libc): take RSS from `VmRSS:` (kB) in
  `/proc/<pid>/status`, and compute CPU % as process-tick delta ÷ total-tick
  delta from `/proc/stat`. Clock ticks cancel out; multiply by the CPU count
  for the per-core convention.
- Nice is **per thread** on Linux (setpriority(2)). Renicing a PID changes the
  main thread only, unless every TID in `/proc/<pid>/task/` is reniced.
- A process killed by TERM can linger as a zombie with `/proc/<pid>`, so treat
  state Z as exited.
- No threads are needed: the TUI uses `crossterm::event::poll(interval)`. The
  GUI stores `last_refresh` and calls a repaint timer. Graceful-kill escalation
  can be a list of (pid, starttime, deadline) checked each tick.
- `std::os::unix::process::parent_id()` gives LPM's parent PID, but returns
  `sudo` when run under sudo.

### Dependency options (evidence only; decisions belong in ADRs)

| Need | Options | Evidence summary |
|---|---|---|
| GUI (FR-21) | egui/eframe 0.37, iced 0.14, gtk4-rs, Slint 1.19, Tauri 2 | egui: plain `if ui.button().clicked()`, but closures around every layout block (3 levels for tables), `impl App`, a boxed creator closure, wgpu by default (fails on some VM adapters; `glow` feature is a fallback). iced: fewest closures (free `update`/`view` functions + `match` on a Message enum), but `Element<'_, Message>` lifetimes and generics; software fallback (tiny-skia), so most robust in VMs. gtk4-rs: `Rc<Cell>`, `clone!` macro and move closures everywhere (heaviest). Slint: second markup language plus weak handles. Tauri: a whole HTML/JS frontend. |
| Live terminal (FR-11) | crossterm only, or ratatui 0.30 + crossterm | crossterm only: no closures, library macros (`execute!`), we write layout ourselves. ratatui: two closures (`run`, `draw`), built-in Table widgets, restores the terminal on exit. |
| Signals / renice (FR-06, FR-08) | nix 0.31, rustix 1.1, libc, spawn `kill`/`renice` | **nix has kill but no setpriority.** rustix has `kill_process`, `setpriority_process` and pidfd in one crate with no `unsafe`. libc needs `unsafe` on every call. Spawning commands needs no crate, but EPERM and ESRCH can't be told apart reliably. |
| /proc reading | by hand, procfs 0.18, sysinfo 0.40 | By hand: most code, all explainable, unit-testable on macOS. procfs: nested Results, traits to import, no CPU %. **sysinfo has no nice getter** (can't fully meet FR-01) and hides the /proc logic the exam will probably ask about. |
| CLI parsing (FR-10) | by hand (`std::env::args` + `match`), clap 4.6 derive | clap needs derive macros (library, not ours) and owner approval. |
| JSON (FR-19) | by hand, serde_json | JSON by hand needs string escaping. serde needs derive macros. CSV by hand is simple. |

### Environment
Ubuntu 24.04.4 / 25.10 arm64 desktop ISOs exist (kernel 6.8 ≥ 5.3 for pidfd,
cgroup v2 by default). UTM (free) uses virtio-gpu-gl (virgl). Some reports say
3D is experimental. VMware Fusion 13 offers OpenGL 4.3 for arm64 Linux.
**Recommendation: build each candidate GUI library's hello-world in the
chosen VM before choosing a library.**

Key sources: docs.rs pages for eframe, egui, egui_extras, iced, slint, ratatui,
crossterm, nix 0.31.3 (`sys::resource`), rustix (`process`), libc, procfs,
sysinfo, clap; gtk-rs book; tauri.app; man7 setpriority(2), proc_pid_stat(5),
pidfd_open(2); rerun-io/rerun#2918 (wgpu on lavapipe); UTM discussions
#7585 and #4887; VMware Fusion 13 release notes; cdimage.ubuntu.com.

---

## RES-003: Requirements analysis (requirements analyst, round 1)

### Missing (M)
M-01 job control (spec names it) · M-02 job scheduling (spec names it; FR-18
is mis-traced) · M-03 signal a whole tree or process group · M-04 latency NFR
(spec: benchmarks) · M-05 scale/stress NFR · M-06 input validation, long-run
stability, terminal restore · M-07 security NFR (no setuid, 0600 files, root
warning) · M-08 accessibility (spec: UI/UX) · M-09 CLI exit codes · M-10
"watch mode" used in FR-15 but never defined · M-11 config file (location,
format, errors) · M-12 D-state warning in safe kill · M-13 start-time
re-check before signalling (cheap fix for PID reuse) · M-14 testability NFR ·
M-15 `--help` for usage.

### Contradictions (C)
C-01 no feature-by-interface scope for CLI/TUI/GUI · C-02 confirmation (FR-07)
blocks scripts (FR-10) and rules (FR-15) · C-03 raw signals (FR-06) bypass
safe-kill protection · C-04 FR-11's kill doesn't say it uses safe kill · C-05
GUI and refresh vs CLAUDE.md §4 · C-06 syscalls vs the `unsafe` ban (Q-004) ·
**C-07 the MoSCoW definition "Could (only if time allows)" ranks features by
time, which the owner forbade** · C-08 NFR-01 requires cgroup v2 for
everything, though only FR-17 needs it · C-09 project.md §9 says "none
approved", but FR-11 and FR-21 are agreed.

### Ambiguous (A)
23 items, covering units, defaults and conventions: CPU % convention, Mem %
base, user = real UID, kernel threads, sort ties, `comm` vs cmdline matching,
tree roots, graceful-kill N and "children" scope, renice absolute vs relative
and per-thread, memory-used definition, refresh interval, audit-log path and
format, rule grammar, CSV columns, GUI with no display, kernel minimum,
"single executable" with dynamic GUI libraries, NFR-05/06 not measurable.

### Unnecessary or mis-traced (U)
U-01 NFR-06 is a team constraint, not a product NFR · U-02 FR-18 traced to
"job scheduling" is really containment · U-03 FR-20 overlaps the cheaper
start-time check (M-13).

### Acceptance criteria
Proposed for every FR and NFR, using test processes: `sleep 1000`,
`yes > /dev/null`, a SIGTERM-ignoring bash loop, a zombie-maker, a 2-child
tree, a 200 MB memory hog, a 5-thread process, 1000 sleeps (stress), a
`/bin/true` churn loop, a root process, and a binary whose name contains
`) (` and spaces. These go into project.md §9 once the owner decides the open
questions (Q-009 to Q-020).
