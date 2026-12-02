# Changelog

Each entry: ID, timestamp, the prompt that caused it (see `prompt.md`), files
touched, and what changed and why. Newest entry at the bottom. Old entries are
never edited.

---

## C-001 — 2026-11-25 00:15 EET

- **Prompt:** P-001
- **Files created:** `CLAUDE.md`, `project.md`, `structure.md`, `changelog.md`, `prompt.md`
- **What and why:**
  - `CLAUDE.md`: writes down the owner's rules for agents (every decision
    needs approval, waterfall process, who may edit which file, no AI
    co-author lines in commits, beginner-readable Rust style).
  - `project.md`: first draft of the Phase I survey findings and a
    **proposed** list of functional requirements. Nothing in it is approved yet.
  - `structure.md`: placeholder. It lists the current repo files only, since the
    code structure has not been agreed yet.
  - `changelog.md` and `prompt.md`: start the change and prompt logs.

---

## C-002 — 2026-11-25 00:26 EET

- **Prompt:** P-002
- **Files changed:** `CLAUDE.md`, `prompt.md`
- **What and why:**
  - The owner asked for the name of the person who sent each prompt to be
    recorded, so each team member's prompts can be traced to them.
  - `CLAUDE.md`: the prompt-logging rule now requires a "By:" name on every
    entry, and tells the agent to ask instead of guessing when the sender is
    unknown.
  - `prompt.md`: added "By: Nour Elghaly" to P-001 (the owner asked for names
    on every prompt, including existing ones) and updated the header text.

---

## C-003 — 2026-11-25 08:31 EET

- **Prompt:** P-003
- **Files changed:** `project.md` (the owner explicitly asked for these changes)
- **What and why:**
  - Removed every mention of the deadline (the cover-page line and the
    deadline bullet in section 8). The owner does not want the timeline to
    shape the requirements.
  - Added **FR-21 GUI** (marked PROPOSED like the others) and removed "GUI"
    from the Won't list. The owner wants a GUI.
  - Section 8 platform note: testing now needs a Linux machine or a Linux VM
    *with a desktop*, because the GUI has to be shown somewhere. The
    "container" option was dropped because containers have no desktop.
  - Opportunity statement (section 7) and summary (section 10) now say CLI,
    live terminal view and GUI.

---

## C-004 — 2026-11-25 08:54 EET

- **Prompt:** P-005
- **Files created:**
  - `.claude/agents/`: `master.md`, `architect.md`, `researcher.md`,
    `requirements-analyst.md`, `design-critic.md`, `security-auditor.md`,
    `feasibility-analyst.md`, `knowledge-curator.md`
  - `.claude/profiles/`: `design-research.json`, `design-edit.json`
  - `.claude/hooks/`: `design-guard.sh`, `session-context.sh`
  - `design/`: `STATUS.md`, `architecture.md`, `requirements.md`,
    `decisions.md`, `research.md`, `risks.md`, `reviews.md`, `questions.md`,
    `knowledge.md`, `roadmap.md`
- **Files changed:** `structure.md` (added the new non-code files to the inventory)
- **Not changed:** `project.md`, `CLAUDE.md`, `~/.claude/settings.json`. No
  existing configuration was modified, so no backup was needed.
- **What and why:**
  - The owner asked for a master-controlled multi-agent design system. The
    `master` agent is the single point of contact. It can only spawn the 7
    named specialists (`Agent(...)` allowlist), has no shell and no MCP tools,
    and can only write files the active profile allows.
  - All 7 specialists are read-only: Read/Grep/Glob, and web search/fetch
    where research needs it. They have no Bash, Edit, Write, Agent or MCP.
  - Two launch profiles enforce the DESIGN-phase boundaries mechanically:
    native deny rules, a PreToolUse guard hook (allowlist, fails closed), no
    Bash, no nested subagents, at most 3 concurrent subagents, and bypass
    mode disabled. The research profile can only write the logs. The edit
    profile can also write `design/*.md`.
  - The `design/` documents were seeded only with what earlier prompts
    established (P-001 to P-004). No new research or design was done.
  - Phase set to DESIGN, as the owner instructed.
