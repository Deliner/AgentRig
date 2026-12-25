---
name: handle-error
description: Handle a swallowed error or a cause that map_err drops, or record why it is safe to ignore with an exception.
---

# Handle the error, or record why it is safe to ignore

A Python except clause whose body is only `pass` swallows the error silently:
the failure it catches leaves no trace and the program continues as if nothing
went wrong. A Rust `read_dir` chain collapsed by `.flatten()`,
`.filter_map(Result::ok)`, `.filter_map(|e| e.ok())` or `.map_while(Result::ok)`
drops every entry that failed to read, so an unreadable directory silently
reads as empty. Any `.filter_map` or `.flat_map` that keeps only the `Ok`
values, such as `.filter_map(|text| text.parse().ok())`, drops every failed
item the same way: the result is just shorter. A `.ok().flatten()` turns a
`Result<Option<T>, E>` into `Option<T>`, so a failed parse reads as an absent
value. A thread's `.join()` followed by `.unwrap_or_default()`, `.unwrap_or(..)`,
`.unwrap_or_else(..)` or `.ok()` turns the thread's panic into a fallback value,
such as an empty part of the result. A Rust `Err(_)` arm that answers `Ok(false)` or `Ok(true)` in a
function returning `Result<bool, …>` turns a failed check into a verdict. A
returned `Ok(status.success())` in such a function, with the status from
`.status()?` or `.output()?.status` and no `.code()` read, turns a failed
command into the answer no: `git merge-base --is-ancestor` exits 1 for no and
128 for an error, and `.success()` is false for both.
A file read whose every error becomes `None`, a default or an empty text tells
the caller that the file is absent when the disk failed or access was denied.
Decide what the handler owes its caller instead of discarding the error.

1. Read the guarded operation and establish which error it catches and what
   state it leaves behind: a half-written file, an open resource, a retry the
   caller still expects, a listing the caller will go on to read, or a yes/no
   answer the caller will act on.
2. Prefer handling the error. Recover, retry, clean up, log it, or re-raise a
   clearer error so the failure stays visible. Narrow a broad `except` to the
   one exception that is genuinely expected. In Rust, iterate with
   `for entry in read_dir(..)? { let entry = entry?; … }` or collect the
   entries into `Result<Vec<_>, _>`. When a failed item is a normal event of
   the traversal, write it as a `for` loop with a `match` whose `Err(error)`
   arm states why skipping is safe, and propagate the error from a check with
   `?` or `Err(error) => Err(error.into())` instead of answering a verdict.
   Propagate the error of a `Result<Option<T>, E>` with `?` before taking the
   option. Let a joined thread's panic continue with
   `match handle.join() { Ok(value) => value, Err(panic) => resume_unwind(panic) }`
   or turn it into an error with `.map_err(..)?`.
   When an absent file is an ordinary case, answer only that error and pass the
   others on:

   ```rust
   match fs::read_to_string(path) {
       Ok(text) => Ok(Some(text)),
       Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
       Err(error) => Err(error),
   }
   ```

   For a command whose exit code is the answer, compare `status.code()` with
   the codes the command documents as answers, such as `Some(0 | 1)`, refuse
   every other code with an error, then answer; or call an owner that already
   does, such as the repository's VCS owner.
3. When the error is genuinely safe to ignore, record why as a decision with
   edit-decisions and put its exception, `# DECISION: DNNN RULE` in Python or
   `// DECISION: DNNN RULE` in Rust, RULE being the rule ID the finding names,
   alone on the line directly above the `except` line in Python, or above the
   chain, the arm or the return in Rust. List it in the decision as
   `[exception RULE](FILE)`; the user approves a new exception through
   propose-protected-change.
4. Keep one reason per handler: distinct swallowing handlers that rely on the
   same recorded reason each carry that exception on their own line above.
5. Rerun the reported lint check and the affected behavior checks.

Only an exact exception `DECISION: DNNN RULE` naming this rule, `silent-error`
by default, justifies the swallow; a bare `DECISION:` or `INVARIANT:`
reference lifts nothing. Do not silence the finding with a bare comment, a
broadened `except`, or by widening the rule.

## Clippy profile

