# Design reviews

Each `REVIEW DESIGN` (or other substantial review) gets an entry. At most
three review rounds per question unless the owner authorizes more.

## Evaluation framework

| Criterion | Weight |
|---|---|
| Technical correctness | 20% |
| Requirements coverage | 20% |
| Implementation feasibility | 20% |
| Architectural coherence | 15% |
| Security and robustness | 15% |
| Simplicity and maintainability | 10% |

- Every deduction and recommendation needs specific evidence.
- Critical issues are listed **above** the score. A high score never overrides
  an unresolved critical issue.
- Feasibility and simplicity are judged for beginner Rust programmers who must
  explain every line.

## Review template

```
## REV-### — <what was reviewed> — <date>

- Reviewers: (specialists used)
- Round: 1 | 2 | 3
- Inputs: (ADR IDs, architecture.md sections)

### Critical issues (unresolved = blocks approval)
### Scores
| Criterion | Score /10 | Weighted | Evidence |
### Major / minor issues
### Disagreements between reviewers and how they were resolved
### Lessons (for knowledge.md): incorrect assumptions, missed requirements,
### repeated mistakes, patterns that worked, useful knowledge, ineffective procedures
### Outcome / recommendation to owner
```

## Reviews

None yet.
