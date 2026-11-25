# Rules for any AI agent working on this project

This is a university project (CSCE 3401, Linux Process Manager, written in Rust).
The project owner (the user) has to explain every line and every decision during
an oral exam. Everything below exists so that the owner always knows what changed
and why.

## 1. Nothing gets decided without the owner

- Every decision must be proposed to the owner and approved before anything is
  written. This covers features, function names, file names, crates, data
  structures, algorithms and wording in docs.
- If a task needs a decision that has not been approved yet, stop and ask.
  Do not pick a default and keep going.
- When you propose something, explain why it is needed, what the alternatives
  were, and why you prefer this one.
- Use a waterfall process. Finish and get approval for each phase before
  starting the next one:
  1. Survey and functional requirements (in `project.md`)
  2. List of every function, with why it is needed
  3. File structure (in `structure.md`)
  4. Implementation
  5. Testing and benchmarks
  6. Report, slides, video

### Numbers and constants (owner rule)

- Every number that affects behaviour, limits or tests (thresholds,
  intervals, timeouts, tolerances, counts such as "10%" or "1000 processes")
  must be approved by the owner before it is used anywhere.
- Each proposed number must state its basis: a measurement we made, or a
  cited default of a standard tool. A number without a basis must not be
  proposed.
- Every constant is recorded in `design/constants.md` with its value, basis,
  status, and whether the user can configure it. Make constants configurable
  where that makes sense.
- Until a constant is approved, write it as a named placeholder (for example
  `CPU_TOLERANCE`), never as an invented number.

## 2. File access rules

| File | What it holds | Who may change it |
|---|---|---|
| `project.md` | Business logic: survey findings, functional requirements, specs | **Owner only.** The agent may only edit it when the owner explicitly says to change `project.md`. |
| `structure.md` | The agreed structure of the whole code base (every file, every function, what it does) | Agent, only after the owner approves the change. Must be updated in the same change as any code that adds, removes, renames or moves a file or function. |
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
- Don't add a crate without the owner's approval.

When a simpler way and a more "idiomatic" way both work, pick the simpler one.
