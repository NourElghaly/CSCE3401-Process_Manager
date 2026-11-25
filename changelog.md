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
