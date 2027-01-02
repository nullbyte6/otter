# AGENTS.md — Otter Development Instructions

## Project rules
These instructions apply to the entire Otter repository and to all tasks performed by any coding agent.

Otter is a terminal emulator for Windows written entirely in Rust, with a GPL v3 license. It is designed to be integrated into Koi, a local desktop assistant, so its terminal core must be a library that does not depend on Otter's interface.

### 1. Code style
- Write code that is easy to read and understand. Prefer the straightforward solution over the clever one.
- Use descriptive names. Avoid cryptic abbreviations.
- Keep functions short, with one clear responsibility each.
- Use standard `rustfmt` formatting. No custom `rustfmt` settings, no `#[rustfmt::skip]`, and no manual alignment or unusual layouts.
- Follow the standard Rust naming conventions.
- Write everything in Rust. Do not add C or C++ sources.
- Keep `unsafe` blocks as small as possible and behind safe functions.

### 2. Explicit types
- ALWAYS write the type of every variable: `let count: usize = 0;`, not `let count = 0;`.
- This includes `let` and `let mut` bindings, constants, statics, and closure parameters.
- Where Rust syntax does not allow an annotation (`for`, `if let`, `while let` and `match` patterns), leave it out. Do not restructure code only to add one.

### 3. Comments
- NEVER write inline comments, neither at the end of a line nor between statements.
- Comments go ONLY in these places:
  - **File headers**, using `//!`.
  - **Type headers** (structs, enums, traits), using `///`.
  - **Methods and functions**, using `///` above the signature.
- NO comments anywhere else, including inside function bodies and between fields or variants.
- Always write comments in technical English.
- Comments must accurately describe the code they document and must be updated when that code changes.

### 4. Do not create tests
- NEVER create test files or directories, including `tests/`, `benches/`, or temporary test programs.
- NEVER add `#[cfg(test)]` modules, `#[test]` functions, test fixtures, or testing dependencies.
- Do not create temporary programs or scripts inside the repository to verify changes.

If verification is necessary, use existing tools or inline commands without creating files. Existing tests may be run when appropriate.

### 5. Do not modify .gitignore
- NEVER edit, rewrite, replace, delete, or regenerate `.gitignore`.
- NEVER add exceptions or negation rules to force ignored files into Git.
- NEVER use `git add -f` to bypass `.gitignore`.
- Respect all existing ignored paths and patterns.

These restrictions apply even if modifying `.gitignore` appears necessary to complete a task. Ask the user instead.

### 6. Keep repository changes minimal
- Modify only the files directly required by the user's request.
- Do not create additional documentation, examples, configuration files, or helper scripts unless explicitly requested.
- Do not introduce unrelated refactoring or dependency changes.
- Do not delete existing files or directories without explicit authorization.
- Preserve the existing architecture, naming conventions, and project structure.
- Do not replace working implementations with entirely new systems unless explicitly requested.

### 7. Git commits are required
After completing a task, create **2 to 4 meaningful Git commits**, provided the changes can be divided into that many logically independent units. Otherwise, create one coherent commit.

- Group commits by functionality or implementation stage.
- Every commit must build. Do not split tightly coupled changes if an intermediate commit would be broken.
- Write concise, descriptive commit messages in English, preferably `Add description`, `Update description`, or `Fix description`:
  - `Add` for new features, components, files, or functionality.
  - `Update` for improvements or optimizations.
  - `Fix` for bug fixes or refactoring.
- Do not create empty commits or artificial changes.
- Do not amend, squash, reset, or rewrite existing commits unless explicitly requested.
- After the commits of a task, always push them and update the binary of the latest release, as described below.

### Publishing after the commits
1. Build with `cargo build --release`, from the committed code.
2. Push the current branch: `git push origin main`.
3. Replace the binary of the latest release: `gh release upload <tag> target/release/otter.exe --clobber`, where `<tag>` comes from `gh release view --json tagName`.
4. Check that the digest of `gh release view --json assets` matches the SHA-256 of the built executable.

Do not create a new release unless explicitly requested, nor any tag other than the monthly release tags below. If a step fails, report it instead of forcing it.

#### Release tags
Every commit must be contained in the release tag of its month: `vyy.MM`, from the commit date (`v27.01` for January 2027, `v26.12` for December 2026). A tag names a single commit, so each monthly tag points to the last commit of its month on `main`.

- After every push to `main`, move or create, **on the remote**, the tag of each month that received commits. This is part of the push and needs no further permission.
- Use `gh api` on `repos/nullbyte6/otter/git/refs`: `PATCH refs/tags/vyy.MM` with `force=true` to move a tag, `POST refs` to create it.
- Then run `git fetch origin --tags --force` and check with `git ls-remote --tags origin` that the remote tags are correct.
- This rule does not permit creating, editing, or deleting GitHub releases.

Before committing, inspect the working tree and stage only files belonging to the current task. Preserve all pre-existing user changes. If a file contains unrelated user changes that cannot be safely separated, do not commit them and explain the conflict. If a Git operation fails, report it instead of forcing the commit.

**Add important commits to `CHANGELOG.md` under the current day's version. Create the file or the section if it does not exist.**

### 8. Verification and reporting
- Verify Rust changes with `cargo fmt --check`, `cargo clippy --release`, and `cargo build --release`.
- ALWAYS pass `--release` to Cargo commands that compile. Do not generate `target/debug`.
- Do not repeat a check that already passed if the relevant code has not changed.
- Do not run benchmarks or stress tests unless the task requires them.
- If a verification cannot be performed, say so.

In the final response:
- Briefly summarize the changes made.
- State which files were modified.
- Report the verification actually performed and its results.
- List the commits created, with their abbreviated hashes and messages.
- State whether the push and the release upload succeeded.
- Mention any unresolved issues or limitations.

Keep the final response concise.

**These rules are mandatory. Do not interpret a request to implement, fix, or test functionality as permission to violate them. Only an explicit user instruction overriding a specific rule permits an exception.**
