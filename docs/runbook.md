# GymOs: Runbook

Commands for working on the Rust workspace day to day. These mirror what
`.github/workflows/ci.yml` runs — if a command passes here, the matching CI
job should pass too.

The workspace is the kernel (domain, engine and store crates) plus the
desktop shell, `gymos-desktop` in `apps/desktop/src-tauri`, whose React UI
lives in `apps/desktop` (`docs/design.md` DD-03). See "Run the app" below.

## Setup

```sh
# Installs the pinned toolchain from rust-toolchain.toml (rustfmt, clippy,
# wasm32-unknown-unknown) if it isn't already on this machine.
rustup toolchain install

# Test runner used in CI, not in stock cargo.
cargo install cargo-nextest --locked

# Supply-chain checks (advisories, licenses, bans) used in CI.
cargo install cargo-deny --locked
```

The UI needs Node and pnpm at the versions pinned in `apps/desktop`
(`.nvmrc` and `packageManager` in `package.json`):

```sh
# Node 26 (Active LTS). With nvm, from apps/desktop:
nvm install && nvm use

# pnpm. Node 26 no longer ships corepack, so install the pinned version.
npm install -g pnpm@12.23.0

# The UI's dependencies, exactly as locked.
pnpm --dir apps/desktop install --frozen-lockfile

# Chromium for the Playwright smoke test (once per machine).
pnpm --dir apps/desktop exec playwright install chromium
```

On Linux, Tauri also needs WebKitGTK and friends before `gymos-desktop`
compiles (`TAURI_LINUX_PACKAGES` in `.github/workflows/ci.yml`).

## Run the app

All from `apps/desktop`:

```sh
# Development: Vite with hot reload, plus the Tauri window. Uses its own
# data folder, so it never opens or migrates your real workouts.
pnpm app:dev

# The same on your REAL database. It is migrated if the schema changed.
pnpm tauri dev

# A debug build with the frontend embedded, as CI builds it on Windows and
# macOS. No installer: bundling, signing and notarization are deferred.
pnpm tauri build --debug --no-bundle
../../target/debug/gymos
```

`pnpm app:dev` keeps its data and logs under `io.github.alejandroad.gymos.dev`
instead of the folders below.

Where the app keeps things (identifier `io.github.alejandroad.gymos`, T-4;
never change it without a data-migration plan):

| What | macOS | Windows |
|---|---|---|
| Database (`gymos.db`) and pre-migration backups (`gymos.db.<UTC time>.bak`) | `~/Library/Application Support/io.github.alejandroad.gymos/` | `%APPDATA%\io.github.alejandroad.gymos\` |
| Logs (`GymOs.log`, rotated at 1 MiB, 5 kept) | `~/Library/Logs/io.github.alejandroad.gymos/` | `%LOCALAPPDATA%\io.github.alejandroad.gymos\logs\` |

A database the app can't open (a newer schema, a corrupt file) is left
untouched, and the app shows why instead of starting (T-8).

`cargo build`, `cargo test`, `cargo clippy` and the pre-commit hook don't
need the frontend built: dev-profile builds point the window at the Vite dev
server (`devUrl`) and embed nothing. Only `pnpm tauri build` embeds
`apps/desktop/dist`, and it runs `pnpm build` itself first.

### Restore a backup

Before an update changes the database's schema, GymOs copies the database to
`gymos.db.<UTC time>.bak` next to it. An older GymOs refuses the updated
database ("created by a newer version"), so going back to an older build also
means going back to that copy. Anything logged after the update is only in
the newer file, so keep it.

1. Quit GymOs.
2. In the database folder (table above), move `gymos.db`, `gymos.db-wal` and
   `gymos.db-shm` (the last two may not exist) to another folder. A leftover
   `-wal` file belongs to the old database and must not stay next to the
   restored one.
3. Copy the `.bak` file to `gymos.db`. Copy it rather than renaming it, so the
   backup is still there.
4. Start the GymOs version you want to use.

Backups are never deleted automatically, and they are on the same disk as the
database. For a copy somewhere else, save an archive (below). To copy the
database itself, quit GymOs and copy the whole folder: after a crash, the
newest workouts can still be in `gymos.db-wal`.

### Back up and restore with an archive

An archive is one file with everything you logged
([`docs/archive/README.md`](archive/README.md)). Unlike a `.bak` file, any later
version of GymOs can import it, on any computer.

**To back up:** open **Data**, choose **Save a copy of everything** and keep
the file on another disk. It is plain text: anyone who can open the file can
read your notes.

**To restore, or move to another computer:**

1. Start GymOs. If the old database is damaged, move it away first (steps 1
   and 2 above), so that GymOs starts with an empty one.
2. Open **Data**, choose **Open a file…** and check the preview.
3. Choose **Import**.

An import only adds what is missing. It never changes what is already there
and never brings back what you deleted. If something in the file differs from
what GymOs has, the whole file is refused: import it into an empty database
instead.

## Build

```sh
# Whole workspace.
cargo build --workspace

