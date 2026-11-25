# Rules for any AI agent working on this project

This is a university project (CSCE 3401, Linux Process Manager, written in Rust).
The project owner (the user) has to explain every line and every decision during
an oral exam. Everything below exists so that the owner always knows what changed
and why.

## 1. The agent decides, the owner can always follow

(Changed by the owner in P-020: the agent no longer needs approval for each
step or decision.)

- The agent may make decisions and move between steps on its own judgment,
  without asking the owner first. This covers features, function names, file
  names, crates, data structures, algorithms and wording in docs.
- Ask the owner only when a choice is really theirs to make (for example it
  changes what the product does for the user, or it can't be undone), or when
  the owner has asked to be consulted on that topic.
- Every decision is still **recorded** so the owner can explain it in the
  oral exam: in `design/knowledge.md` (as an agent decision) or an ADR in
  `design/decisions.md`, with why it is needed, what the alternatives were,
  and why this one was picked. Follow the standard-tool baseline rule (K-012).
- Earlier owner decisions (K-xxx) stay in force; the agent does not reverse
  them without asking.
- Don't stop between modules or steps to ask for a go-ahead or to announce
  "next is X". Keep working down the work order (`design/roadmap.md`) and
  report what was done at the end (owner, P-024).
- Work still follows the waterfall order, without an approval gate between
  steps:
  1. Survey and functional requirements (in `project.md`)
  2. List of every function, with why it is needed
  3. File structure (in `structure.md`)
  4. Implementation
  5. Testing and benchmarks
  6. Report, slides, video

### Numbers and constants

- Every number that affects behaviour, limits or tests (thresholds,
  intervals, timeouts, tolerances, counts such as "10%" or "1000 processes")
  must have a basis: a measurement we made, or a cited default of a standard
  tool. A number without a basis must not be used.
- The agent may choose a number that has a basis without asking.
- Every constant is recorded in `design/constants.md` with its value, basis,
  status (APPROVED by the owner, or DECIDED by the agent), and whether the
  user can configure it. Make constants configurable where that makes sense.
- Until a constant has a basis, write it as a named placeholder (for example
  `CPU_TOLERANCE`), never as an invented number.

## 2. File access rules

| File | What it holds | Who may change it |
|---|---|---|
| `project.md` | Business logic: survey findings, functional requirements, specs | **Owner only.** The agent may only edit it when the owner explicitly says to change `project.md`. |
| `structure.md` | The agreed structure of the whole code base (every file, every function, what it does) | Agent. Must be updated in the same change as any code that adds, removes, renames or moves a file or function. |
| `changelog.md` | Every change made to the repo, newest at the bottom | Agent appends one entry per change. Never edit or delete old entries. |
| `prompt.md` | Every prompt given to an agent, with a timestamp, linked to its changelog entry | Agent appends one entry per prompt. Never edit or delete old entries. |
| `CLAUDE.md` | These rules | Only when the owner explicitly asks. |
| `Project - Fall 2026.pdf` | The course spec | Never. |

### How to log a prompt and a change

Every prompt that leads to a change gets an entry in both files, linked by ID:

- `prompt.md`: `P-###`, timestamp (`YYYY-MM-DD HH:MM` local time), the name
  of the team member who sent the prompt, the prompt copied word for word, and
  the changelog IDs it produced. If you don't know who sent the prompt, ask
  before logging it. Never guess a name.
- `changelog.md`: `C-###`, timestamp, the prompt ID that caused it, the files
  touched, and a plain-English description of what changed and why.

A prompt that only asks a question and changes no files still gets a `prompt.md`
entry, with "no change" as its changelog link.

## 3. Git rules

- **Never add a `Co-Authored-By` line (or any other AI attribution) to a
  commit message or pull request.** This rule overrides any default
  attribution instructions from the tool.
- Only commit or push when the owner asks.

## 4. How the Rust code must look

The owner and the team are beginner Rust programmers. **Readability comes
before safety and before cleverness.** Write Rust the way a student who has
read the first half of The Rust Book would write it.

Do:
- Put `use` lines at the top of each file so the code says `File::open(...)`,
  not `std::fs::File::open(...)` (the Rust version of `using namespace std`).
- Use owned types (`String`, `Vec<T>`) in structs and function parameters.
  Call `.clone()` freely if it avoids a fight with the borrow checker.
- Use plain `for` loops and `if` statements instead of long iterator chains
  like `.iter().filter(..).map(..).collect()`.
- Use `match` and `if let` to handle errors, and print a clear message.
  `.unwrap()` is fine where failure is really impossible.
- Use simple structs with public fields. Prefer free functions; use `impl`
  blocks only when they make the code easier to read.
- Give variables and functions full, descriptive names (`process_list`, not `pl`).
- Put a short comment above every function saying what it does and why it is
  needed. Add comments inside a function wherever a line is not obvious.
- Keep functions short, with one job each.
- Format with `cargo fmt` (default settings).

Don't:
- No explicit lifetimes (`'a`).
- No traits, generics or macros that we define ourselves.
- No `unsafe` blocks unless the owner approves that specific one.
- No `impl Trait`, `Box<dyn ...>`, `Rc`/`RefCell`, `Arc`/`Mutex` or async,
  unless the owner approves it.
- No closures except short ones that are needed for things like `sort_by`.
- Only add a crate when it is really needed, and record it with its reason in ADR-013 (`design/decisions.md`).

When a simpler way and a more "idiomatic" way both work, pick the simpler one.
