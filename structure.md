# Code base structure

**Status: not agreed yet.**

This file will list every file in the code base, every function in each file,
and what each one does. It gets filled in during phase 3 of the waterfall
(see `CLAUDE.md`), after the functional requirements in `project.md` and the
function list are approved.

## Current repository files (no code yet)

| File | Purpose |
|---|---|
| `CLAUDE.md` | Rules for AI agents working on the project |
| `project.md` | Survey findings and functional requirements (owner-controlled) |
| `structure.md` | This file |
| `changelog.md` | Log of every change |
| `prompt.md` | Log of every prompt given to an agent |
| `README.md` | Project title |
| `Project - Fall 2026.pdf` | Course specification |
| `.gitignore` | Files git ignores |

## Agent system and design state (not application code)

| Path | Purpose |
|---|---|
| `.claude/agents/master.md` | Master orchestrator agent (main session) |
| `.claude/agents/architect.md`, `researcher.md`, `requirements-analyst.md`, `design-critic.md`, `security-auditor.md`, `feasibility-analyst.md`, `knowledge-curator.md` | Read-only design specialists |
| `.claude/profiles/design-research.json` | Strict read-only session profile (only the logs are writable) |
| `.claude/profiles/design-edit.json` | Design-document editing profile (`design/*.md` and the logs) |
| `.claude/hooks/design-guard.sh` | Blocks every write outside the profile's allowlist, and all shell commands |
| `.claude/hooks/session-context.sh` | Gives agents the current time, the profile and the phase on each prompt |
| `design/STATUS.md` | Current phase, authorized scope, approvals, milestones, blockers |
| `design/decisions.md` | Architecture decision records (ADRs) |
| `design/architecture.md` | Architecture proposal and approved architecture |
| `design/research.md` | Research findings with VERIFIED/SECONDARY/ASSUMPTION labels |
| `design/risks.md` | Risk register |
| `design/reviews.md` | Design reviews and the evaluation framework |
| `design/questions.md` | Open questions for the owner |
| `design/knowledge.md` | Knowledge base: owner decisions, verified facts, hypotheses, lessons |
| `design/roadmap.md` | Phase roadmap |
| `design/constants.md` | Register of every numeric constant: value, basis, approval status (owner rule) |
| `design/test-spec.md` | Test specification: fixtures, unit, functional, safety and non-functional tests |
