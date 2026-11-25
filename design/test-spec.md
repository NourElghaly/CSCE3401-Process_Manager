# Test specification

**Status: PROPOSED (2026-11-25).** Test cases for the requirements in
`project.md` §9 and the design in `architecture.md`. Per the constants rule
(CLAUDE.md §1), every number is a **named placeholder** until the owner
approves a value in `constants.md`. Tests run on the Linux VM unless marked
**[macOS]**, meaning they also run on the Mac with `cargo test`.

## Test processes (fixtures)

| Name | How to start it | Used for |
|---|---|---|
| SLEEP | `sleep <long>` | idle process, state S |
| BUSY | `yes > /dev/null` | one fully busy core |
| TRAP | `bash -c 'trap "" TERM; while :; do sleep 1; done'` | ignores SIGTERM (escalation) |
| ZOMBIE | `bash -c 'sleep 1 & exec sleep <long>'` | child becomes a zombie |
| TREE | `bash -c 'sleep <long> & sleep <long> & wait'` | parent with two children |
| MEM | a script holding a large buffer | known RSS |
| THREADS | a script with several sleeping threads | renice every thread |
| STRESS | `STRESS_PROCESS_COUNT` sleeps | scale |
| CHURN | `while :; do /bin/true; done` | processes vanishing mid-read |
| ROOTPROC | PID 1 or `sudo sleep <long>` | permission errors |
| WEIRD | a copy of `sleep` named `a) b (c` | parser edge case |
| ESCNAME | a process that writes an escape sequence into its own `comm` | terminal-injection check |
| STOPPED | SLEEP or TRAP after `kill -STOP` | stopped targets |

Reference tools for comparison: `ps`, `top -b`, `free`, `/proc` itself.
Tolerances are placeholders: `CPU_TOLERANCE` and `MEM_TOLERANCE`, measured
first from how much `top`/`ps` vary between runs on the VM.

## Unit tests [macOS]

| ID | Area | Check |
|---|---|---|
| U-01 | stat parser | Normal line; name with spaces and `)` (WEIRD); truncated, empty and garbage text return an error, never a panic |
| U-02 | status parser | Uid, Tgid, VmRSS; missing keys → None |
| U-03 | invalid UTF-8 | Bytes that aren't valid UTF-8 are converted (lossy), not rejected |
| U-04 | `make_printable` | Control characters (including ESC) are replaced |
| U-05 | CPU % maths | Known tick differences give the expected value; a counter that goes backwards (PID reuse) never underflows; a zero total change doesn't divide by zero |
| U-06 | sort/filter/tree | Numeric vs text sort, ties by PID, AND of filters, orphans become roots, each PID once |
| U-07 | rule parser | Valid lines; each error gives its line number; a name over 15 characters is an error; a rule with no matcher is an error |
| U-08 | rule engine | With scripted snapshots: fires after the duration; resets on a false or unreadable sample; fires once per true period; cooldown respected; a new start time means fresh state; marked fired even when the action fails |
| U-09 | CSV writer | Fields with comma, quote, CR and LF are quoted; inner quotes doubled |
| U-10 | audit entry | serde round trip; a name with quotes, newline and ESC stays on one JSON line |
| U-11 | audit reader | Bad lines skipped and counted; an unfinished last line isn't consumed; offset resets if the file shrank |
| U-12 | input validation | PID `abc`, `-5`, too large; nice outside −20..19; unknown signal; wait not a number → error, no panic |

## Functional tests (Linux VM)

