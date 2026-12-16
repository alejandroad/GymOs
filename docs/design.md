# GymOs: Design Decisions (Rust + Tauri)

**Status:** Accepted · **Date:** 2026-11-03 · **Updated:** 2026-12-14 (better workouts, PROMPT-7: DD-17 added; DD-06, DD-07, DD-13 and DD-15 amended) · 2026-12-04 (corrections and runs, PROMPT-5: DD-02, DD-04 schemas v2 and v3, DD-06, DD-07, DD-14 and DD-15 amended) · 2026-11-25 (the desktop shell, PROMPT-4: DD-02, DD-05, DD-06, DD-07 and DD-11 implemented; DD-03 list queries; open question 1 resolved) · 2026-11-19 (DD-04 implemented: the SQLite store; DD-15 replays return the original outcome) · 2026-11-16 (DD-13 implemented; DD-15 added and implemented; DD-03 port shapes; open questions 2 and 4 resolved) · **Owner:** Alejandro
**Supersedes:** the stack, platform and workflow parts of `docs/HANDOFF.md` v1.5 (D6, D11, D15, D23, rules 13 and 15, the E0 tickets) and ADR 0001 (local Node server with `node:sqlite`).
**Unchanged:** the product. The principles (§1.2), the core loop (§1.3) and the product spec (§3), now in [`docs/product.md`](product.md), still define what GymOs does. This document defines how it is built.

> Each section below becomes its own ADR in `docs/adr/`. This file is the single summary; the ADRs carry the alternatives and consequences in full.

---

## 1. Goals and constraints

- **Target:** a desktop application for **Windows and macOS** first. **Phone logging ships last**, after desktop is out and functional. It stays on the roadmap.
- **Local-first:** data lives on the device. No account, no network needed for any feature.
- **Portfolio and growth:** the project should expand the owner's skills beyond the TypeScript he writes at work, and be explainable in an interview.
- **Engineering principles:** single responsibility, dependency inversion, small reviewable commits, OWASP-informed security from the start.
- **Hard rule that follows from "phone last":** the core must not assume it runs on a desktop. No file paths, OS APIs or UI concepts inside the domain or engine.

## 2. Decision summary

| # | Area | Decision |
|---|---|---|
| DD-01 | Core language | **Rust** |
| DD-02 | App shell | **Tauri 2** (desktop now; its iOS/Android targets later) |
| DD-03 | Architecture | Layered Cargo workspace: domain → engine ← store; desktop shell; one UI layer |
| DD-04 | Storage | **rusqlite** (`bundled`), one connection owner, `rusqlite_migration`, forward-only |
| DD-05 | UI | **React + TypeScript + Vite** inside the Tauri web view; TS types generated from Rust |
| DD-06 | IPC | Thin Tauri commands; least-privilege capabilities; no HTTP |
| DD-07 | Errors | Typed `thiserror` errors per crate; one mapping to stable codes at the IPC boundary; no panics in libraries |
| DD-08 | Domain modelling | Newtypes and enums; "parse, don't validate" |
| DD-09 | Testing | Per-layer strategy; property and golden tests; e2e option (c) |
| DD-10 | Workflow | Trunk-based on `main`; strict small-commit rules |
| DD-11 | CI and security | GitHub Actions on Windows and macOS; `clippy`, `rustfmt`, `cargo-deny`; Tauri hardening |
| DD-12 | Repo reset | Tag the TS/Node spike, clear it in commits, keep history |
| DD-13 | Overload verdicts | Verdict + signal list (bool derived); exact integer e1RM; `LoadStep` for double progression; deloads never a baseline |
| DD-14 | Profile and records | Stats page is a view; measurements are time series; custom metrics; one `Record` type: open subjects × closed kinds |
| DD-15 | Engine writes and baselines | Every write is an idempotent `Command`; "last time" is template-first, then same exercise; verdicts are computed on read |
| DD-16 | Open archive | One versioned JSON file holds everything logged; import adds what is missing, or refuses the whole file; it never overwrites or revives anything |
| DD-17 | Targets and set feedback | Pure rules over the verdict's baseline: double progression says what to beat, and each set is labelled beat, matched or below; computed on read |
| DD-18 | Records and medals | Computed on read within a measured budget; one ranking per category by insertion in date order; gold, silver or bronze for beating your 1st, 2nd or 3rd best on the day; medals for headline records, mentions for the rest |

---

## 3. Decisions in detail

### DD-01 · Rust as the core language
**Why:**
- The domain is made of sum types (tracking modes, set types, verdicts). Rust enums with exhaustive `match` make the compiler check every rule against every case. Go has no sum types.
- Go's strengths (network services, concurrency) don't matter for a single-user desktop diary. Go remains a fine choice for a future sync server.
- Rust is the larger skill expansion, and its ownership and error model carries back into TypeScript work.

**Accepted cost:** about 3–6 weeks before full productivity. The January M1 date in the handoff will slip; dates are re-planned after the scaffold.

**Rejected:** Go + Wails, C# + Avalonia, Swift or Kotlin Compose (single-platform or less growth), Rust native GUIs (Iced, Slint, egui: charting too immature).

### DD-02 · Tauri 2 as the shell
- The web view is the only UI layer; everything else is Rust.
- The capability model gives an explicit allowlist for every command the UI can call, which is a concrete OWASP control.
- Tauri 2 has iOS and Android targets, which keeps "phone last" on a path that reuses the same core. **Fallback** if Tauri mobile is not good enough when we get there: expose the core to native Swift/Kotlin apps through UniFFI. The business logic is still written once.

