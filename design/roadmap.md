# Roadmap

| Step | Waterfall step (CLAUDE.md) | Mode(s) | Exit criterion | Status |
|---|---|---|---|---|
| 1 | Survey and functional requirements | RESEARCH, REVIEW | Owner approves the requirements in project.md | IN PROGRESS (FR-11 and FR-21 agreed) |
| 2 | List of every function, with why | DESIGN, REVIEW | Owner approves the function list | NOT STARTED |
| 3 | File structure (`structure.md`) | DESIGN, REVIEW | Owner approves structure.md | NOT STARTED |
| 4 | Implementation | PLANNING → IMPLEMENTATION | Owner issues AUTHORIZE IMPLEMENTATION and launches an implementation profile | NOT AUTHORIZED |
| 5 | Testing and benchmarks | VERIFICATION | Owner authorization | NOT AUTHORIZED |
| 6 | Report, slides, video | — | Owner authorization | NOT STARTED |

Architecture (`architecture.md`, ADRs) is developed during steps 1–3 and
feeds the function list and file structure.

## Implementation roadmap

Written only after the owner issues `PLAN IMPLEMENTATION`. That command
authorizes this plan, not code.

## Work split (approved P-017)

| | Person A: viewing and data (Moaz Mohamed) | Person B: actions and safety |
|---|---|---|
| FRs | FR-01, 02, 03, 04, 05, 09, 14, 16, 17, 19, FR-11 (TUI) | FR-06, 07, 08, 12, 13, 15, FR-21 (GUI) |
| Modules | `proc_reader`, `users`, `sampler`, `process_view`, `export`, `history`, `session`, `tui` | `actions`, `audit`, `rules`, `rule_engine`, `engine_lock`, `paths`, `gui` |
| CLI subcommands | `list`, `tree`, `info`, `summary`, `groups`, `export`, `record`, `history`, `top` | `kill`, `renice`, `log`, `rules check`, `watch`, `gui` |
| NFRs | NFR-03, NFR-11, NFR-14, `lpm list` part of NFR-05/07 | NFR-01, NFR-04, NFR-12, signal-latency part of NFR-07 |

Shared and written together first: `model` (structs) and the `cli`
dispatcher. After that, `model` changes only when both agree. NFR-08, 09, 10
and 13 apply to each person's own code. FR-18 is unassigned while PROPOSED.

Hand-over points and how each is unblocked:
1. `model` is written together before anything else.
2. B's actions need A's `/proc/<pid>/stat` and `/proc/<pid>/task` parsers, so
   A writes those first; B starts with `audit` and the rules parser.
3. A's TUI calls B's `actions` through agreed signatures; stubs until B delivers.
4. B's GUI and rule engine take a `Snapshot` as input, so B tests them with
   hand-built fixture snapshots until A's sampler is ready.

Order of work. A: stat/status parsers, users, sampler, process_view, CLI view
commands, export/history, session, TUI. B: audit, rules parser, actions, kill
by name, rule_engine + engine_lock, GUI.