- **Validation (2026-11-25):**
  - Guard hook unit tests: 20/20 passed (blocks src, Cargo.toml, project.md,
    CLAUDE.md, structure.md, .claude/, Bash, `..` paths, design subfolders,
    non-.md files, outside paths, missing path, unknown mode; allows
    design/*.md in edit only, and the logs in both).
  - Live: the master delegated to `researcher` successfully. Spawning
    `general-purpose` failed with "Agent type 'general-purpose' not found".
  - Live: the master refused to attempt forbidden writes (behavioural layer).
  - Live: a probe agent told to attempt writes was blocked by deny rules in both
    profiles (src/main.rs, Cargo.toml, project.md, .claude/settings.local.json;
    design/_probe.md in research). Bash was absent. design/_probe.md was
    allowed in edit (the test file was deleted afterwards).
  - Live: in the edit profile, the guard hook blocked notes.txt,
    design/sub/x.md and lib/helper.py, which no deny rule covers.
  - Test prompts were not logged in prompt.md because they were
    installer-generated tests, not owner prompts.

---

## C-005 — 2026-11-25 09:05 EET

- **Prompt:** P-006
- **Files changed:** `design/STATUS.md`, `design/knowledge.md`, `design/roadmap.md`,
  `design/questions.md`, `design/risks.md`, `structure.md`, all 8 files in
  `.claude/agents/` (owner asked for these changes)
- **File deleted:** `design/requirements.md`
- **What and why:**
  - Removed every deadline/timeline mention from the design documents and agent
    instructions: the STATUS.md deadline line, knowledge entries K-004 and L-002,
    the roadmap's "no dates" note, the feasibility analyst's "Deadlines" section
    (now "Effort": relative S/M/L), and the "do not invent deadlines" lines in the
    master and specialists. Mentions inside `prompt.md` and `changelog.md`
    stay, because those logs are verbatim and append-only.
  - The owner says requirements are a subsection of `project.md`, so
    `design/requirements.md` was deleted. The master and requirements-analyst
    now point at `project.md` section 9. Owner agreements so far (FR-11, FR-21)
    are recorded in STATUS.md.
  - The owner chose the full waterfall: Q-001 answered, blocker B-1 resolved,
    risk R-005 closed, and STATUS.md now shows waterfall step 1 (requirements
    gathering) as the current step.

---

## C-006 — 2026-11-25 09:16 EET

- **Prompt:** P-006 (continuation: results of the requirements-gathering round started by P-006)
- **Files changed:** `design/research.md`, `design/knowledge.md`, `design/questions.md`,
  `design/risks.md`, `design/STATUS.md`
- **What and why:**
  - Three read-only specialists (requirements analyst, researcher, feasibility
    analyst) finished round 1 of requirements gathering. Their findings were
    checked against each other and recorded so they persist across sessions.
  - `research.md`: RES-001 (survey verification: about 15 corrections, gaps
    G1 and G4 overstated), RES-002 (feasibility and dependency evidence),
    RES-003 (requirements analysis: missing, ambiguous, contradictory, mis-traced).
  - `knowledge.md`: verified facts T-005 to T-019, T-004 updated (still a
    hypothesis), lessons L-002 (verify survey claims) and L-003 (a time-based
    ranking slipped into project.md).
  - `questions.md`: owner decisions Q-009 to Q-021.
  - `risks.md`: R-007 to R-010.
  - `project.md` was **not** changed. All proposed corrections wait for the owner.

---

## C-007 — 2026-11-25 09:33 EET

- **Prompt:** P-008
- **Files changed:** `design/questions.md`, `design/knowledge.md`,
  `.claude/agents/researcher.md`, `.claude/agents/master.md` (owner directed
  how the research agent should work)
- **What and why:**
  - Owner decisions recorded: Q-012 → CPU % in both conventions with a switch
    (K-009); Q-016 → renice every thread (K-010); Q-017 → kernel threads
    hidden by default with an option to show them (K-011).
  - The owner said recommendations must follow what standard process managers
    do. New rule K-012 (standard-tool baseline): every decision first shows
    the default behaviour of top/htop/ps/kill/renice/GNOME System Monitor etc.;
    recommendations match it, and differences are labelled DEVIATION and
    justified by a survey gap. Added to the researcher's and master's
    instructions. Lesson L-004 records the cause: the briefs never asked for
    a baseline.
  - The researcher was asked to establish the standard-tool baseline for all
    remaining decisions (Q-009 to Q-021), and to check whether today's three
    decisions match standard behaviour.

---

## C-008 — 2026-11-25 09:45 EET

- **Prompt:** P-008 (continuation: standard-tool baseline research requested in P-008)
- **Files changed:** `design/knowledge.md`, `design/research.md`, `design/questions.md`
- **What and why:**
  - The researcher established the standard-tool baseline (rule K-012) from
    the source code and man pages of top, htop, btop, ps, kill, pkill,
    killall, renice, GNOME System Monitor and KDE System Monitor.
  - Recorded as RES-004 and verified facts T-020 to T-028.
  - Check of the owner's lesson-1 decisions: Q-012 matches standard; Q-017
    matches htop, GNOME and KDE; Q-016 (renice every thread) is a deviation
    from most tools but matches KDE.
  - New question Q-022: the default CPU % convention per interface.

---

## C-009 — 2026-11-25 10:42 EET

- **Prompt:** P-009
- **Files changed:** `design/questions.md`, `design/knowledge.md`, `design/research.md`
- **What and why:**
  - Owner decisions recorded (K-013 to K-019): CPU % per core by default
    (Q-022); every interface asks before killing, CLI has --yes, rules never
    kill (Q-013); no protected list, LPM only refuses to kill itself (Q-014);
    optional escalation, only the selected process is killed (Q-015); audit
    log in ~/.local/state/lpm/, refusals included, warn and still act if it
    can't be written (Q-020).
  - The owner asked for the standard wait time. The researcher's results are
    recorded as RES-005 and T-029 to T-031. The default wait is still open
    for the owner.

---

## C-010 — 2026-11-25 10:47 EET

- **Prompt:** P-010
- **Files changed:** `design/questions.md`, `design/knowledge.md`
- **What and why:** owner chose option A for the escalation wait. There is no
  default; the user gives the wait each time, exactly like util-linux
  `kill --timeout` (K-020). Q-015 is now fully answered.

---

## C-011 — 2026-11-25 11:08 EET

- **Prompt:** P-011
- **Files changed:** `CLAUDE.md` (owner asked for a general rule), `design/questions.md`,
  `design/knowledge.md`, `structure.md`
- **File created:** `design/constants.md` (constants register required by the new rule)
- **What and why:**
  - New owner rule in CLAUDE.md §1 "Numbers and constants": no number is used
    without owner approval and a basis (our measurement or a cited standard
    default). Constants are configurable where sensible and live in the
    register `design/constants.md`. Unapproved numbers appear only as
    named placeholders.
  - Decisions recorded (K-021 to K-026): Q-010 interface matrix (option C as
    modified) and the shared-backend rule; Q-011 job control and scheduling
    surveyed, not implemented, per the course spec; Q-018 all eight quality
    NFRs; Q-019 a1/b1/c2/d3 with the pidfd requirements.
  - New question Q-023: milliseconds or seconds for the escalation wait.
  - Architecture, ADRs, requirements (project.md §9, which the owner asked to
    update) and test specification will follow after specialist review. That
    work will be logged as C-012.

---

## C-012 — 2026-11-25 11:11 EET

- **Prompt:** P-012
- **Files changed:** `design/questions.md`, `design/constants.md`, `design/knowledge.md`
- **What and why:** owner chose milliseconds for the escalation wait, exactly
  like `kill --timeout` (Q-023 answered, K-027, constant
  `ESCALATION_WAIT_UNIT` approved). Note: P-011's follow-up architecture work
  will be logged as C-013, not C-012 as P-011's entry says.

---

## C-013 — 2026-11-25 11:21 EET

- **Prompt:** P-013 (Q-009 and Q-021 approved; the owner's approval authorizes the project.md edits)
- **Files changed:** `project.md` §1–7 and §11, `design/questions.md`
- **What and why:** survey corrections from RES-001 and RES-004 to RES-006, so the graded survey is accurate:
  - §1: added process states t, X (and when I appeared). Nice rule now says
    CAP_SYS_NICE / RLIMIT_NICE, irreversibility, per-thread, autogroup.
    Signal numbers vary by architecture. Kernel shields PID 1. CPU %
    explained both ways (top/htop sampling vs ps lifetime average) and both
    conventions (per core vs whole machine) with each tool's default.
  - §2: top (Enter targets first task, renice main thread only), htop (F7
    root-only, s/l keys, no confirmation, kernel threads hidden), btop (now
    kills and renices, asks first), atop (accounting needs root,  key),
    glances (threshold shell actions, export). Added util-linux , coreutils , pidwait, , the 15-character
     limit, , renice main-thread behaviour, systemd-cgtop
    , strace (Yama, setuid) replacing an unverifiable claim, and the GNOME
    and KDE facts. Removed the unverified KSysGuard client/server and Mission
    Center "Windows 11" claims.
  - §4: added btop renice, monit and systemd-oomd rules, glances actions,
    scriptable tools, and a row for action logging.
  - §5: corrected "no common tool offers both" (top -b, glances,
    systemd-cgtop do).
  - §6: TASK_KILLABLE nuance; safeguards corrected ( is util-linux;
    escalation tools; confirmation facts; kernel shields PID 1; pidfd versions).
  - §7: G1, G2 and G4 reworded to what is still true. The opportunity
    statement no longer promises protected processes (K-016) and mentions pidfd.
  - §11: added primary sources.
  - Note: G2 was also reworded (not listed in Q-009) because §5's correction
    made its old wording false.

---

## C-014 — 2026-11-25 11:21 EET

- **Prompt:** P-013 (correction of C-013; no new owner prompt)
- **Files changed:** `changelog.md` only (this entry)
- **Correction:** C-013 above is incomplete. Its text was garbled because it
  was written with an unquoted shell heredoc, so command names inside
  backticks were dropped. The full, correct description of C-013 is:
  - §2 additions: util-linux `kill --timeout`, coreutils `timeout`, pidwait,
    `pgrep -P` and `pgrep -r`, the 15-character `comm` limit, `killall -i`,
    renice main-thread behaviour, `systemd-cgtop -b`, strace facts (Yama,
    setuid) replacing an unverifiable claim, GNOME and KDE facts. Removed the
    unverified KSysGuard client/server and Mission Center "Windows 11" claims.
  - §4: btop renice, monit and systemd-oomd rules, glances actions,
    scriptable tools, and a row for action logging.
  - §5: corrected "no common tool offers both" (`top -b`, glances and
    systemd-cgtop do).
  - §6: TASK_KILLABLE nuance; safeguards corrected (`kill -r` is util-linux;
    escalation tools; confirmation facts; kernel shields PID 1; pidfd versions).
  - §7: G1, G2 and G4 reworded to what is still true; the opportunity
    statement no longer promises protected processes (K-016) and mentions
    pidfd. G2 was reworded too (not listed in Q-009) because the §5
    correction made its old wording false.
  - §11: primary sources added.
- **Incident:** the same unquoted heredoc made the shell try to run the
  backticked command names (`kill --timeout`, `killall -i`, `kill -r`,
  `pgrep`, `timeout`, `comm`) on the owner's Mac. Every one failed with
  missing or invalid arguments, so no process was signalled and no file was
  changed by them. Log text is now always written with quoted heredocs.

---

## C-015 — 2026-11-25 11:26 EET

- **Prompt:** P-011 (the architecture, requirements, ADR and test-spec work it asked for), together with P-013 (Q-021 housekeeping in §9)
- **Files changed:** `project.md` §8 and §9 (owner authorized: P-011 "update the requirements", P-013 approved Q-021), `design/architecture.md`, `design/decisions.md`, `design/risks.md`, `design/knowledge.md`, `design/constants.md`, `design/questions.md`, `design/STATUS.md`, `structure.md`
- **File created:** `design/test-spec.md`
- **What and why:**
  - Three read-only specialists ran: architect (design), security auditor
    (pidfd flow, races, edge cases, kernel compatibility, dependencies),
    researcher (API checks, standard refresh intervals, file-locking facts).
    Their findings were cross-checked; the one disagreement (who runs the
    rules, E1 vs E2) is put to the owner as Q-024, not decided.
  - `project.md` §8–9: NFR-06 moved to Constraints; constants and
    standard-baseline rules added to Constraints; "Could" no longer mentions
    time; Status column added. Requirements updated to the owner's decisions:
    FR-06/07 now require pidfd with no fallback (FR-20 merged), no protected
    list, preview + confirmation + `--yes`, optional escalation in ms with no
    default; FR-08 renices every thread; FR-12 JSON Lines log, viewable in CLI
    and GUI; FR-15 rule semantics; FR-17 read-only; FR-19 CSV and JSON in CLI
    and GUI; Won't list (job control, scheduling, changing cgroups, protected
    list); NFR-01 kernel 5.3+; new NFR-07 to NFR-14. FR-18 and NFR-01 to
    NFR-05 stay PROPOSED.
  - `architecture.md`: full proposal: modules, process model, signal flow
    with the pidfd proof, renice flow, rule language and semantics, rule-engine
    ownership options, audit log, export, errors, dependencies, coverage.
  - `decisions.md`: ADR-001 to ADR-013, all PROPOSED.
  - `test-spec.md`: fixtures, unit tests that run on macOS, functional, safety
    and race tests, and non-functional tests, all numbers as placeholders.
  - `risks.md`: R-004 and R-008 updated; R-011 to R-025 added.
  - `knowledge.md`: T-019 and T-024 struck through and refined by T-046 and
    T-047; new facts T-044 to T-050.
  - `constants.md`: new placeholders (renice passes, audit test writers, log
    size, history interval, nice range, comm length, exit codes, file modes).
  - `questions.md`: Q-024 to Q-038.
  - No implementation, no code, no dependencies installed.

---

## C-016 — 2026-11-25 14:18 EET

- **Prompt:** P-017 (approves the split proposed in P-016)
- **Files changed:** `design/roadmap.md`, `design/questions.md`, `design/constants.md`, `design/knowledge.md`, `design/decisions.md`, `design/STATUS.md`
- **What and why:**
  - `roadmap.md`: new "Work split" section. Person A (Moaz Mohamed) owns
    viewing and data: FR-01–05, 09, 11, 14, 16, 17, 19 and modules
    `proc_reader`, `users`, `sampler`, `process_view`, `export`, `history`,
    `session`, `tui`. Person B owns actions and safety: FR-06, 07, 08, 12, 13,
    15, 21 and modules `actions`, `audit`, `rules`, `rule_engine`,
    `engine_lock`, `paths`, `gui`. `model` and the CLI dispatcher are written
    together first. Lists the four hand-over points and how each is unblocked.
  - `questions.md`: Q-003 answered (own `/proc` code), Q-025 answered
    (ratatui + crossterm); Q-007 notes Person A's name.
  - `constants.md`: `REFRESH_INTERVAL` approved at 1.5 s, configurable
    (basis: top and htop default, T-032).
  - `knowledge.md`: K-028 to K-031 record these owner decisions.
  - `decisions.md`: ADR-013 TUI row marked approved.
  - `STATUS.md`: milestone added; implementation is still NOT authorized.
  - No code written. The phase is still DESIGN.

---

## C-017 — 2026-11-25 14:19 EET

- **Prompt:** P-018
- **Files changed:** `design/architecture.md`, `design/constants.md`, `design/knowledge.md`
- **What and why:**
  - `architecture.md`: new §11 "Function list (waterfall step 2)" with the
    approved function lists for `proc_reader` and `users` (Person A's first
    deliverable, which Person B's `actions` depends on).
  - `constants.md`: `PF_KTHREAD` = `0x00200000` approved (basis: kernel
    `sched.h`, used by htop).
  - `knowledge.md`: K-032 (kernel-thread detection by flag), K-033 (lists
    approved).
  - No code written.

---

## C-018 — 2026-11-25 14:21 EET

- **Prompt:** P-019
- **Files changed:** `design/architecture.md`, `design/constants.md`, `design/knowledge.md`
- **What and why:**
  - `architecture.md` §11.3 and §11.4: approved function lists for
    `sampler` and `process_view`.
  - `constants.md`: `LIST_SAMPLE_INTERVAL` approved as "none" (lifetime
    average, like `ps`).
  - `knowledge.md`: K-034 (tree sibling order follows the sort, like htop),
    K-035 (filter before building the tree), K-036 (lifetime CPU % in
    `lpm list`; lists approved).
  - No code written.

---

## C-019 — 2026-11-25 14:25 EET

- **Prompt:** P-020
- **Files changed:** `CLAUDE.md` (owner asked explicitly), `design/STATUS.md`, `design/knowledge.md`, `design/decisions.md`, `design/architecture.md`
- **What and why:**
  - `CLAUDE.md` §1 rewritten at the owner's request: the agent decides and
    moves between waterfall steps without asking; every decision is still
    recorded with reasons; constants still need a basis (status APPROVED or
    DECIDED); earlier owner decisions stay. §2: `structure.md` no longer
    needs owner approval. §4: crates are recorded in ADR-013 instead of
    approved. `unsafe` and the advanced-feature list still need the owner.
  - `STATUS.md`: scope updated to match.
  - `knowledge.md`: K-037 (rustix `param` for clock ticks), K-038 (the
    new decision rule).
  - `decisions.md` ADR-013 and `architecture.md` §9: rustix gains `param`.
  - `architecture.md` §11.3: `compute_lifetime_cpu_percent` added.

---

## C-020 — 2026-11-25 14:25 EET

- **Prompt:** P-020
- **Files changed:** `design/architecture.md`, `structure.md`, `design/knowledge.md`, `design/constants.md`, `design/questions.md`
- **What and why:**
  - `architecture.md` §11.5–11.11: function lists for the rest of
    Person A's modules (`format`, `export`, `history`, `session`,
    `tui`, `cli_view`) and the hand-over contract with Person B.
    Waterfall step 2 is done for Person A.
  - `structure.md`: every source file with its owner and functions, and
    the shared `model.rs` structs. Waterfall step 3 is done for Person A.
  - `knowledge.md`: new "Agent decisions" table, K-039 to K-043 (CSV
    formula injection documented only, htop keys in the TUI, help with no
    arguments, unit factors are definitions, export to standard output).
  - `constants.md`: `HISTORY_SAMPLE_INTERVAL` decided (default
    `REFRESH_INTERVAL`, `--interval` like `top -d`).
  - `questions.md`: Q-008, Q-033, Q-034, Q-035 answered.
  - No code written yet.

---

## C-021 — 2026-11-25 14:42 EET

- **Prompt:** P-021, P-022
- **Files changed:** `Cargo.toml` (new), `Cargo.lock` (new, generated), `src/main.rs` (new), `src/model.rs` (new), `.gitignore`, `structure.md`, `design/knowledge.md`
- **What and why:**
  - Rust 1.100 installed with rustup (outside the repo). The winget
    installer failed, so rustup-init was run directly. The GNU toolchain is
    set for this folder because the Visual Studio linker is missing (K-044).
  - `Cargo.toml`: package `lpm`, edition 2024 (K-045), one crate so far:
    serde with derive (already chosen in K-026 / ADR-013), needed for
    `#[derive(Serialize)]` on `ProcessInfo` (JSON export, FR-19).
  - `src/model.rs`: the shared structs and enums from `structure.md`,
    each with a comment. Person B reviews it and adds their structs.
  - `src/main.rs`: declares `mod model` and a placeholder `main` so the
    package builds. The dispatcher comes later.
  - `.gitignore`: ignore `/target` (build output).
  - `cargo build` succeeds; the only warnings are "never constructed"
    for structs that later modules will use. `cargo fmt --check` passes.

---

## C-022 — 2026-11-25 14:45 EET

- **Prompt:** P-023
- **Files changed:** `src/proc_reader.rs` (new), `src/main.rs`, `structure.md`, `design/architecture.md`, `design/knowledge.md`
- **What and why:**
  - `src/proc_reader.rs`: every function of the approved list
    (architecture §11.1) plus `read_process_details`, which builds
    `ProcessDetails` for FR-05. Parse functions take text, so they are
    tested without Linux. 13 unit tests cover U-01 (stat: normal line, name
    with spaces and brackets, negative nice, bad text returns an error),
    U-02 (status keys, missing keys are None), U-03 (invalid UTF-8), plus
    kernel-thread flag, cmdline, /proc/stat, meminfo, loadavg, uptime and
    cgroup parsing. `cargo test`: 13 passed.
  - Stat numbers are parsed by three plain helpers (`parse_i32_field`,
    `parse_u32_field`, `parse_u64_field`) instead of one generic function,
    because CLAUDE.md §4 forbids our own generics.
  - `src/main.rs`: `mod proc_reader;`.
  - `structure.md`: proc_reader's structs, constants and extra functions;
    fixtures folder removed (K-047).
  - `architecture.md` §11.1: `read_process_details` added.
  - `knowledge.md`: K-046 (who fills which ProcessInfo fields), K-047
    (test input inside the tests).

---

## C-023 — 2026-11-25 14:51 EET

- **Prompt:** P-024
- **Files changed:** `CLAUDE.md` (owner asked), `Cargo.toml`, `Cargo.lock`, `src/users.rs` (new), `src/sampler.rs` (new), `src/process_view.rs` (new), `src/main.rs`, `structure.md`, `design/architecture.md`, `design/knowledge.md`
- **What and why:**
  - `CLAUDE.md` §1: the agent must not stop between modules or steps to ask
    for a go-ahead or announce "next is X"; it keeps working down the work
    order and reports at the end.
  - `src/users.rs`: `/etc/passwd` parser, UID → name (3 tests).
  - `src/sampler.rs`: snapshots, CPU % per core and whole machine, system
    CPU %, memory %, lifetime CPU % like ps (6 tests, U-05).
  - `src/process_view.rs`: sort, filter, tree, children, group totals; done
    in the same go because it is next in the work order (7 tests, U-06).
  - `Cargo.toml`: rustix added, Linux only (K-049).
  - `cargo test` on Windows: 29 passed. `cargo check --target
    x86_64-unknown-linux-gnu`: passes.
  - `architecture.md` §11.2/11.3: `load_user_table` and
    `apply_lifetime_cpu_percent` added, `forget_exited_processes` dropped
    (K-050), `current_time_ms` moved from `history` to `sampler`.
  - `knowledge.md`: K-048 to K-051.

---

## C-024 — 2026-11-25 15:08 EET

- **Prompt:** P-025
- **Files changed:** `src/format.rs`, `src/export.rs`, `src/history.rs`, `src/session.rs`, `src/tui.rs`, `src/cli_view.rs` (all new), `src/main.rs` (rewritten), `src/model.rs`, `Cargo.toml`, `Cargo.lock`, `structure.md`, `design/architecture.md`, `design/knowledge.md`, `design/constants.md`, `design/STATUS.md`
- **What and why:** the rest of Person A's modules, so all of Person A's
  code (FR-01–05, 09, 10 viewing commands, 11, 14, 16, 17, 19) now exists.
  - `format.rs`: printable names, sizes, percentages, CPU convention,
    uptime, state names (U-04).
  - `export.rs`: CSV by hand (RFC 4180, U-09) and JSON with serde_json.
  - `history.rs`: `lpm record` and `lpm history` (min/avg/max).
  - `session.rs`: the shared TUI/GUI tick; selection by identity (SEC-01).
  - `tui.rs`: `lpm top` with ratatui; htop keys; search, filter, tree,
    sort, kernel threads, CPU mode, details popup. Kill/renice keys show a
    message until Person B's actions module exists (K-057).
  - `cli_view.rs`: `list`, `tree`, `info`, `summary`, `groups`,
    `export`, `record`, `history`, `top`, with `--help`, input checks
    (U-12) and pgrep exit codes.
  - `main.rs`: the dispatcher, help, setuid refusal (NFR-12).
  - `model.rs`: exit-code constants (K-052).
  - `Cargo.toml`: serde_json and ratatui 0.29 added (both already chosen
    in K-026 / K-030).
  - Two numbers without a basis were removed during the work: a fixed
    PageUp/PageDown step (now one screen, like htop) and a 20-message
    limit (now only the newest message is kept, K-054).
  - `structure.md`: the exact list of files, structs and functions as built.
  - `knowledge.md`: K-052 to K-057. `constants.md`: `EXIT_CODE_*`
    decided. `STATUS.md`: Person A's step 4 done.
  - Checks: `cargo test` 45 passed; `cargo check --target
    x86_64-unknown-linux-gnu` passes; `cargo fmt --check` passes; on
    Windows `lpm`, `lpm info abc`, `lpm export`, `lpm kill 5` and
    `lpm history` give the expected output and exit codes. Not yet run on
    Linux (no VM, blocker B-2).

---

## C-025 — 2026-11-25 15:10 EET

- **Prompt:** P-026
- **Files changed:** `prompt.md`, `changelog.md` (this entry); git only otherwise
- **What and why:** all work from P-016 to P-025 committed on a new branch
  `person-a-viewing` and pushed to `origin`, for a pull request into
  `main`. No AI attribution in the commit or PR (CLAUDE.md §3). The `gh`
  CLI isn't installed, so the PR is opened from the GitHub link.

---

## C-026 — 2026-11-25 15:23 EET

- **Prompts:** P-027 to P-030 (Nour's session)
- **Files changed:** `prompt.md`, `changelog.md` only (after the pull)
- **What and why:**
  - In parallel with Moaz's session, Nour's session had written a second,
    independent implementation of Person A (uncommitted). Moaz's version
    (PR #1, commits 4e045ea and 531918e) was already merged on GitHub, so the
    local duplicate was set aside with `git stash push -u` (stash@{0},
    recoverable, not committed, not pushed). The repository was then
    fast-forwarded to origin/main.
  - The stash also holds that session's local log entries (P-017 to P-019,
    C-016 and C-017 local numbering, which collided with GitHub's). The
    prompts are re-logged above as P-027 to P-029.
  - One finding from the duplicate is worth keeping: on a machine that has
    been suspended, `/proc/stat` CPU counters lag behind uptime, so lifetime
    CPU must use uptime × ticks-per-second − start time. Moaz's version
    already does this.
- **Verification of the merged Person A code (first run on Linux, closes the
  "not yet run on Linux" note in STATUS for Person A):**
  - macOS: `cargo build` OK (3 "never used" warnings for functions kept for
    Person B); `cargo test` 45/45 passed.
  - Linux container (Debian, arm64): 45/45 passed, plus real-process checks.
    - `yes` showed 99.8% against `ps` 99.7%.
    - Memory matched `free`.
    - A zombie showed state Z; the name `a) b (c` was parsed correctly.
    - Tree, groups, CSV/JSON export, and record/history (live CPU 98.9–100.9%) all worked.
    - A closed pipe gave exit 0; 10 lists during process churn didn't crash.
    - `lpm top` drew its table in a pseudo-terminal and ran until stopped.

---

## C-027 — 2026-11-25 15:56 EET

- **Prompt:** P-031 (Nour's session)
- **What:** Person B's part of the work split (FR-06, FR-07, FR-08, FR-12,
  FR-13, FR-15, FR-21; NFR-01, NFR-04, NFR-12).
- **Files created:** `src/actions.rs`, `src/audit.rs`, `src/rules.rs`,
  `src/rule_engine.rs`, `src/engine_lock.rs`, `src/paths.rs`,
  `src/cli_action.rs`, `src/gui.rs`
- **Files changed:**
  - `src/main.rs`: new modules, and the dispatcher now calls Person B's commands.
  - `src/session.rs` (hand-over contract §11.11): new fields
    `interface_name`, `pending_escalations` and `engine_status`. `run_tick`
    now checks escalations and the engine status. The struct is no longer
    `Clone`, because a pidfd can't be copied.
  - `src/tui.rs`: the kill and renice keys open preview popups; `q` with
    escalations still waiting asks twice. `TuiState` is no longer `Clone`.
  - `Cargo.toml`: added eframe 0.35 (glow renderer).
  - `structure.md`, `design/architecture.md` (§12), `design/knowledge.md`
    (K-058 to K-074), `design/questions.md`, `design/constants.md`,
    `design/STATUS.md`.
- **Decisions made by the agent** (K-058 to K-074; reasons recorded there):
  - Q-024 E1: only `lpm watch` runs rules, guarded by a flock.
  - Q-002 egui/eframe 0.35 with the glow renderer, with its closure
    exceptions listed in K-059.
  - Renice asks for confirmation (Q-027).
  - Cancellations are logged, but command lines are not (Q-028).
  - Quitting with escalations still waiting asks first (Q-029).
  - UTC times, relative `--since`, no log rotation (Q-030).
  - No automatic SIGCONT; LPM refuses every action on itself (Q-031).
  - Renice is refused too when pidfd is unavailable (Q-032).
  - GUI export is a path field (Q-036); a warning appears for PID 1 (Q-037);
    no cargo audit for now (Q-038).
  - Rule matchers and reload (Q-026); signal names only; kill by name is
    all-or-nothing; CLI syntax; TUI keys.
  - `RENICE_MAX_PASSES` = 1, the KDE baseline.
- **Bug found by the Linux test and fixed:** `lpm rules | head -1` crashed
  ("failed printing to stdout: Broken pipe"). Every print in `cli_action.rs`
  now goes through `say()`, which ignores a closed pipe (SEC-13). Re-checked
  on Linux: no panics, exit 0. Also, "exited within the wait" after
  `--escalate` is now printed as a normal message, not an error.
- **Verification:**
  - macOS: build with no new warnings; `cargo test` 66/66 (45 Person A + 21 Person B).
  - Linux container (Debian arm64, running as a normal user "alice"): 66/66, plus:
    - F-07: SIGTERM delivered.
    - F-13: a SIGTERM-ignoring process got SIGKILL after 1521 ms (wait 1500).
    - F-12: no SIGKILL when the process exits first.
    - F-06: a root process gave permission_denied and was untouched.
    - F-09: a thread ID was refused.
    - A missing PID was refused.
    - No terminal and no `--yes`: nothing was sent.
    - F-27: kill by name hit exactly the 3 `sleep` processes; `sleepy` survived.
    - F-16: all 5 threads reniced to 10.
    - F-17: lowering nice was refused (CAP_SYS_NICE); 25 was out of range.
    - F-24: log folder `drwx------`, file `-rw-------`.
    - S-06: 20 concurrent writers gave 20 intact lines, 0 damaged.
    - S-07: a symlink at the log path was refused; the action still happened and the target file was untouched.
    - FR-15: the rule reniced `yes` to 5 and warned; a second `lpm watch` exited with "already running"; after `kill -9` the status showed "not running"; a rules file writable by others was refused.
    - TUI: `k` then `n` was logged as cancelled (interface "tui"); `k` then `y` killed the process.
    - GUI: with no display, a clear message and exit 3. Under Xvfb (software OpenGL) the window ran for 8 s until stopped, with no crash.
  - Not tested here: the GUI's look and clicks (needs a desktop VM), kernels older than 5.3, and forced PID reuse (S-01, S-03).

---

## C-028 — 2026-11-25 16:13 EET

- **Prompt:** P-032 (Nour's session)
- **What:** Person B's work (C-027) and its log entries are committed on the
  branch `person-b-actions`, pushed to GitHub, and opened as a pull request
  into `main`, the same way Person A arrived (PR #1). Per CLAUDE.md §3 the
  commit and the pull request carry no AI co-author or attribution line.
  The pull request is not merged; the owner merges it.