The rig's Clippy profile denies `clippy::map_err_ignore` in the library,
binaries and examples of the configured Cargo manifest; tests are outside the
profile. Clippy reports a `map_err` whose closure ignores its argument with
`_`, such as `.map_err(|_| Error::Parse)`, which replaces the cause of the
failure with a fixed value; the lint check reports each message as an error
naming this skill. Carry the original error into the new one, as a variant
that holds it, `.map_err(Error::Parse)`, or as a field of it,
`.map_err(|source| Error::Parse { line, source })`. Naming the ignored
argument `_error` only to pass drops the cause all the same; do not do it.
When the original error carries nothing the caller can use, record the
reasoning as a decision with edit-decisions and put
`#[expect(clippy::map_err_ignore)]` on the smallest item that holds the call,
with its exception `// DECISION: DNNN allow-justification` alone on the line
directly above the attribute. List it in the decision as
`[exception allow-justification](FILE)`; the user approves a new exception
through propose-protected-change, as justify-allow describes. Do not weaken
the profile merely to pass.

## Rule binding

The measurement flags every Python except clause whose body is only `pass`,
every Rust `read_dir` call chain collapsed by `.flatten()` or `.map_while(ok)`,
every Rust `.filter_map(ok)` or `.flat_map(ok)` on any chain, where `ok` is
`Result::ok` or a one-parameter closure whose body is only a `.ok()` call,
except `Result::ok` and `|x| x.ok()` on a `.lines()` call, which Clippy's
default `lines_filter_map_ok` reports, every Rust `.ok().flatten()`, every Rust
`.join()` without arguments directly followed by `.ok()`,
`.unwrap_or_default()`, `.unwrap_or(..)` or `.unwrap_or_else(..)`, every Rust
`match`/`if let` arm `Err(_)`/`Err(..)` whose body is `Ok(true)`, `Ok(false)` or
a `return` of one inside a function declared to return `Result<bool, …>`, and
every `Ok(<status>.success())` such a function returns as its tail or with
`return` when the status comes from `.status()?`, `.output()?.status` or a `let`
binding of them and the body reads no `.code()`. It also flags `fs::read`,
`fs::read_to_string`, `fs::open`, `File::open`, an `OpenOptions` chain that
opens for reading, and `read_to_string` and `read_to_end` on a file handle of
the same function when the error becomes an ordinary answer: through `.ok()`, a
fallback, also one that reads another file, `.is_ok()`, `.is_ok_and(…)` or `.is_err()` unless it
is the whole condition of an `if`, negated or not, whose failed side ends in an
error, an iterator over the result, such as `.into_iter()`, `for` or `flat_map`
with a closure, or an `if let`, `while let`, `let else` or `match`, also by reference or on `.err()`,
that neither reads the error nor fails; an error only logged, on a condition or
always, before the answer `None` or `Ok(None)` is lost as well, unless its text
is first bound to a name. A log in `.inspect_err(…)` or `.map_err(…)` never keeps
the error: the chain after it drops it, whatever it answers. A `.map_err(…)`
closure that stores the error by an assignment or by `push`, `push_back`, `extend`,
`insert`, `send` or `replace` keeps it, and so does such a call in a condition
before the answer; any other function called in `.map_err(…)` does not, so report
the error there through `.inspect_err(…)`. Elsewhere an error passed to any other
function, `drop(error)` too, counts as read. A branch fails only
when every way from it, through the code after it too, ends in an `Err(…)`, also inside a call or
`Some(…)`, a macro such as `bail!` or `panic!`, `ExitCode::FAILURE` or a program exit other than `exit(0)`;
a failure first bound to a name is not recognized, and a loop is not followed past its end. A fallback that
is itself an `Err(…)` keeps the error. A guarded arm passes the other errors on
only when each part its guard joins by `&&` excludes a cause, such as
`error.kind() != ErrorKind::NotFound`, and its body reads the error or fails; an
`if let Err(error)` joined with conditions is judged the same way. A named result
counts as kept when any later use keeps its error, unless its first use is an
`if` on `.is_err()` that on some way leaves the function with an ordinary answer; an earlier
exit through `if let`, `let else` or `match` on that name is not seen. A read
written inside a macro call, such as `matches!`, called with explicit type
arguments, assigned to a declared name, given as the value of an `if`,
`match` or plain block, matched as a part of a tuple, flattened after `.map(…)` or called by a name that is renamed, imported with `*` or taken from a module in another file is not seen. An `.ok()` that `.context(..)?` or `.ok_or(..)?` turns back
into an error, or whose `is_some()` is all that an `assert!` or `ensure!` demands, is not flagged, nor is an `.ok()?` on the parsing of text already read. Rust
test code is out of scope. An exception naming this rule on the line directly
above the reported line lifts the finding. Rerun the reported lint check and
relevant behavior checks. Do not weaken the rule or its selectors merely to
pass. Apply complexity-discipline; stop when the finding is resolved and the
error is either handled or lifted by an approved exception.
