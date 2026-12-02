# Project status

Only the owner can change the phase. Agents record what the owner authorized
and never authorize themselves.

**Current phase:** DESIGN, moving on without approval gates (owner Moaz Mohamed, P-020, 2026-11-25: "you do not need to approve each step")
**Set by:** owner (Nour Elghaly), prompt P-005, 2026-11-25; gates removed by owner (Moaz Mohamed), P-020
**Last owner-authorized phase (used by RESUME):** DESIGN; the agent may continue through the waterfall steps on its own judgment (CLAUDE.md §1, K-038)
**Current waterfall step:** Step 4 (implementation) done for both Person A (P-025) and Person B (P-031). 66 unit tests pass on macOS and Linux; both parts were checked against real processes in a Linux container (C-026, C-027). Next: step 5, testing and benchmarks on the Linux VM (`design/test-spec.md`), then step 6 (report, slides, video).

## Authorized scope

- Everything in the waterfall, in order, on the agent's own judgment
  (CLAUDE.md §1 as changed in P-020). Every decision is recorded with reasons.
- Appending to `prompt.md` and `changelog.md`.

## Not authorized

- Editing `project.md` or `CLAUDE.md` unless the owner explicitly asks.
- Reversing an earlier owner decision (K-xxx) without asking.
- Installing software on the owner's machine without asking.
- Commits and pushes unless the owner asks.

## Outstanding owner approvals

| Item | Where | Notes |
|---|---|---|
| 19 of 21 functional requirements and all 6 NFRs | `project.md` §9 | FR-11 and FR-21 already agreed |
| Open questions (see `design/questions.md`, status OPEN), including Q-024 to Q-038 from the architecture round | `design/questions.md` | |
| ADR-001 to ADR-013 | `design/decisions.md` | all PROPOSED |
| Constants (all PENDING except the escalation wait and its unit) | `design/constants.md` | |
| Remaining PROPOSED requirements: FR-18, NFR-01 to NFR-05 | `project.md` §9 | |

## Completed milestones

| Date | Milestone | Ref |
|---|---|---|
| 2026-11-25 | Governance files created (CLAUDE.md, logs, structure.md) | C-001 |
| 2026-11-25 | Survey first draft and proposed requirements in project.md | C-001 |
| 2026-11-25 | GUI requirement FR-21 added to project.md | C-003 |
| 2026-11-25 | FR-11 (live terminal view) kept by owner | P-004 |
| 2026-11-25 | Multi-agent design system installed; phase set to DESIGN | C-004 |
| 2026-11-25 | Requirements round 1: survey verified (RES-001), feasibility (RES-002), requirements analysis (RES-003) | C-006 |
| 2026-11-25 | Owner decisions Q-009 to Q-023 (lessons 1–4) | C-007 to C-013 |
| 2026-11-25 | Survey corrected against primary sources | C-013, C-014 |
| 2026-11-25 | Requirements rewritten with status column; architecture proposal, ADR-001 to ADR-013, test specification | C-015 |
| 2026-11-25 | Two-person work split approved; Q-003, Q-025 and REFRESH_INTERVAL decided | C-016 |
| 2026-11-25 | Person A merged (PR #1) and verified on Linux | C-026 |
| 2026-11-25 | Person B written (actions, audit, rules, rule engine, engine lock, paths, cli_action, gui; TUI kill/renice wired) and verified on Linux as a normal user | C-027 |

## Unresolved blockers

| ID | Blocker | Needs |
|---|---|---|
| ~~B-1~~ | RESOLVED (P-006): the owner chose the full waterfall, so requirements come first and architecture follows their approval. | — |
| B-2 | No Linux environment with a desktop yet. The tool reads `/proc`, and the GUI must be shown. | Owner: choose a Linux VM or machine (Q-006). |
