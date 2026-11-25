# Constants register

Owner rule (CLAUDE.md §1, "Numbers and constants"): no number is used unless
the owner approved it, and each has a basis: a measurement we made, or a cited
standard-tool default. Until approved, documents and tests use the
placeholder **name**, never a number.

Status: PENDING (no value approved yet), APPROVED (with prompt ID), REJECTED.
Basis types: MEASURED (our benchmark, with REV/RES id), STANDARD (a cited
tool default), OWNER (owner's explicit choice).

| Name | Used by | Proposed value | Basis | Configurable? | Status |
|---|---|---|---|---|---|
| `REFRESH_INTERVAL` | FR-11 live view, FR-21 GUI, rule engine tick | **1.5 s** | STANDARD: top and htop default 1.5 s (T-032); btop 2 s, GNOME 3 s | yes | APPROVED (P-017) |
| `LIST_SAMPLE_INTERVAL` | FR-10 `lpm list` | **none**: `lpm list` shows the lifetime average CPU %, like `ps` | STANDARD: ps(1) (T-033) | no | APPROVED (P-019) |
| `ESCALATION_WAIT` | FR-07 graceful kill | **no default**: given by the user each time | STANDARD: util-linux `kill --timeout` (T-029, K-020) | always given by the user | APPROVED (P-010) |
| `ESCALATION_WAIT_UNIT` | FR-07 | milliseconds | STANDARD: util-linux `kill --timeout` (T-029) | — | APPROVED (P-012) |
| `RULE_COOLDOWN` | FR-15 retriggering | **none by default**: only if written in the rule (`cooldown 5m`) | no invented default (constants rule); edge-triggering already stops repeats | per rule | DECIDED by agent (P-031) |
| `STRESS_PROCESS_COUNT` | NFR scale test | — | to measure: typical process count on the test VM, then a multiple chosen by the owner | n/a (test) | PENDING |
| `CPU_TOLERANCE`, `MEM_TOLERANCE` | acceptance tests comparing LPM to `top`/`ps` | — | to measure: run-to-run variation of `top`/`ps` themselves on the test VM | n/a (test) | PENDING |
| `LATENCY_TARGET`, `OVERHEAD_TARGET_CPU`, `OVERHEAD_TARGET_MEM` | NFR latency, NFR-05 overhead | — | MEASURED first, then compared with top/htop/ps on the same VM | n/a | PENDING |
| `STABILITY_RUN_DURATION` | NFR stability test | — | owner | n/a (test) | PENDING |
| `RENICE_MAX_PASSES` | ADR-009 renice of every thread | **1** (one pass over the threads, no rescan) | STANDARD: KDE libksysguard does a single pass (T-021) | no | DECIDED by agent (P-031) |
| `AUDIT_CONCURRENCY_TEST_WRITERS` | test S-06 | — | owner | n/a (test) | PENDING |
| `AUDIT_LOG_MAX_SIZE` | ADR-010 | **none**: no rotation | no basis for a number (K-063) | no | DECIDED by agent (P-031) |
| `HISTORY_SAMPLE_INTERVAL` | FR-16 recording | `REFRESH_INTERVAL` (1.5 s), changeable with `--interval <ms>` | STANDARD: `top -d` | yes | DECIDED (agent, P-020) |
| `NICE_MIN`, `NICE_MAX` | FR-08, rules (`actions.rs`) | −20, 19 | STANDARD: kernel range (T-007) | no | DECIDED by agent (P-031) |
| `COMM_MAX_LENGTH` | rules, kill by name (`actions.rs`) | 15 | STANDARD: kernel `TASK_COMM_LEN` (T-014) | no | DECIDED by agent (P-031) |
| `PF_KTHREAD` | kernel-thread detection (K-011) | `0x00200000` | STANDARD: kernel `include/linux/sched.h`; htop uses this flag | no | APPROVED (P-018) |
| `EXIT_CODE_*` | CLI | 0, 1, 2, 3 | STANDARD: pgrep(1) | no | DECIDED (agent, P-025) |
| `AUDIT_FILE_MODE`, `STATE_DIR_MODE`, `RUNTIME_DIR_MODE` | audit log, lock (`audit.rs`) | 0600, 0700, 0700 | STANDARD: K-019, XDG spec (T-043) | no | DECIDED by agent (P-031) |