**Implemented** (amended 2026-11-25, desktop-shell PRs 4a and 4b; [`docs/prompts/PROMPT-4-desktop-shell.md`](prompts/PROMPT-4-desktop-shell.md) T-1, T-2, T-4, T-8, T-10):
- **Tauri 2.12 stable**, not 3.0 (still an alpha). Upgrading to 3 is its own ticket once 3 is stable (§5).
- **`gymos-desktop`** lives in `apps/desktop/src-tauri` as a workspace member, with the `lib.rs` + one-line `main.rs` split. Desktop builds the default rlib; the mobile crate types (`staticlib`, `cdylib`) and the `_lib` name they need on Windows (cargo#8519) come with the phone milestone.
- **Identifier `io.github.alejandroad.gymos`.** It decides the app-data directory, so changing it strands every user's database; never change it without a data-migration plan. The database is `<app_data_dir>/gymos.db`, resolved by Tauri's path API and passed in as `StoreConfig` (DD-04). The pre-migration backup label is the clock's UTC time, `YYYY-MM-DDTHH-MM-SSZ`.
- **A database that can't be opened doesn't stop the app.** Managed state is `Backend::{Ready(Arc<App>), Unavailable(IpcError)}`: every command returns the stored error, and `startup_status` gives the UI a readable screen with the database path, the backup folder and, for a newer schema, both versions. The file is left untouched. The window is created only after that state exists. Panics are logged; if Tauri can't start at all, before logging works, `run()` writes `gymos-startup-error.txt` to the OS temp directory and exits with status 1, the one `#[expect(clippy::exit)]`.
- **Closing the database on exit** (amended 2026-12-04). The process ends without dropping Tauri's managed state, so SQLite never folded its `-wal` file back into `gymos.db`, and a copy of `gymos.db` alone missed the latest workouts. `RunEvent::Exit` now closes the store.
- **Development has its own data** (amended 2026-12-04). `pnpm app:dev` runs with the identifier `io.github.alejandroad.gymos.dev`, and so its own app-data folder. An unfinished migration or a test session can't reach real workouts.
- **Logging** is `tauri-plugin-log`, used from Rust only (no JavaScript permission): the OS log directory, rotated at 1 MiB with 5 kept, plus stdout. Full error detail is logged; set values and notes only at `debug`.

### DD-03 · Layered architecture

```
 ui/ (React + TS)                     ← the only layer that renders anything
   │  Tauri IPC (generated TS types)
   ▼
 gymos-desktop  (Tauri shell)          ← thin commands: validate → call engine → map error
   │  constructs GymOs with a concrete store
   ▼
 gymos-engine   (the GymOs "engine")   ← GymOs struct: commands + queries; defines repository traits
   │                     ▲
   ▼                     │ implements the traits
 gymos-domain            gymos-store   ← SQLite (rusqlite); the "Impl" layer
 (pure business logic)
```

| Owner's term | Rust shape | Crate | May depend on | Must not know about |
|---|---|---|---|---|
| Helper classes (business logic) | Pure functions and types in modules | `gymos-domain` | `std`, `thiserror`, small pure crates | I/O, SQLite, Tauri, time sources, the OS |
| GymOs main / engine | `GymOs` struct with command and query methods; repository traits | `gymos-engine` | `gymos-domain` | SQLite, Tauri |
| Impl layer | Structs implementing the engine's traits | `gymos-store` | `gymos-engine`, `gymos-domain`, `rusqlite` | Tauri, UI |
| Open format | `encode` and `decode`: bytes ⇄ domain values | `gymos-archive` | `gymos-domain`, `serde`, `serde_json`, `schemars` | the engine, SQLite, Tauri, files |
| Endpoints | `#[tauri::command]` functions | `gymos-desktop` | all crates above | business rules |
| UI | React components | `ui/` | generated types, IPC client | the database, business rules |

**Rules:**
- **Dependencies point inward.** The engine defines the traits; the store implements them (dependency inversion). The engine never knows SQLite exists, so tests use an in-memory fake and the phone build can swap the store.
- **The engine is called by endpoints, never the reverse.**
- **Endpoints contain no logic.** One engine call each.
- **Progression and PR rules live in `gymos-domain`** as pure functions, so they're testable without any infrastructure.
- **Time and IDs are injected.** The engine takes a `Clock` and an ID generator through traits, so rules stay deterministic in tests.
- Rust has no classes. Single responsibility is expressed through small modules, focused structs and narrow traits.

**Port shapes** (amended 2026-11-16, engine-ports PR; from `docs/research/kernel-architecture.md` §5.1–5.3):
- **One `Ports` bundle, generics over trait objects.** `trait Ports { type Store: Store; type Clock: Clock; type Ids: IdGen; }`, so the engine is `GymOs<P: Ports>` with one type parameter and static dispatch. Only the shell (and tests, through `gymos-testkit`'s `TestPorts`) names concrete types.
- **The store is a closure-scoped unit of work.** `Store::write(|tx| …)` commits when the closure returns `Ok` and rolls back on `Err`; `Store::read(|tx| …)` gets a read-only view. The engine decides *what* belongs in one transaction, the store decides *how* it is atomic. Every command makes exactly one `write` call.
- **Writes work on whole aggregates.** `WriteTx` saves a whole `Exercise` or `Session` and records each applied `CommandId` with its outcome (`begin_command` / `finish_command`, DD-15). There are no per-field setters, so business sequencing never leaks into an adapter. Choosing among stored rows ("last time", DD-15) is the engine's job; the store only lists candidates.
- **Sync kernel, async shell.** Every port and engine method is synchronous and takes `&self`; interior mutability lives inside the store. The shell runs engine calls off the UI thread (`spawn_blocking`).
- **Clock and IDs.** `Clock::now() -> Timestamp`; `IdGen::next_id() -> Uuid`, wrapped by the engine in the right ID type. The domain re-exports `Uuid`, so the engine needs no direct `uuid` dependency.
  - **The real adapters live in the shell** (amended 2026-11-25, PROMPT-4 T-5). `SystemClock` reads the instant and the OS time zone's offset in one `jiff::ZonedDateTime::now()` call, which works in a multi-threaded process on Windows and macOS; it never goes backwards within a process, so a wall-clock correction can't make a session end before it starts. `UuidV7` is `Uuid::now_v7()`, whose shared context keeps IDs strictly increasing within one millisecond and across threads (DD-15's tie-break needs that). `clippy.toml` disallows both calls, and `Uuid::now_v7`, everywhere else; each adapter opts out once.
- **List queries** (amended 2026-11-25, PROMPT-4 T-6). `ReadTx` gained `exercises()` (every exercise, unordered) and `sessions_page(before, limit)` (headers newest first by `started_at` UTC then ID, both descending, strictly after the cursor: keyset pagination on the `sessions_by_start` index, checked by a query-plan test). `GymOs` gained `exercises()` (ordered by name ignoring case, then exact name, then ID), `session(id)` and `sessions_before(cursor, limit)`. Contract scenarios hold the fake and SQLite to the same order and boundaries.
- **Archive reads** (amended 2026-12-13, PROMPT-6). `ReadTx` gained `activities()` (every kind, so an export can't miss a new one), `session_was_deleted(id)` and `activity_was_deleted(id)` (an import must tell "deleted here" from "never seen", DD-16), and `entry_owner(id)` and `set_owner(id)` (an entry or set ID names one session for good, S-3). Nothing else can see a tombstone.
- **The archive format is its own crate** (amended 2026-12-13, PROMPT-6). `gymos-archive` depends only on the domain, so the format can't follow the database or the engine by accident, and the engine doesn't know the format exists: it works on a `Snapshot` of domain values. The shell connects the two.

### DD-04 · Storage: rusqlite
- **`bundled` feature:** ships its own SQLite, so Windows and macOS behave identically.
- **One connection owner:** `Connection` is not `Sync`, so the store owns it behind a `Mutex` or on a dedicated DB thread. Hidden inside `gymos-store`.
- **Migrations:** `rusqlite_migration` (confirm the version at scaffold time). Forward-only. Applied at startup, before the UI can issue commands.
- **Safety:** copy the database file to a timestamped backup before any migration runs. A newer or unknown schema is refused with a readable error and left untouched.
- **Upgrade tests:** a committed fixture database for every released schema version, migrated to the latest in CI.
- **Sync-ready from schema v1** (decided 2026-11-16; resolves open question 2): every table that will sync gets `hlc_updated`, per-field clocks, a `deleted` tombstone and `schema_version` in the first migration. Adding them to every table later would cost a migration of the whole database. Entities that sync need stable IDs, so session entries get a `SessionExerciseId` (DD-15).
- **Location:** the OS app-data directory, resolved by the shell and passed into the store (not hard-coded in the core).
- Carried over from the handoff: UUIDv7 IDs generated in the app, loads stored as entered value + entered unit + normalized kg, UTC plus original local offset, provenance columns, and derived data that is recomputable and never exported.

**Implemented** (amended 2026-11-19, SQLite-store PR; decisions S-1 to S-11 in [`docs/prompts/PROMPT-3-sqlite-store.md`](prompts/PROMPT-3-sqlite-store.md) §4, all settled as recommended):
- **Versions.** `rusqlite` 0.41.1 (`bundled` and `cache`, default features off) with `rusqlite_migration` 2.7.0. The prompt expected `rusqlite` 0.43, but the latest `rusqlite_migration` supports 0.41, so the pair is held there until it catches up.
- **Connection (S-1).** `SqliteStore { Mutex<Connection> }`. `write` runs `BEGIN IMMEDIATE` and commits on `Ok`; `Err` or a panic rolls back (the transaction guard's drop). `read` opens a deferred transaction and always rolls it back. Every lock checks that SQLite is in autocommit mode, which proves no transaction is still open. If it isn't (a panic, or a `ROLLBACK` the guard's drop ignored), one more `ROLLBACK` is tried; if that fails, the lock is `RepoError::Backend`. A poisoned mutex is recovered only after that check passes. This reconciles S-1 ("don't trust a poisoned connection") with the requirement that the store stays usable after a panicking closure.
- **Opening (S-6, S-8).** In order: read `user_version` of an existing file on a read-only connection that never checkpoints on close → refuse a newer (`OpenError::NewerSchema`) or negative (`UnknownSchema`) version, leaving the main file byte-for-byte untouched even if another process left frames in its WAL → open read-write with `busy_timeout` 5 s → `foreign_keys = ON` (checked) and `synchronous = FULL` → WAL for files (checked) → back up if a migration is pending → migrate.
- **Backups (S-6).** `VACUUM INTO <db>.<label>.bak`, which is safe under WAL. The label comes from `StoreConfig` and is limited to ASCII letters, digits, `-`, `_` and `.` (not leading), so it can't name another directory. An existing target is `OpenError::BackupExists` and nothing is migrated. Backups are never pruned. A new, empty file has nothing to protect and gets no backup.
- **Schema v1.** `STRICT` tables `exercises`, `sessions`, `session_entries`, `sets` and `applied_commands`. `CHECK`s pin down the shape of a row: enum codes, which columns each tracking mode uses, and which columns go together. Value ranges stay in the domain, which re-validates every row on read, so they can't drift between two places.
- **Encodings (S-4).** As recommended: 16-byte UUID blobs; `*_utc_ms` + `*_offset_min`; loads as hundredths + unit + nanograms, with the nanograms re-derived on read; one `sets` table with a `mode` discriminant; effort scale + value; provenance kind + format + version; stable lowercase enum codes in `rows/codes.rs`.
- **Sync columns (S-2).** Each synced table has `hlc_updated ''`, `field_clocks '{}'`, `deleted` and `schema_version`. `applied_commands` is a local idempotency log, so it has none.
- **Saving a session (S-3).** One pass in one transaction. The session's entries and sets are first all tombstoned, then each one in the aggregate is upserted by ID with its `position` and revived. The committed result equals "upsert, then tombstone what's missing", with no ID list built in SQL. Every read filters `deleted = 0`. IDs are global, so the store refuses (`RepoError::Backend`, write rolled back) what it can't save without losing data: a set ID used twice in one session (the domain doesn't forbid it), or an entry or set ID that belongs to another session, even a tombstoned one. A set may move between entries of the same session.
- **Corrupt rows (S-5).** Reads go back through the domain constructors, and text must already be in the form `Name::new` and `Note::new` produce. A rejected row is `RepoError::Corrupt` naming the table, the row and the field, never the value.
- **Replays (S-7).** `applied_commands(id, outcome_kind, outcome_id)`. The prompt's sketch also had `kind` and `applied_utc_ms`. `kind` is implied by the outcome. `applied_utc_ms` would need a clock reading on every command, and the store reads no clock; add it with the sync outbox if it is needed.
- **Schema v2** (amended 2026-12-04, PROMPT-5 C-2) rebuilds `applied_commands` without the list of outcome kinds in its `CHECK`, because SQLite can't alter one. `codes.rs` already rejects an unknown kind on read, so later commands need no migration. An older build refuses a migrated database (`SCHEMA_TOO_NEW`); the pre-migration backup is the way back (runbook).
- **Schema v3** (amended 2026-12-04) adds `activities`, one row per activity with a nullable column per detail. Its `kind` and `environment` have no list of codes in a `CHECK`, for the reason v2 exists.
- **Deleting is tombstoning** (amended 2026-12-04, PROMPT-5 C-4). `WriteTx::delete_session` marks the session, its entries and its sets as deleted, and every read filters them out. The rows stay on disk for sync, so a deleted workout can still be read from the file with other tools; a purge comes with export.
- **Tests.** The contract scenarios and the shared engine stories (S-9, `TestGym<S>`) run in memory and on a file. Round-trip properties run 256 cases each (S-11). `tests/fixtures/schema_v<n>.sqlite` (S-10), one per schema version, is generated by an ignored test while that version is the latest and is frozen once it is released.

### DD-05 · UI: React + TypeScript + Vite
- **One hard new thing at a time.** Rust takes the learning budget; the UI uses known tools.
- **Charts are the showcase surface:** TradingView Lightweight Charts, ECharts only where needed.
- **Rust is the source of truth for types.** TS types are generated from Rust structs and enums (specta or ts-rs; pick at scaffold time). The UI can't drift from the domain model.
- **Revisit:** Leptos (an all-Rust UI) only for a possible v2 UI.

**Type generation: `tauri-specta`** (decided 2026-11-25 after the T-3 spike; resolves open question 1).
- **Versions,** pinned exactly because they are release candidates: `tauri-specta =2.0.0-rc.29`, `specta =2.0.0-rc.28`, `specta-typescript =0.0.15`. An upgrade is a deliberate bump of all three.
- **The spike passed all five criteria.** It builds with `-D warnings` on Tauri 2.12; `Result<T, IpcError>` comes out as a typed `{ status: "ok", data } | { status: "error", error: IpcError }` union; tagged enums (`SetMetricsDto`, `SignalDto`) are discriminated unions; two exports are byte-identical; and tauri-specta's own dependency tree is all MIT. Its one supply-chain finding is that `paste`, through `specta`, is unmaintained (RUSTSEC-2024-0436). That is an advisory, not a license; see DD-11.
- **What it generates.** One builder in `gymos-desktop/src/bindings.rs` both registers the commands with Tauri and exports `apps/desktop/src/bindings.ts`: every DTO as a type and every command as a typed function, so renaming a command, an argument or a field breaks `tsc`. Serde phases are off (one TS type per DTO; an optional field is the stricter `T | null`). The file also carries typed `mockCommands` helpers for the UI's tests, which tree-shake out of the app bundle.
- **No 64-bit numbers.** `specta-typescript` refuses `i64`/`u64` by default, and that setting stays. The one exception, `TimestampDto::utc_ms`, is marked `#[specta(type = specta_typescript::Number)]` on purpose and checked against ±(2^53 − 1) on input. Volumes and e1RMs cross as decimal strings formatted in Rust.
- **Chart points are exact integers** (amended 2026-12-15, PROMPT-8 §5.4). A chart needs a number, so each record value also carries `plot…` fields: hundredths of its display unit (`plotKg`, `plotLb`, `plotKm`, `plotMi`; a pace in hundredths of a second per unit), as `u32`. The UI turns them into a coordinate in one function, `plotValue` in `src/format.ts`, and shows the text Rust sent next to them, never a number it formatted itself.
- **Drift check.** `cargo test -p gymos-desktop --test bindings -- --ignored export_bindings` rewrites the file; the default test run fails when the committed file is stale, and the `type-drift` CI job regenerates it and fails on any diff.

**The UI toolchain** (PROMPT-4 T-9, T-13): Node 26 (Active LTS since 2026-10-28) pinned in `.nvmrc` and `engines`; pnpm 12 pinned in `packageManager`, which also enforces a minimum release age on every dependency; Vite 8, React 19, TypeScript **6.0** (not 7.0: typescript-eslint supports only TS below 6.1 so far) with `strict`, `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`; ESLint 10 with typescript-eslint's strict type-checked rules and React hooks. No component kit and no TanStack Query yet: open question 3 waits for the charts PR. A small typed client (`src/ipc.ts`) wraps the bindings: every call settles to an `Outcome`, and a rejection that isn't an `IpcError` (Tauri refusing a malformed call) becomes `INTERNAL`.

### DD-06 · IPC boundary
- Communication is Tauri IPC (`invoke`). There is no HTTP server and no open port.
- Each command: deserialize → construct domain newtypes (validation) → one engine call → map the result or error.
- **Least privilege:** Tauri capabilities allowlist only the commands the UI needs. A strict Content Security Policy in the Tauri config. No remote content in the web view.

**Implemented** (amended 2026-11-25, PROMPT-4 T-7, T-11):
- **One command per action** (the list is `command_names.rs`), each an `async fn` that runs its handler on Tauri's blocking pool (`spawn_blocking`; a non-async command would run on the main thread). A panic there becomes `INTERNAL` and the store rolls back (S-1). Handlers are plain functions generic over `P: Ports`, so tests drive them over SQLite without a Tauri runtime.
- **Every command needs a permission.** `build.rs` declares the commands in an app manifest, from the same list (`command_names.rs`) tests compare with the registered commands, the bindings and the capability. `capabilities/default.json` grants the `main` window exactly those `allow-…` permissions and nothing from `core:` (the UI only invokes the app's own commands). No plugin exposes anything to JavaScript.
- **One read for the exercise card** (amended 2026-12-14, PROMPT-7). `entry_guide` replaced `last_time`. It returns the baseline, the target, the next target for each pairable set type and each set's feedback, all from one snapshot, so the card never shows a target from one read next to "last time" from another. `edit_session` and `unfinished_sessions` were added, and `list_sessions` returns a summary of each workout (its exercises and number of sets) from one query per page.
- **Dates the user enters are checked in the shell**, which has the clock: a start or an end in the future is `INVALID_INPUT`, because such a session would never be anyone's "last time". So is any year before 1900: a date field turns two digits into the year 26.
- **File dialogs are opened from Rust only** (amended 2026-12-13, PROMPT-6 A-6). `export_archive` and `preview_import` open the operating system's dialog through `tauri-plugin-dialog`, whose permissions are never granted to the web view, and read or write the file themselves. No path crosses IPC in either direction: the UI gets a file's name, and names a previewed import by a number. A cancelled dialog returns `null`. The plugin replaces `window.alert` and `window.confirm` with calls the UI has no permission for, so ESLint bans them.
- **CSP:** `default-src 'self'`, `script-src 'self'`, `style-src 'self'`, `connect-src ipc: http://ipc.localhost`, `object-src 'none'`, `base-uri 'none'`, `frame-ancestors 'none'`, `form-action 'none'`. The Vite build emits no inline script or style. A separate `devCsp` allows what Vite's hot reload needs (`'unsafe-inline'` and `ws://localhost:5173`) in development only.
- `freezePrototype: true` and `withGlobalTauri: false`. Devtools are only in debug builds (Tauri's default).
- **DTOs** live in the shell; no kernel crate derives `serde` or `specta` (kernel-architecture §5.5). JSON is camelCase, IDs are UUID strings, enums are tagged unions, and no float crosses either way. `TryFrom<Dto>` runs the domain constructors, so a rejected value is `INVALID_INPUT` with the field's camelCase path (`set.metrics.reps`). Input DTOs deny unknown fields.
- **Where malformed calls stop.** A payload that doesn't match a DTO's shape (a wrong type, an unknown tag, an extra field) is refused by Tauri's deserializer before the command runs, as a plain string, not an `IpcError`. Only a hostile or buggy caller can send one, since the generated types make it a compile error; the UI shows any such rejection as `INTERNAL`.
- **Isolation pattern deferred:** there are no third-party scripts in the web view to isolate from.
- **Records and medals** (amended 2026-12-15, PROMPT-8 §5.4, DD-18). Five read commands: `records_board` (every current record, medal counts and the newest gold), `record_page` (one category in today's order, `offset` and `limit` up to 200), `medals_of_sessions` and `medals_of_runs` (up to 200 IDs each) and `recent_medals`. The open card's medals ride in `entry_guide` as `medals`, which is `null` if the records couldn't be read: the card, and logging, work without them. Every value crosses as text with what explains it (the set, the run or the week) and the gain over what it beat, so the UI computes nothing.

### DD-07 · Error handling

| Layer | Error type | Rule |
|---|---|---|
| `gymos-domain` | Small `thiserror` enums per area (e.g. `SetError::RepsOutOfRange`) | No I/O errors can exist here |
| `gymos-engine` | `EngineError`, wrapping domain errors and an engine-defined `RepoError` | Never mentions rusqlite |
| `gymos-store` | Converts `rusqlite::Error` into `RepoError` | SQLite details stay in the Impl layer |
| `gymos-desktop` | Maps `EngineError` once into a serializable `IpcError { code, message }` | Stable codes; no internals reach the UI |
| `ui/` | Switches on `code` (generated type) | Never parses message strings |

**The IPC codes** (implemented 2026-11-25, PROMPT-4 T-7). `IpcError { code, message, field }`: the message is a generic English sentence per code, never an internal detail, and `field` is set only for `INVALID_INPUT` and, since PROMPT-6, `ARCHIVE_INVALID`. The UI keeps its own wording per code. Each mapping is an exhaustive `match` with no `_` arm, so a new variant can't compile until it has a code, and a test constructs every variant.

| `ErrorCode` | From |
|---|---|
| `INVALID_INPUT` | A DTO the domain constructors reject (`field` set) |
| `EXERCISE_NOT_FOUND`, `SESSION_NOT_FOUND`, `ENTRY_NOT_FOUND`, `SET_NOT_FOUND`, `ACTIVITY_NOT_FOUND` | `EngineError::NotFound(Missing::…)` |
| `ENDS_BEFORE_START`, `MODE_MISMATCH`, `DUPLICATE_ENTRY` | `EngineError::Domain(DomainError::Session(…))` |
| `SESSION_NOT_FINISHED` | `EngineError::Domain(DomainError::Session(NotFinished))`: an end time was sent for a session still in progress (DD-15) |
| `MOVING_EXCEEDS_ELAPSED`, `MAX_HEART_RATE_BELOW_AVERAGE`, `DETAIL_NOT_ALLOWED` | `EngineError::Domain(DomainError::Activity(…))` |
| `ARCHIVE_INVALID`, `ARCHIVE_CONFLICT`, `PREVIEW_OUTDATED` | `EngineError::Import(…)` (DD-16); `ARCHIVE_INVALID` sets `field` to the place in the file |
| `ARCHIVE_INVALID`, `ARCHIVE_TOO_NEW`, `ARCHIVE_TOO_LARGE` | `ArchiveError`: the file isn't an archive this build can read |
| `FILE_FAILED` | The file the user picked couldn't be read or written |
| `DATA_INCONSISTENT` | `EngineError::Domain(DomainError::Verdict(…))`: stored data is inconsistent (D-4) |
| `DATA_CORRUPT` | `RepoError::Corrupt` (the UI can offer a backup) |
| `STORAGE_FAILED` | `RepoError::Backend` |
| `SCHEMA_TOO_NEW` | `OpenError::NewerSchema`, at startup |
| `STORE_UNAVAILABLE` | Any other `OpenError`, or no app-data directory, at startup |
| `INTERNAL` | A panic on the blocking pool, a command ID reused for a different action (the engine replays the other command's outcome), or a rejection that isn't an `IpcError` |

- `anyhow` only in the binary and in tests, never in library crates.
- No panics in library crates: `clippy::unwrap_used` and `clippy::expect_used` are denied there.
- Full error detail is logged locally; only stable codes cross to the UI (OWASP: no information leakage).
- **Rejected:** one global error enum (couples every crate), `anyhow` everywhere, `Box<dyn Error>`.

### DD-08 · Domain modelling: parse, don't validate
- Every domain value is a newtype with a fallible constructor: `Reps`, `LoadKg`, `Rpe`, `DistanceM`, `DurationS` and so on, built through `TryFrom`.
- Invalid states are unrepresentable, so the engine never re-checks them.
- Variants (tracking modes, set types, verdicts) are enums. A set is an enum over tracking modes, not a struct full of optional fields.
- Consequence: every value entering the system goes through one constructor. That is the input-validation boundary.

### DD-09 · Testing

| Layer | Test type | Tools | Proves |
|---|---|---|---|
| `gymos-domain` | Unit, property, golden | `#[test]`, `proptest`, `insta` | Rules are correct (unit round-trips exact; full recompute = incremental; no orphan PRs after delete) |
| `gymos-engine` | Unit with in-memory fake repo | Hand-written fake implementing the traits | Orchestration is correct without a database |
| `gymos-store` | Integration on real SQLite | `:memory:` and temp files | SQL, mappers and migrations are correct; fixture DB upgrades |
| `gymos-desktop` | Handler tests + contract check | Plain tests; regenerate TS types and fail on diff | IPC mapping is right; UI types can't drift |
| `ui/` | Component | Vitest + React Testing Library, IPC mocked | UI states and errors render correctly |
| Whole app | **Option (c)** | Playwright on the UI with mocked IPC (every PR, all OSes) **and** Tauri WebDriver e2e (Windows CI) + a manual macOS checklist | It actually launches and works |

- **The rule spec is the test oracle.** Worked examples in the progression and PR rule spec become golden files before any rule code exists.
- **Runner:** `cargo-nextest`.
- **Coverage:** `cargo-llvm-cov`. Target 100% line/region coverage on rule modules. Branch coverage needs a nightly toolchain, so property tests cover branch-level confidence.

### DD-10 · Workflow
**Branching: trunk-based.**
- `main` is the only long-lived branch. `dev` is retired.
- One short-lived branch per ticket → PR into `main` → **rebase-merge** so every commit survives.
- Milestones are tags (`m1`, `m2`). Branch protection: PR required, linear history, CI required.

**Commit rules:**
1. One logical change per commit. If the message needs "and", split it.
2. Target about 200 changed lines or fewer, excluding lockfiles and generated code.
3. One crate per commit where possible; the scope names it: `feat(domain): add Reps newtype`.
4. Kinds never mix: dependency additions, generated code, formatting, refactors and behaviour changes are separate commits.
5. Every commit builds and passes tests. Check with `git rebase -x "cargo test"` before pushing.
6. The body explains why and links the ADR or ticket.
7. A PR is one ticket, about 3–8 commits.
8. CI enforces the Conventional Commit format; size is a review habit.

### DD-11 · CI and security baseline
**Pipeline (GitHub Actions; required to merge):**

| Job | Runs on | Checks |
|---|---|---|
| Format and lint | Linux | `cargo fmt --check`; `clippy -D warnings` (+ `unwrap_used`, `expect_used` denied in libraries); ESLint; `tsc` |
| Rust tests | Windows, macOS | `cargo nextest`; coverage via `cargo-llvm-cov` |
| Type drift | Linux | Regenerate TS types; fail on diff |
| UI tests | Linux | Vitest; Playwright against mocked IPC |
| App build | Windows, macOS | Full Tauri build |
| End-to-end | Windows | Tauri WebDriver smoke test |
| Commit format | Linux | Conventional Commits check |

**Implemented for the shell** (amended 2026-11-25, PROMPT-4 T-12, T-13):
- **Linux compiles Tauri.** The lint job (and the type-drift job) install Tauri's Linux prerequisites, WebKitGTK and friends, with plain `apt-get` (a caching action hid failed downloads), so `clippy --workspace` keeps covering `gymos-desktop` on Linux. Dev-profile builds point the window at the Vite dev server and embed no frontend, so no job needs `pnpm build` before compiling Rust.
- **New jobs:** `app-build` (Windows, macOS: `pnpm tauri build --debug --no-bundle`, frontend embedded, no installer); `ui` (Linux: ESLint, `tsc`, Vitest, Playwright against mocked IPC, `pnpm audit --prod`); `type-drift` (Linux: regenerate `bindings.ts`, `git diff --exit-code`). The Tauri WebDriver end-to-end test is its own ticket.
- **Dependabot** covers npm in `apps/desktop`, grouped by kind. pnpm 12's minimum release age refuses packages published within the last day, and nothing in `apps/desktop` overrides it.
- **`cargo-deny`:** `tauri-plugin-log` and `tauri-specta` are added as wrappers of the `tauri` ban. Approved by the owner on 2026-11-25 (PROMPT-3 §8): MPL-2.0 is excepted crate by crate for the five MPL crates Tauri itself brings (`cssparser`, `cssparser-macros`, `dtoa-short`, `selectors` through `tauri-utils`; `option-ext` through `dirs`), and RUSTSEC-2024-0436 (`paste` unmaintained, a compile-time macro reached only through `specta`) is ignored until 2027-02-25 or a stable specta 2.0, whichever comes first.

**Security:**
- `cargo-deny`: vulnerable crates (RustSec advisories), licenses not compatible with MIT, unknown sources.
- `pnpm audit` for the UI; Dependabot for both ecosystems.
- GitHub secret scanning with push protection; CodeQL for TypeScript.
- Tauri: strict CSP and least-privilege capabilities.
- Pinned toolchains: `rust-toolchain.toml`, a pinned Node version; both lockfiles committed.
- An OWASP ASVS verification pass once real features exist.

### DD-12 · Repository reset
- Tag the current TypeScript/Node spike as `archive/ts-node-spike` and push the tag.
- Remove the old code in small commits on `main`, **keeping history**. A visible, documented pivot is a portfolio signal.
- ADR 0001 was marked **Superseded**, then removed along with `docs/HANDOFF.md` in `368e165`. Both remain in git history. The product definition (handoff §1 and §3) now lives in [`docs/product.md`](product.md).
- Retire `dev`.

### DD-13 · Progressive overload verdicts
**Refines** `product.md` §3.3. The product rules stay the same; this decision fixes how they are computed and closes three gaps found while researching them.

**Status:** implemented for `WeightReps` in `gymos_domain::progression` (PR #11, 2026-11-16). Baseline selection is DD-15, in the engine.

**Shape: a verdict plus a list of signals, not a boolean.**
- Each exercise in a session gets an `ExerciseVerdict`: one `Verdict` (`Progressed | Matched | Regressed | InsufficientData | Deload`), **every** `Signal` that fired (positive and negative, strongest first) and the `algorithm_version`.
- Each signal carries its before and after values, so the UI renders *"+1 rep at 100 kg on set 2 (8→9)"* without recomputing anything.
- The yes/no answer is derived: `ExerciseVerdict::is_progressive_overload()` is true exactly when the verdict is `Progressed`. A stored boolean alone would lose first sessions, deloads, matched sessions and mixed results.

**Verdict rules, evaluated in order:**
1. A tracking mode with no rules yet → `VerdictError::UnsupportedMode` (only `WeightReps` has rules so far).
2. The session is marked as a deload → `Deload` (signals are still listed).
3. No baseline, or no counted (non-warm-up) sets on either side → `InsufficientData`.
4. Any positive signal (a `LoadStep` is always positive) → `Progressed` ("any one counts", §3.3).
5. Otherwise, any negative signal → `Regressed`.
6. Otherwise → `Matched`.

Comparing a baseline from a different exercise or tracking mode is a caller bug, not a verdict: `VerdictError::ExerciseMismatch` / `ModeMismatch`.

**Signals** (`WeightReps`; other tracking modes will follow the same pattern with fewer signals), in output order, strongest first. Within one kind, signals are ordered by set:

| Signal | Fires when |
|---|---|
| `E1rm` | the best counted set's estimated 1RM changed (Epley, RPE-adjusted via RIR = 10 − RPE) |
| `LoadStep` | a scheme is set, the top pairable load increased, **and** the fewest reps at that new load are still at or above the scheme's minimum (gap 1) |
| `LoadAtReps` | a paired set used more or less load at the same reps |
| `RepsAtLoad` | a paired set did more or fewer reps at the same load |
| `WorkingSets` | the pairable set count changed, every pair is identical (at least one pair), **and** every extra or missing set repeats the other side's load × reps |
| `VolumeLoad` | Σ load × reps over counted sets changed. `Down` is always listed. `Up` only when the e1RM didn't drop, and not when only one side has an e1RM (a drop can't be ruled out) |
| `Effort` | the same load and reps on a pair at a different effort; RPE and RIR compare on one scale (RIR n = RPE 10 − n), easier is `Up` |

Rules that can't be evaluated are listed as `Skipped` (today only `E1rmAboveRepCap`), so the explanation stays honest.

**Gaps closed:**
- **Gap 1: double progression must read as progress.** Under double progression (the default scheme, §3.2), reaching the top of the rep range means adding load, and reps fall back to the bottom: 100 kg × 8 → 102.5 kg × 6. Every §3.3 signal reads that as a drop (e1RM −3%, volume down). The `LoadStep` signal makes the verdict scheme-aware. `ProgressionScheme` (a checked rep range and a non-zero increment) is modelled in the domain. Schemes are stored per exercise (DD-15), and without one `LoadStep` is not evaluated. Any load increase counts: the increment is the engine's suggested step, not a threshold.
- **Gap 2: deloads are never a baseline.** "Last time" selection skips sessions marked as a deload. Otherwise the session after a deload "progresses" on every signal. The full selection rule is in DD-15.
- **Gap 3: set pairing is defined.** `TopSet`, `Working` and `Failure` sets are paired by order. `Drop` and `Backoff` sets are excluded from pairing but count toward volume. Warm-ups are excluded everywhere (`SetType::counts_by_default`).
  - A `TopSet` is the heaviest planned set, so a top set pairs with the previous session's top set first. A session with no top set falls back to plain order.
  - This keeps "top set 100 → 102.5 kg" comparing like with like, even when the number of working sets before it changes.

**Arithmetic and edge rules:**
- **Formula: Epley**, `e1RM = w × (1 + r/30)`, for algorithm version 1. Why Epley over Brzycki (`w × 36 / (37 − r)`):
  - It's linear in reps and defined for every rep count. Brzycki has a pole at 37 reps.
  - The two agree exactly at 10 reps and differ by at most about 4% between 2 and 12 reps (Epley is higher below 10, lower above). A verdict compares the same formula on both sides, so the choice rarely flips one.
  - It's the formula lifters most often recognise, which helps the "every number explains itself" principle.

  Switching formulas later is a new `ALGORITHM_VERSION`, recomputed locally (§3.5).
- **A single rep is the 1RM.** Epley gives 1.033 × w at one rep, so a true single would beat itself. For `r = 1`, e1RM is `w`.
- **Exact comparisons.** Epley is a ratio, so "did e1RM go up" is decided by cross-multiplying integer `Mass` values in `i128`: `w₁·k(r₁)` vs `w₂·k(r₂)`, where `k(r) = 30 + r`, and `k(1) = 30` for the single-rep rule. RPE adjustment uses half-reps to stay integral (`2·r_eff = 2r + 20 − rpe_half_points`). Floats are used only to display values such as "124.0 → 126.7 kg".
- **e1RM above 12 reps is skipped.** The formulas lose accuracy past about 10–12 reps. The skip is recorded so the explanation stays honest, and reps and volume still apply.
- **Cross-unit "same load".** 100 kg and 220.46 lb differ by about 1 g. With exact comparison, a unit switch would read as a false `E1rm` drop and a `Regressed` verdict. A blanket tolerance would also be wrong: micro-plates (+0.25 kg on 100 kg = 0.25%) are real progress.
  - Loads entered in the **same unit** compare exactly.
  - Loads entered in **different units** count as equal within 0.5%, checked in integers: `|a − b| × 200 ≤ max(a, b)`.
  - The same rule applies to e1RM and volume deltas when the two sides' best sets (for e1RM) or any counted sets (for volume) were entered in different units.
  - The threshold is versioned with `ALGORITHM_VERSION`, and it lives in one place (`progression/compare.rs`).
  - **Known effects, accepted as spec-literal.** The tolerance isn't transitive. A set logged in the other unit at the *old* load can count as "at" the new top load and suppress a `LoadStep`. When a session mixes units, the best set's unit alone decides whether the e1RM comparison is tolerant, so it can hide a same-unit micro-plate gain. Both only happen with mixed units inside one session. Revisit them with a new `ALGORITHM_VERSION` if they show up in real logs.
- **Only the e1RM is skipped above the cap.** If one side has counted sets but none within the cap, the e1RM isn't compared and `E1rmAboveRepCap` is recorded. A side with no counted sets at all is `InsufficientData` instead.

**Placement** (follows DD-03):
- Pure rules in `gymos-domain/src/progression/`, behind the public `progression` module:
  - `scheme.rs`: `ProgressionScheme`, `RepRange`
  - `e1rm.rs`: exact Epley with effort adjustment
  - `compare.rs`: the cross-unit tolerance
  - `pairing.rs`: set pairing (it reads set types only, so other modes can reuse it)
  - `signals.rs`: signals and detection
  - `verdict.rs`: `exercise_verdict`, `SessionVerdict`
  - `target.rs`: what to beat on each set, `TARGET_VERSION` (DD-17)
  - `feedback.rs`: each set against its pair from last time (DD-17)

  `ALGORITHM_VERSION` stays in `lib.rs`.
- Baseline selection needs history, so it is an engine query (`gymos-engine/src/queries/last_time.rs`, DD-15). `queries/entry_guide.rs` uses the same one for targets and feedback.

**Testing:**
- **Golden:** examples A–M in `gymos-domain/tests/golden.rs`, written by hand from the spec. Each asserts the verdict, every signal in order, the skipped rules and the algorithm version. Extra cases cover warm-ups, drop sets, extra sets at another load, `is_progressive_overload` and `SessionVerdict` counts.
- **Properties:** `gymos-domain/tests/properties.rs` checks that the e1RM comparison is antisymmetric and transitive, agrees with the displayed kilograms, and never drops when one rep is added at the same load.

### DD-14 · Profile, measurements, activities and records
**Implements** `product.md` §3.5–3.6 in `gymos-domain`.

**The stats and medals page is a view, not a struct.** It is an engine query that combines three sources:

| Source | What it holds | Stored? |
|---|---|---|
| `Profile` | display name, `UnitPreferences`, optional `BirthYear` and `ReferencePopulation` | yes, one per device (D7) |
| `Measurement` | time series: body weight, VO2 max, resting HR, custom metrics | yes |
| `Record` | every PR across exercises, activities and measurements | no: computed on read (DD-18) |

The profile holds **no stats**:
- "Current body weight" is the latest body-weight measurement, so it can't go stale. The history it keeps drives full-range charts (§1.2.2).
- Bodyweight exercises resolve body weight *on the session date* with `body_weight_at` (§3.6).

**Measurements.** `MeasurementValue` is an enum with one variant per kind (`BodyWeight`, `Vo2Max`, `RestingHeartRate`, `Custom`), the same pattern as `SetMetrics` (DD-08). Each kind knows which direction is better:
- VO2 max: higher.
- Resting HR: lower.
- Body weight: **neither**. Up or down depends on the person's goal, so body weight gets a chart and no "best" record.

**Custom metrics are the extension point.** A `CustomMetric { name, unit, better, decimals }` lets the athlete track anything (grip strength, vertical jump, waist size). Values are exact thousandths (`CustomValue`). Each metric automatically gets a chart and a best-value record.

**Activities.** `Activity` is one struct with optional `ActivityDetails`, because activity kinds share almost every field. Fields stay private because rules tie them together:
- distance only where the kind tracks one
- moving time ≤ elapsed time
- max HR ≥ average HR

`ElapsedTime` allows up to 7 days for multi-day events, without loosening the 24 h cap on set durations.

- **22 activity kinds,** grouped into endurance, gym/classes and sports. Each kind declares whether it tracks distance.
- **Indoor vs outdoor is a detail, not a kind.** `Environment::{Indoor, Outdoor}` is an optional field. A treadmill run is a `Run` that took place `Indoor`, which avoids doubling the enum.
- **Strength training never duplicates sets.** `ActivityKind::StrengthTraining` holds a summary (often a watch's HR and energy). It can link to the logged `Session` through `linked_session`, and only that kind may link.
- **Activities carry no overload verdict.** Verdicts are derived data computed per strength exercise (DD-13). A linked strength activity's verdicts are its session's verdicts.

**Records: one generic type, a closed set of kinds.** `Record { subject, kind, value, better, achieved_at, source, previous, algorithm_version }`.
- **Subject is open:** any exercise, any activity kind, any measurement series (custom metrics included), or `Overall`. A new exercise or metric gets records with no code change.
- **`RecordKind` is closed:** each kind is a rule with its own detector and explanation, and the compiler checks every rule handles every kind. A free-form `String` → `f64` map was rejected: it would lose exactness (D10), compile-time checking, and the "every number explains itself" output (§1.2.7).
- **`Quantity`** is a typed value (`Mass`, `Reps`, `Elapsed`, `Distance`, `Count`, …). Comparison only ranks like with like (`compare` returns `None` across variants), and a tie never counts as a new record.

**Provenance on every user record.** Sessions, measurements and activities carry `Source::Manual | Import { format, importer_version }` (data-model rule 4). A bad importer version's rows can then be found and re-imported.

**Privacy.** Birth year and reference population are optional and local, and only select a labelled percentile table later (D8). A year, not a date, keeps less data.

**Runs are implemented** (amended 2026-12-04). The owner asked for run logging with PROMPT-5.
- **The engine and store handle any activity kind** (`LogActivity`, `EditActivity`, `DeleteActivity`, `activities_before`). IPC and the UI expose only runs (`log_run`, `edit_run`, `delete_run`, `list_runs`), so another kind needs a form and its commands, not a migration.
- **A run logged without a start time just ended.** The engine subtracts the elapsed time from its own clock, so a retry sends the same payload and stays idempotent.
- **Distances are typed in hundredths of a kilometre or mile** and stored in whole millimetres, which reads back exactly in the unit typed. An edit that leaves the distance alone sends the stored millimetres back, so viewing a 5 km run in miles can't turn it into 5.005 km.
- **Pace is computed in Rust** (`Activity::pace`), from the moving time if recorded, and crosses IPC as text in both units. The chosen unit is kept in the web view's `localStorage` until there is a profile.

**Scope of the original decision:** types only. The record detectors arrive with the PR engine, and the stats view with the engine's `profile_stats` query.

**Records are computed on read** (amended 2026-12-15, PROMPT-8 R-2, DD-18). They were to be materialized. Nothing is stored instead: each read ranks the live history, so an edit, a deletion, a backdated workout, an import or a new `RECORDS_VERSION` is right on the next read, with no migration and no change to any write command. `Quantity` gained `Load`, `E1rm` and `Volume`, compared by their exact integers with the 0.5% kg/lb tolerance. Runs are ranked at **14 standard distances** (400 m, ½ mile, 1K, mile, 2 miles, 5K, 10K, 15K, 10 miles, 20K, half marathon, 30K, marathon, 50K: nine more than §3.5 listed), road and treadmill apart (R-6, `RecordKind::FastestOnTreadmill`).

### DD-15 · Engine writes, baselines and derived verdicts
**Status:** accepted 2026-11-16; implemented in the engine-ports PR ([`docs/prompts/PROMPT-2-engine-ports.md`](prompts/PROMPT-2-engine-ports.md), which also gives the rejected options) over the in-memory fake. That PR also amended DD-03 with the port shapes.

**Every write is a `Command`** (resolves open question 4).
- One `Command` enum carries a `CommandId` generated by the **caller** (the UI, an importer or a test), so a retried call reuses the same ID.
- Each command runs inside one `store.write` transaction, which records its `CommandId` together with its `CommandOutcome`. A command that was already applied changes nothing and returns the outcome it had the first time, so a caller whose first response was lost can carry on (amended 2026-11-19, PROMPT-3 S-7; this replaced an `AlreadyApplied` outcome that carried no IDs).
- Reusing a `CommandId` for a *different* command is not detected: it reads as a replay of the first. A payload hash would catch it; it is deferred (§5).
- Importers and sync get one write path. The sync outbox table is deferred: adding it later is one extra call inside the same transaction.

**"Last time" for verdicts** refines `product.md` §3.2 and DD-13 gap 2:
1. If the current session came from a template: the most recent **finished, non-deload** session from that template that contains the exercise.
2. Otherwise, or if there is none: the most recent finished, non-deload session containing the exercise.
3. Unfinished sessions are never a baseline. Only sessions before the current one count, so a past session's baseline doesn't move when later sessions are logged. "Before" and "most recent" order by `started_at` (UTC), with ties broken by `SessionId` (the larger, later-generated ID wins).
4. If an exercise appears more than once in a session, entries match by occurrence (1st with 1st). An extra current entry uses the baseline's last entry.
5. A session only counts as containing the exercise if that matched entry has at least one counted (non-warm-up) set (decided 2026-11-16). An empty or warm-up-only entry can't be compared, so the search moves on to the next older session instead of hiding it.

Jaccard similarity for sessions without a template, and a baseline the user picks, are deferred (§5).

**Session entries have identity.** `SessionExercise` gets a `SessionExerciseId`, so a command names *which* entry it changes even when an exercise appears twice. A position index was rejected: reordering or deleting an entry would silently re-target replayed commands. The ID is also the stable key sync needs (DD-04).

**Progression schemes are stored per exercise.**
- An exercise has an optional `ProgressionScheme`. The engine has no default: it stores exactly what it is sent, and without a scheme `LoadStep` is not evaluated and there is no target. The form for a **new** exercise starts with double progression switched on (6–8 reps), visible and editable (amended 2026-12-14, PROMPT-7; `product.md` §3.2). Existing exercises don't change.
- A per-template override and kind-based default rep ranges (`ExerciseKind`) are deferred (§5).
- Verdicts always use the exercise's current scheme.

**A tracking mode can't change once sets exist** (as `exercise.rs` already says). No command changes a mode yet; when one is added it refuses the change with `EngineError::Conflict` (the variant arrives with that command). A domain `ModeMismatch` therefore means stored data is inconsistent, and it is reported as an error, never as a verdict.

**Verdicts are computed on read, never stored.** The user must be able to open any past workout and see whether it was productive, and that answer must stay right after edits, late deload marks, imports of older sessions, scheme changes and rule upgrades. A stored verdict would need invalidating on every one of those; a computed one is correct on the next read. Logging new sessions never changes an old session's verdict, because its baseline is always earlier.
- The `session_verdicts` query loads the session and each entry's baseline, then calls `progression::exercise_verdict`. It returns one result per entry plus the `SessionVerdict` counts.
- An entry whose mode has no rules yet gets its own "unsupported" result instead of failing the whole session.
- Computing on read means an edit, a deload toggle, a scheme change or an `ALGORITHM_VERSION` bump shows up immediately, with no invalidation. Records (DD-14) are different: they are materialized and recomputable.

**Past sessions stay editable** (`product.md` §3.5), so sets can be logged into a finished session.

**Corrections are their own commands** (amended 2026-12-04, PROMPT-5): `EditSet`, `DeleteSet`, `RemoveExercise`, `DeleteSession` and `UpdateExercise`.
- `LogSet` only ever adds, and a correction only touches what exists, so a late retry can't bring back something deleted since. Each command loads the session first, so a deleted one is `NotFound`.
- `EditSet` carries the set's complete new values, not a patch (C-3): an effort or note left out is cleared. The set keeps its ID and position.
- `UpdateExercise` replaces the name and scheme, never the tracking mode.
- Nothing recomputes verdicts, since they are computed on read. Records (DD-14) will be materialized, so once they exist each correction must also recompute the ones it affects.

**Repeating and editing sessions** (amended 2026-12-14, PROMPT-7).
- **`StartSession` can repeat a past session** (W-2): it copies the exercises in order, and the title unless another is given. Sets are never copied, because verdicts would believe sets nobody did. The note, the deload mark and the template aren't copied either. Named templates were rejected for now: they need a new schema and archive version.
- **`EditSession` replaces the title, note and times.** It takes complete new values, as `EditSet` does. The one exception is the end: left out, it stays as it is. The command never finishes or reopens a session, so an end for an unfinished one is refused. Both times change in one step, since moving them one at a time would reject valid moves. Moving a session can change which one is "last time" for others, and the next read shows it.
- **`FinishSession` can remove entries without sets** (W-4). The app asks for it and names them beforehand; other callers keep the old behaviour. An entry with a note is kept, because a note is something the user wrote.
- **Any unfinished session can be resumed.** Now that a workout can start in the past, an unfinished one isn't always the newest, so there is a query for them.

### DD-16 · The open archive
**Status:** accepted 2026-12-05; implemented 2026-12-13 ([`docs/prompts/PROMPT-6-archive.md`](prompts/PROMPT-6-archive.md), which also gives the rejected options). The format itself is specified in [`docs/archive/README.md`](archive/README.md).

**The format** (principle 4 of `product.md`: your data, in an open format).
- One UTF-8 JSON file, `GymOs <date>.json`, readable in any editor. A zip was rejected for v1: it needs a dependency and can't be read without unpacking.
- It is made for other people's programs, not shaped like the database: RFC 3339 timestamps with the local offset, loads as a decimal string with the unit they were entered in, distances in metres as a decimal string, and lowercase codes. No floats.
- **Versions are strict.** The file says `"format": "gymos-archive"` and an integer `version`. A newer version or an unknown field is refused, because ignoring one would drop data at the next export. So any change, even an optional field, is a new version, and `tests/fixtures/archive_v1.json` is frozen once v1 is released.
- `docs/archive/v1.schema.json` is generated from the DTOs, and a test fails when it is stale.
- **Parsing is validation** (DD-08): decoding runs the domain constructors, and a rejected value names its path (`sessions[3].entries[0].sets[2].reps`), never itself. A file over 64 MiB is refused before it is parsed.
- Exporting the same data twice gives the same bytes, apart from `exportedAt`.

**What is in it.** Every live exercise, session and activity. Deleted data is left out, and so is derived data: verdicts are computed on read, and records (DD-14) will be recomputed after an import.

**Import is one idempotent command.** `ImportArchive` runs in one transaction, so it applies completely or not at all. By ID, each item is:

| Stored here | Result |
|---|---|
| No | Added |
| Yes, identical | Nothing; importing a file twice changes nothing |
| Deleted | Skipped, and counted in the preview. An import never revives a deletion (as DD-15 says of a late retry) |
| Yes, but different | The whole import is refused, naming the first such item. Merging needs per-field clocks, which is sync (M2) |

- Before that, the snapshot must fit together: IDs are unique, every entry's exercise exists and has the entry's mode, and every link names a known session. An entry or set ID that belongs to another session, live or deleted, makes its session a conflict.
- **The preview is a promise.** `preview_import` returns the counts and the first conflict, and `ImportArchive` carries that preview. Everything is checked again inside the write, and if the counts differ by then, the import is refused. Since an import only adds and deletions are final, equal counts mean the same items are added. What an item links to isn't counted: if the session it links to was deleted in between, it is added without the link.
- **What is imported is what was shown.** The shell reads the file once and keeps its contents in Rust until the user confirms, so a file that changes in between changes nothing. Only the latest preview can be imported.
- **An export replaces a file only once it is complete:** it is written to a temporary file in the same folder, synced, then renamed. A link is followed to the file it names, the file's permissions are kept, and a read-only file is refused. On a network drive that can't sync, the export still succeeds.
- **A date needs a four-digit year.** The format can't write any other, and one such run would stop every export, so the shell refuses it when a run is logged or edited.
- **A link to a deleted session is no link.** Deleting a session leaves a watch summary's link to it in place. An export drops that link, because the session isn't in the file, and an import compares both sides without it. Otherwise GymOs could write a file it would refuse to read, or call its own export a conflict.

### DD-17 · Targets and set feedback
**Status:** accepted and implemented 2026-12-14 ([`docs/prompts/PROMPT-7-better-workouts.md`](prompts/PROMPT-7-better-workouts.md), which also gives the rejected options). It implements the "target to beat" and the live feedback of `product.md` §3.2.

**Both are pure rules over the verdict's input** (DD-13): the same baseline (DD-15), scheme and pairing. They are computed on read and never stored.

**The target** (`progression/target.rs`) is double progression over last time's pairable sets:
1. There is none without a baseline, a scheme or a pairable baseline set, in a deload, or for a mode other than weight × reps.
2. **Step:** if every set reached the top of the range, each one adds the increment and aims for the bottom of the range. If any new load would be over the maximum, there is no target.
3. **Hold:** otherwise every set keeps its load. A set below the top of the range aims for one more rep, and the others repeat their reps.

- **A step in the other unit** keeps the unit of last time's set. The increment is converted and rounded to the nearest 0.25, and is never below 0.25 (W-7): +5 lb on 100 kg is 102.25 kg. An exact conversion gives loads no plates make.
- **The next target depends on the set type,** because a top set pairs first. The query returns one for each pairable type, and the form shows the one for the type selected.
- **Hitting every target makes the verdict `Progressed`,** and a property test checks it. The one exception comes from the verdict's kg/lb tolerance: if last time mixed units and the step is at most 0.5% of the new load, the heaviest set can change unit. The verdict then takes the two loads for the same one, and since a step drops reps, it reads as `Regressed`. For example, 300 kg and 661.5 lb with a 2.5 lb step.
- `TARGET_VERSION` is separate from `ALGORITHM_VERSION` (W-8), because a new target rule changes no verdict. The card shows it with the explanation.

**Feedback on a set** (`progression/feedback.rs`) compares each pairable set with its pair. The first rule that matches wins, and loads use the 0.5% kg/lb tolerance:

| # | Compared with its pair | Result |
|---|---|---|
| 1 | Same load, different reps | More reps beat |
| 2 | Same reps, different load | More load beats |
| 3 | Same load and reps, both rated | Easier beats, harder is below, otherwise matched |
| 4 | Same load and reps, not both rated | Matched |
| 5 | A load above last time's top pairable load, with at least the scheme's fewest reps | Beat |
| 6 | Anything else | The exact e1RM decides. Above the 12-rep cap, counting reps in reserve, there is no comparison |
| 7 | Whatever rules 1 to 6 say: at least the load and the reps of its step target | Beat |

- **Rule 7 was added after the review** (decided 2026-12-14), so it isn't in PROMPT-7 §5.3. After 100 × 8 and 90 × 8 the target is 102.5 × 6 and 92.5 × 6. Rule 5 only looks at the heaviest load, so the second set's lower e1RM (114 → 111 kg) read as "below" for doing exactly what was asked. A property test checks that hitting a target is never below. Here loads compare exactly: with the tolerance, last time's load in the other unit could pass for a small step.
- A set with no pair has no label, and neither has a warm-up, a drop or a back-off. A deload has none at all: it is meant to be lighter, so "below" would only be noise.
- **The verdict is still the judge.** It looks at all sets together, so it can disagree with one set's label. For example, rating a set that was unrated last time is "matched" here, but can raise the e1RM and read as `Progressed`. Neither is changed to agree with the other.
- **Labels can move.** A later top set takes the top pair, which re-pairs the sets before it.

**On the card.** Rust sends the numbers and the UI writes the sentences (`session/guideSentences.ts`). "Below" is information: no red and no exclamation marks (`product.md` §1.2.6).
- **"Log 100 kg × 8" logs a set that hit its target** (W-5). Pressing a button that names the numbers confirms them. The reps field is never filled in, because pressing Enter out of habit would log reps nobody did.
- The button waits until the card has been read again after each set. It ignores a double-click, a held key and a second press within half a second. While the form holds another set (reps, a rating or a different load), it is held back, because pressing it would drop what was typed. Its retry key includes the set's number, so two identical sets are two sets and a retry of one stays one.
- **A set's type and rating are said each time.** The form goes back to a working set without a rating after each one, so a warm-up's type or an RPE is never recorded for the next set by accident.
- A new set's load starts at the next target's load (W-6), then falls back to the previous set's and last time's. A load the user typed always wins.
- If the guide can't be read, sets can still be logged.

### DD-18 · Records and medals
**Status:** accepted and implemented 2026-12-15 ([`docs/prompts/PROMPT-8-records-medals-dashboard.md`](prompts/PROMPT-8-records-medals-dashboard.md), PR 8a, which also gives the rejected options). It implements the records of `product.md` §3.5 for weight × reps, runs and training as a whole.

**Computed on read, within a measured budget** (R-2). The domain ranks (`records/`), the engine reads the history in a fixed number of statements (`ReadTx::training_history`, `activities`) and nothing is stored. The budget is a release build on ten years of data (2,000 sessions, 40,000 sets, one workout in ten in pounds, 3,000 runs): the whole board in at most **100 ms**, one open card's medals in at most **20 ms**, as the 95th percentile of 50 runs. Measured on 2026-12-15 on the owner's Mac: **69.6 ms** and **10.4 ms**. The script is a test you run yourself, not a CI gate (`cargo test --release -p gymos-store --test records_budget -- --ignored --nocapture`). Meeting it took three changes:
- The lookup of one exercise's sessions used `EXISTS`, which walked that exercise's entries again for every session (195 ms). `IN` reads them once (0.5 ms). It also made `entry_guide` 40 times faster.
- The full history read is driven from `session_entries_by_session`, so its rows come out nearly in order instead of through a sort of every set (33 → 17 ms).
- Ranking with mixed kg and lb scans from the top, since the tolerance makes "beats" non-transitive. The scan now skips any stretch of the board whose lowest exact value is at least the new one's: beating needs a strictly greater exact value, so nothing there can be beaten. Every decision is still `Quantity::outranks`, and a property test checks the result against the plain scan.

**Ranking** (`records/rank.rs`, §5.1). Attempts enter one at a time, in date order. Each goes directly above the first attempt it beats, or at the end. A tie ranks below the earlier attempt. The board is never sorted with the tolerant comparison, because it isn't transitive. In one unit the board is in exact order, so the place is found by binary search.

**Medals** (R-3, R-4, R-11). Entering at place 1, 2 or 3 *above an earlier attempt* earns gold, silver or bronze, so a first result earns nothing ("First result"). A medal is what the attempt was worth on its day, and the board is today's order, so 3rd today can carry a gold ("Earned"). Medals follow the data: adding a forgotten heavier workout recomputes later medals.
- **Medal families:** heaviest load (which is also the 1-rep max) and e1RM per exercise, every run category, and overall session volume and sessions in a month. Rep maxes for 2–20 reps and an exercise's set and session volume are **mentions**: ranked and kept, never counted, and named once per session at the highest rep count beaten. The training-week streak is a **fact**, with no medal and no warning.
- **One attempt per session per category.** The best set holds it, and the first holds a tie. Warm-ups don't count; deload sets do.
- **The e1RM uses the reps done** (R-7), up to 12, and ignores RPE and RIR, so rating an old set can never create a PR.
- **Runs** rank their full elapsed time at a standard distance, for a run from 0.5% under to 5% over it (R-5); road and treadmill apart, and a run with no environment counts as road (R-6).
- **Weeks start on Monday** in the time zone each workout was logged in. The current week, month or streak, and a session in progress, are not settled: the UI says "so far", and they earn no counted medal yet.
- `RECORDS_VERSION` is separate from `ALGORITHM_VERSION`, because a new record rule changes no verdict.

**The board counts finished sessions only.** A session in progress shows what it *would* earn now, in `medals_of_sessions` and the entry guide.

---

## 4. Target repository layout

```
GymOs/
├─ Cargo.toml                 # workspace
├─ rust-toolchain.toml
├─ deny.toml                  # cargo-deny policy
├─ crates/
│  ├─ gymos-domain/           # pure business logic
│  ├─ gymos-engine/           # GymOs struct, commands/queries, repository traits
│  ├─ gymos-store/            # rusqlite implementation + migrations
│  ├─ gymos-archive/          # the open archive format: bytes ⇄ domain values
│  └─ gymos-testkit/          # dev-only: in-memory fakes, builders, contract scenarios
├─ apps/
│  └─ desktop/
│     ├─ src-tauri/           # gymos-desktop crate (Tauri shell, IPC commands)
│     ├─ src/                 # React + TS UI
│     ├─ package.json
│     └─ vite.config.ts
├─ docs/
│  ├─ design.md               # this file
│  ├─ product.md              # product definition (what GymOs does)
│  ├─ archive/                # the archive format's specification and JSON Schema
│  ├─ prompts/                # implementation handoffs, one per PR
│  ├─ research/               # spikes behind the decisions here
│  └─ adr/
├─ .github/workflows/
├─ LICENSE  README.md  .editorconfig  .gitattributes  .gitignore
```

Small deviations are fine if the official Tauri scaffold prefers them.

## 5. Deferred decisions

| Item | When |
|---|---|
| Code signing and macOS notarization | Distribution decision |
| Distribution and installers | Before the first public release |
| Multi-device sync (topology, protocol) | After desktop M1 |
| Phone app (Tauri mobile vs UniFFI + native) | Final milestone |
| Leptos UI | Possible v2 only |
| OWASP ASVS pass | Once real features exist |
| Overload signals for bodyweight modes (DD-13) | After the body-weight measurement model |
| Weight-dependent 1RM formula as a new `ALGORITHM_VERSION` | Only if peer-reviewed evidence holds up |
| Milestones and achievements beyond records (DD-14) | After M1, checked against the no-dark-patterns principle (§1.2.6) |
| Per-exercise unit override (D10) | With the exercise catalog |
| Jaccard session matching and a user-picked baseline (DD-15) | When template-less baselines prove too coarse; needs a versioned threshold and golden tests |
| Per-template scheme override and kind-based default rep ranges (DD-15) | With templates and an `ExerciseKind` |
| Sync outbox table (DD-15) | With multi-device sync (M2) |
| Detecting a reused `CommandId` with a different payload (DD-15) | When importers or sync first replay commands from outside the app |
| Upgrading to Tauri 3 (DD-02) | Once Tauri 3 is stable; with `tauri-specta` support for it |
| Mobile crate types (`staticlib`, `cdylib`) and the `_lib` crate name for `gymos-desktop` (DD-02) | Phone milestone |
| Derived values (e1RM, volume) in the user's preferred unit; today e1RM uses the unit of the session's best set and volume is kg·reps (DD-05) | With the profile's unit preferences |
| TypeScript 7 for the UI (DD-05) | Once typescript-eslint supports it |
| `tauri-specta` 2.0 stable (DD-05) | When it is released; until then exact RC pins |

## 6. Open questions (decide at scaffold or schema time)

1. ~~**Type generation:** specta vs ts-rs.~~ **Resolved 2026-11-25:** `tauri-specta`, after the T-3 spike (DD-05).
2. ~~**Sync-ready columns in schema v1.**~~ **Resolved 2026-11-16:** they ship in schema v1 (DD-04).
3. **UI libraries:** component kit (shadcn/ui?) and data fetching over IPC (TanStack Query?). Still open: the walking skeleton uses neither, and the charts PR decides with real data (PROMPT-4 T-9).
4. ~~**Command model.**~~ **Resolved 2026-11-16:** `Command` + `CommandId` idempotency from day one; the outbox table comes with sync (DD-15).
5. **Timeline:** re-plan M1 after the scaffold, based on actual Rust velocity.
6. **Session-level overload boolean (DD-13):** the spec only gives counts ("4 of 6 exercises progressed"). If a single session yes/no is wanted, define it explicitly, for example "at least one exercise progressed and none regressed". This is a product decision, not something the engine infers. Until then, `SessionVerdict` holds counts only.
7. ~~**Indoor vs outdoor records (DD-14).**~~ **Resolved 2026-12-14** (PROMPT-8 R-6): two lists, road and treadmill, and a run with no environment counts as road, since a treadmill's distance is the machine's estimate (DD-18).