# One crate.
cargo build -p gymos-domain

# Fast type/borrow check without codegen — use this while iterating.
cargo check --workspace
```

## Test

```sh
# Everything (unit, integration, golden, property tests), as CI runs it.
cargo nextest run --workspace --all-features --locked

# Doctests — nextest does not run these, so CI checks them separately.
cargo test --workspace --all-features --locked --doc

# One crate.
cargo nextest run -p gymos-domain

# One test by name substring.
cargo nextest run -p gymos-domain progression::verdict

# Golden and property-based tests live in crates/gymos-domain/tests/
# (golden.rs, targets.rs, properties.rs, medals.rs) and run as part of the commands above.

# The records time budget (DD-18): ten years of training in a temporary
# database, timed in a release build. Not a CI gate: run it on your machine
# after changing a records rule or the history read. It prints the 95th
# percentile of each read and fails over 100 ms (board) or 20 ms (one card).
cargo test --release -p gymos-store --test records_budget -- --ignored --nocapture
```

## Lint and format

```sh
# Check formatting (CI mode: fails instead of rewriting).
cargo fmt --all --check

# Apply formatting.
cargo fmt --all

# Clippy with the same strictness as CI.
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Rustdoc, warnings as errors (catches broken doc links and missing_docs).
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked

# Open the generated docs in a browser.
cargo doc --workspace --no-deps --all-features --open
```

## Portability check (wasm32)

The domain, the engine and the archive format must stay free of OS, filesystem and clock assumptions
("phone last", `docs/design.md` §1). CI compiles them for `wasm32-unknown-unknown`
as proof:

```sh
cargo check -p gymos-domain -p gymos-engine -p gymos-archive --target wasm32-unknown-unknown --locked
```

## UI checks

All from `apps/desktop`, as the `ui` CI job runs them:

```sh
pnpm lint          # ESLint (strict, type-checked; `any` and dangerouslySetInnerHTML banned)
pnpm typecheck     # tsc, strict + noUncheckedIndexedAccess + exactOptionalPropertyTypes
pnpm test          # Vitest + React Testing Library, IPC mocked
pnpm e2e           # Playwright in Chromium, IPC mocked: smoke tests and the 11-action workout
pnpm audit --prod  # known vulnerabilities in what ships
```

## TypeScript bindings

`apps/desktop/src/bindings.ts` is generated from the Rust DTOs and commands
(DD-05) and committed. After changing a DTO, an error code or a command,
regenerate it:

```sh
cargo test -p gymos-desktop --test bindings -- --ignored export_bindings
```

`cargo test` fails while the committed file is stale, and the `type-drift`
CI job regenerates it and fails on any diff. A new command must also be
added to `apps/desktop/src-tauri/src/command_names.rs` (the app manifest)
and granted in `capabilities/default.json`; tests check all three agree.

## Supply chain

```sh
# Advisories, license policy and banned crates (deny.toml).
cargo deny check

# Just one category, e.g. while triaging a new advisory.
cargo deny check advisories
```

## Everything, before opening a PR

```sh
cargo fmt --all --check \
  && cargo clippy --workspace --all-targets --all-features --locked -- -D warnings \
  && cargo nextest run --workspace --all-features --locked \
  && cargo test --workspace --all-features --locked --doc \
  && cargo deny check \
  && (cd apps/desktop && pnpm lint && pnpm typecheck && pnpm test && pnpm e2e && pnpm audit --prod)
```

## Dependencies

```sh
# Add a dependency to one crate (version lives in [workspace.dependencies]
# per the root Cargo.toml convention — add it there first, then reference
# it with `name.workspace = true` in the crate's Cargo.toml).
cargo add <crate> -p gymos-domain

# Update the lockfile within existing version constraints.
cargo update

# Check for outdated dependencies (requires cargo-outdated).
cargo outdated --workspace
```

## Commit messages

CI enforces Conventional Commits on PRs (`type(scope)?: subject`, lowercase
type, no space before the colon): `feat`, `fix`, `docs`, `style`, `refactor`,
`perf`, `test`, `build`, `ci`, `chore`, `revert`.