| ID | Requirement | Steps | Expected |
|---|---|---|---|
| F-01 | FR-01 | Start SLEEP, BUSY, MEM, THREADS, ZOMBIE, STOPPED, WEIRD | PID, PPID, user, state, nice, threads, command equal `ps`; BUSY CPU ≈ one full core within `CPU_TOLERANCE`; MEM RSS within `MEM_TOLERANCE`; states S, Z, T correct; WEIRD parsed correctly |
| F-02 | FR-01 | Switch the CPU convention | BUSY shows per-core value by default, divided by CPU count after the switch |
| F-03 | FR-01 | Kernel threads | Hidden by default; shown after the option |
| F-04 | FR-02/03 | Sort every column; filter by name exact/substring, user, state | Order checked by script; filters return exactly the expected set |
| F-05 | FR-04 | TREE | Both children under the parent; every PID once |
| F-06 | FR-05 | Details of SLEEP and ROOTPROC | Command line, children, cgroup match `/proc`; unreadable fields show "-" with a reason |
| F-07 | FR-06 | TERM, INT, HUP, KILL, STOP, CONT on SLEEP | Each takes effect (gone, or state T/S) |
| F-08 | FR-06 | LPM targets its own PID | Refused, logged |
| F-09 | FR-06 | A thread ID instead of a process ID | Refused with "thread of process N" |
| F-10 | FR-07 | Kill with preview, answer "no" | Nothing sent; cancellation logged (if Q-028 says so) |
| F-11 | FR-07 | `-y` in a script with stdin from `/dev/null` | Acts without asking |
| F-12 | FR-07 | Escalation on SLEEP with wait `W` ms | Exits on TERM; KILL never sent (log shows TERM only) |
| F-13 | FR-07 | Escalation on TRAP with wait `W` ms | TERM, then KILL after about `W` ms through the same pidfd; gone afterwards |
| F-14 | FR-07 | Kill TREE's parent | Children keep running (K-018) |
| F-15 | FR-07 | Kill a STOPPED TRAP | Preview warns about state T |
| F-16 | FR-08 | Renice THREADS to a higher value as a normal user | Every thread shows the new value (`ps -L`); report "N of N threads" |
| F-17 | FR-08 | Lower the nice value as a normal user | Refused with a CAP_SYS_NICE / RLIMIT_NICE explanation; value unchanged |
| F-18 | FR-09 | Summary | Memory matches `free`; load average and uptime match `/proc`; process count matches the list |
| F-19 | FR-10 | `--help` and exit codes | Every subcommand documented; 0/1/2/3 as in pgrep |
| F-20 | FR-10 | `lpm list \| head -1` | No panic, clean exit (SEC-13) |
| F-21 | FR-11 | TUI refresh and keys | New SLEEP appears and killed SLEEP disappears within one `REFRESH_INTERVAL`; every documented key works; kill shows the preview |
| F-22 | FR-11 | Selection during re-sort | Select a process, let BUSY change the order, press kill: the preview shows the **selected** process, not the row now at that position (SEC-01) |
| F-23 | FR-21 | GUI | Same values as the CLI; sort, filter, details, kill preview and confirmation, renice; with no display, a clear message and non-zero exit |
| F-24 | FR-12 | Every action type, from CLI, TUI and GUI | Exactly one JSON line each, same format; refusals logged; file mode 0600, directory 0700 |
| F-25 | FR-12 | Make the log unwritable | Warning shown; action still happens |
| F-26 | FR-12 | `lpm log` filters and GUI log view | Filters by time, action, result, trigger, PID, name |
| F-27 | FR-13 | Three SLEEPs and a `sleepy` | Preview lists exactly the three; all killed; `sleepy` survives |
| F-28 | FR-14 | Three BUSYs | Group "yes" shows count 3 and about three cores' CPU |
| F-29 | FR-15 | Rule `if name = yes cpu > T for D then renice N` with BUSY | No action before `D`; renice once after `D`; logged with trigger = rule; no second firing while still true |
| F-30 | FR-15 | Same rule, BUSY stopped before `D` | No action |
| F-31 | FR-15 | Rule with cooldown `C`; make the condition go false and true again | Fires again only after `C` has passed |
| F-32 | FR-15 | Malformed rules file; a file writable by others | Engine refuses to start; error with line number / ownership message |
| F-33 | FR-15 | Two `lpm watch` at once; also TUI and GUI open | Second watch exits with "already running as PID N"; every rule fires exactly once (count log lines) |
| F-34 | FR-15 | Kill the running `watch` with SIGKILL | Lock released; TUI/GUI show "NOT running"; a new watch can start |
| F-35 | FR-16 | Record BUSY | CSV rows and min/avg/max match a recalculation; target exiting mid-recording doesn't crash |
| F-36 | FR-17 | Details of a process in a cgroup with limits | Limits shown read-only, matching `/sys/fs/cgroup` files |
| F-37 | FR-19 | Export CSV and JSON from CLI and GUI | JSON parses; CSV parses; values equal the list output |

## Safety and race tests (Linux VM)

| ID | Covers | Steps | Expected |
|---|---|---|---|
| S-01 | PID reuse | Note SLEEP's PID; kill it outside LPM; lower `pid_max` (VM only, root) and spawn processes until that PID is reused; act on the old snapshot entry | Refused ("PID was reused"); the new process untouched |
| S-02 | Exit before send | Confirm prompt open; target exits meanwhile | "already exited", nothing sent |
| S-03 | Escalation after reuse | Start an escalation on TRAP, kill TRAP outside LPM, force PID reuse before the deadline | KILL is not delivered to the new process (pidfd returns ESRCH) |
| S-04 | No fallback | Run in an environment where pidfd is blocked (seccomp profile) | Signalling refused with a clear message; listing still works |
| S-05 | exec between preview and send | Target execs another program while the prompt is open | Preview shown again before sending |
| S-06 | Audit concurrency | `AUDIT_CONCURRENCY_TEST_WRITERS` LPM processes act at the same time | Every line parses; line count equals the number of actions |
| S-07 | Log symlink attack | Replace the log with a symlink to another file; run LPM | Refuses to write through the symlink; warns; acts |
| S-08 | Terminal injection | ESCNAME in list, TUI, GUI and `lpm log` | Escape sequence shown as replacement characters, terminal unaffected |
| S-09 | Vanishing processes | CHURN while listing many times and running TUI/GUI | No crash |
| S-10 | setuid install | Install a setuid copy (VM only) | Refuses to run |
| S-11 | Root warning | Run as root | Visible warning |

## Non-functional tests

| ID | NFR | Measurement | Pass criterion |
|---|---|---|---|
| N-01 | NFR-05 | LPM's CPU and memory with STRESS, compared with top/htop/ps on the same VM | ≤ `OVERHEAD_TARGET_CPU` / `OVERHEAD_TARGET_MEM` (set after the first measurement) |
| N-02 | NFR-07 | Time of `lpm list`, and from confirmation to signal | ≤ `LATENCY_TARGET` |
| N-03 | NFR-08 | STRESS running | Lists match `/proc`; refresh stays on schedule |
| N-04 | NFR-10 | TUI, GUI and watch run for `STABILITY_RUN_DURATION` with CHURN | No crash; memory not growing steadily |
| N-05 | NFR-11 | Quit TUI with q, Ctrl-C, and a forced panic | `stty -a` identical before and after |
| N-06 | NFR-13 | `NO_COLOR=1`, piped output | No colour codes; every colour has a text label |
| N-07 | NFR-01 | Kernel version check | Ubuntu VM ≥ 5.3 passes; pidfd unavailable → S-04 behaviour |
