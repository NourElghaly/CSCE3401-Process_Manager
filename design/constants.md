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
| `REFRESH_INTERVAL` | FR-11 live view, FR-21 GUI, rule engine tick | candidate 1.5 s | STANDARD: top and htop default 1.5 s (T-032); btop 2 s, GNOME 3 s | yes (proposed) | PENDING (owner) |
| `LIST_SAMPLE_INTERVAL` | FR-10 `lpm list`: time between the two CPU readings | candidates: none (lifetime average like `ps`), or a priming wait like `top -b -n 1` (100–200 ms by version) | STANDARD: ps(1), procps top.c (T-033) | to decide | PENDING (owner) |
| `ESCALATION_WAIT` | FR-07 graceful kill | **no default**: given by the user each time | STANDARD: util-linux `kill --timeout` (T-029, K-020) | always given by the user | APPROVED (P-010) |
| `ESCALATION_WAIT_UNIT` | FR-07 | milliseconds | STANDARD: util-linux `kill --timeout` (T-029) | — | APPROVED (P-012) |
| `RULE_COOLDOWN` | FR-15 retriggering | none unless written in the rule (proposal) | design choice to avoid an invented default | per rule | PENDING |
| `STRESS_PROCESS_COUNT` | NFR scale test | — | to measure: typical process count on the test VM, then a multiple chosen by the owner | n/a (test) | PENDING |
| `CPU_TOLERANCE`, `MEM_TOLERANCE` | acceptance tests comparing LPM to `top`/`ps` | — | to measure: run-to-run variation of `top`/`ps` themselves on the test VM | n/a (test) | PENDING |
| `LATENCY_TARGET`, `OVERHEAD_TARGET_CPU`, `OVERHEAD_TARGET_MEM` | NFR latency, NFR-05 overhead | — | MEASURED first, then compared with top/htop/ps on the same VM | n/a | PENDING |
| `STABILITY_RUN_DURATION` | NFR stability test | — | owner | n/a (test) | PENDING |
| `RENICE_MAX_PASSES` | ADR-009: how many times to rescan for threads created during a renice | — | STANDARD baseline: KDE does a single pass (T-021) | no | PENDING |
| `AUDIT_CONCURRENCY_TEST_WRITERS` | test S-06 | — | owner | n/a (test) | PENDING |
| `AUDIT_LOG_MAX_SIZE` | ADR-010, only if rotation is wanted (Q-030) | none proposed | — | — | PENDING |
| `HISTORY_SAMPLE_INTERVAL` | FR-16 recording | — | user-given each time (like `kill --timeout`) or `REFRESH_INTERVAL` | — | PENDING |
| `NICE_MIN`, `NICE_MAX` | FR-08, rules | −20, 19 | STANDARD: kernel range (T-007) | no | PENDING (definitional) |
| `COMM_MAX_LENGTH` | rules, kill by name | 15 | STANDARD: kernel `TASK_COMM_LEN` (T-014) | no | PENDING (definitional) |
| `EXIT_CODE_*` | CLI | 0, 1, 2, 3 | STANDARD: pgrep(1) | no | PENDING |
| `AUDIT_FILE_MODE`, `STATE_DIR_MODE`, `RUNTIME_DIR_MODE` | audit log, lock | 0600, 0700, 0700 | STANDARD: K-019, XDG spec (T-043) | no | PENDING |
