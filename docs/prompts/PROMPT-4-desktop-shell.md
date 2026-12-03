# Handoff: the desktop shell walking skeleton (DD-02, DD-05, DD-06, DD-07, DD-11)

**Date:** 2026-11-23 · **Owner:** Alejandro · **For:** the implementing agent
**Branch:** `feat/desktop-shell` off `main` (at `57096ab`, PR #15 merged) · **Size:** two PRs, 4a and 4b (§4 T-1), about 6–8 commits each
**Status:** ready. The owner settled every §4 decision on 2026-11-23, all as recommended. T-3 still starts with its half-day spike, and its pass/fail criteria decide between `tauri-specta` and `ts-rs`.

---

## 1. Why this PR, and why now

The kernel is done for now:
- the domain rules (PR #11);
- the engine with commands, `last_time` and `session_verdicts` (PR #12);
- a real SQLite store with migrations, backups and replay-safe commands (PR #15);
- 302 green tests.

But `apps/desktop/src` and `apps/desktop/src-tauri` are empty directories. Nothing can be run, demoed or used.

This PR builds a **walking skeleton**: the thinnest slice that runs through every layer. You create an exercise, log a session, finish it, and see whether you progressed since last time, in a real Tauri window on Windows and macOS, persisted in SQLite.

**Why the shell before the records engine** (agreed 2026-11-23; this reverses PROMPT-3 §10's order):
- **The biggest unknowns are now in integration, not in logic:**
  - Tauri 2 on both OSes;
  - IPC, capabilities and CSP;
  - generating TypeScript types from Rust (design.md open question 1);
  - `spawn_blocking` around the `Mutex`-backed store;
  - the app-build and UI CI jobs from DD-11.

  Records are pure domain rules, the kind of work PRs #11 and #12 already proved. Wiring every layer together early (Cockburn's walking skeleton, the Pragmatic Programmer's tracer bullets) is cheaper than finding an IPC or error-mapping mistake after more kernel is built on top of it.
- **Real logs settle open questions.** DD-13 defers the cross-unit tolerance "until it shows up in real logs". The records PR has three open questions (§10). The owner logging his own training answers them better than more analysis.
- **Portfolio (design.md §1).** A running app is the artifact that gets shown.

**Alternatives considered:**
- **The records PR first** (the old order). It deepens the kernel while the riskiest unknowns stay open.
- **The full M1 UI.** Charts, templates and every tracking mode at once are too much for one ticket; the skeleton proves the wiring first.

## 2. Before you start

1. **Prerequisite:** PR #15 is merged into `main` (`57096ab`).
2. **Decisions:** every §4 decision must be marked *Decided*. If one isn't, stop and ask.
3. Read, in order:
   - `docs/design.md`:
     - DD-02, DD-03 (including "Port shapes"), DD-04 (including "Implemented"), DD-05, DD-06, DD-07, DD-09, DD-10, DD-11, DD-15;
     - §5 "Deferred decisions" and §6 "Open questions" 1 and 3.
   - `docs/research/kernel-architecture.md` §4.1, §5.2, §5.5, §5.6, §6.6, §7, §9. This is a local research note and is not tracked in git (`.gitignore`).
   - `docs/prompts/PROMPT-3-sqlite-store.md` §6 and §8: the same engineering rules apply here.
   - The engine's public API: `crates/gymos-engine/src/{lib,gymos,command,error}.rs`, `commands/*.rs`, `queries/*.rs`.
   - The store's public API: `crates/gymos-store/src/{lib,open,error}.rs`.
   - The testkit: `gym.rs` (`TestGym<S>`), `stories.rs`, and `gymos-store/tests/support/sqlite.rs` (`Shared`).
4. Run `cargo test --workspace` and confirm it's green: **302 tests** before you start.
5. **Toolchain check.** This machine had **Node 21** (end-of-life) and **no pnpm** on 2026-11-23. Install the versions T-9 decides before writing UI code.
6. **Don't commit, push or open PRs.** The owner does that. §8 describes the intended commit boundaries, so keep each step self-contained and green.

## 3. Scope

### In

**PR 4a: the Rust shell** (no UI beyond a placeholder page)
- **Engine read queries** the UI needs (T-6). This means new `ReadTx` methods, the fake, SQLite and contract scenarios.
- **`gymos-desktop`** at `apps/desktop/src-tauri`, as a workspace member:
  - `Desktop: Ports` and `type App = GymOs<Desktop>`;
  - the `lib.rs` + `main.rs` split (mobile-ready, kernel-architecture §6.6).
- **Adapters:** `SystemClock`, with the real local UTC offset (T-5), and `UuidV7`. These are the only real clock and random-number source in the workspace.
- **Startup:**
  - resolve the app-data directory;
  - pass `StoreConfig { <data dir>/gymos.db, backup label from the clock }`;
  - open the store;
  - show an open failure as a readable state, not a panic (T-8).
- **IPC DTOs and errors:**
  - DTOs with `TryFrom` into domain values; that conversion *is* the validation boundary (DD-08);
  - `IpcError { code, message }` with a stable code list (T-7);
  - full detail logged locally (T-10).
- **About 11 thin commands** (§6.3), each one engine call wrapped in `spawn_blocking`.
- **Type generation** (T-3): bindings exported to `apps/desktop/src/bindings.ts`, with a drift check.
- **Security baseline** (T-11): strict CSP, least-privilege capabilities, no plugins with JS permissions.
- **CI:** the app compiles on Windows and macOS; clippy covers the new crate (T-12).

**PR 4b: the UI**
- Vite + React + TypeScript (strict) in `apps/desktop/`, with pnpm and a pinned Node (T-9).
- **One flow:**
  - an exercise list and "new exercise" (weight × reps only, T-6);
  - start a session, add an exercise, log sets (load, unit, reps, optional RPE or RIR);
  - mark the session as a deload, finish it;
  - **the verdict panel**: verdict, every signal as a sentence, the baseline session;
  - a history list of past sessions that opens each one's verdicts.
- **Retry:** each UI action generates a `CommandId` and reuses it on retry, so S-7 replays are visible.
- **Tests** (T-13): Vitest + React Testing Library with mocked IPC, and one Playwright smoke test against mocked IPC.
- **CI:** ESLint, `tsc`, Vitest, Playwright, the type-drift check and `pnpm audit` (DD-11).
- **Housekeeping:** Dependabot for npm; the runbook gets "run the app"; DD amendments (§9).

### Out
- Charts, records, correction commands (edit or delete), templates UI, activities, measurements, the profile, and export/import (§10).
- UI forms for tracking modes other than weight × reps. The **DTOs cover every mode**; only the forms are limited.
- Installers, bundles, code signing and notarization (design.md §5). CI builds with `--no-bundle`.
- The Tauri WebDriver end-to-end test (T-13). It gets its own ticket.
- `xtask check-arch`. `xtask` only gains what T-3 needs.
- Visual design work. Plain, readable, accessible HTML is enough; the component-kit choice (open question 3) waits for the charts PR.

## 4. Decisions (owner to settle)

Each decision lists options and a recommendation. Replace *Proposed* with *Decided: X* before handoff.

### T-1. One PR or two · *Decided: A (2026-11-23)*
| Option | Shape | Trade-off |
|---|---|---|
| **A. 4a Rust shell, then 4b UI** *(recommended)* | 4a ships the crate, the commands, the bindings and the Windows/macOS build behind a static placeholder page. 4b adds Vite/React and the UI CI jobs. | Each PR stays inside DD-10's 3–8 commits, and 4a is reviewable as pure Rust. The placeholder is a few lines of HTML that 4b deletes. |
| B. One PR | Everything at once. | About 15 commits and two toolchains in one review. |

### T-2. Tauri major version · *Decided: A (2026-11-23)*
On 2026-11-23, crates.io's latest `tauri` is **3.0.0-alpha.6**. The latest stable is **2.12.7** (`tauri-build` 2.7.6; requires Rust 1.90, and the repo pins 1.100).

| Option | Trade-off |
|---|---|
| **A. Tauri 2.x stable, as DD-02 says** *(recommended)* | Stable, documented, and supported by `tauri-specta` (which requires `tauri = "2"`). Upgrading to 3 becomes its own ticket once 3 is stable. |
| B. Tauri 3 alpha | Alpha API churn on top of first-time integration, and `tauri-specta` doesn't target it. |

### T-3. Generating TypeScript types (open question 1) · *Decided: A, after a spike (2026-11-23)*
| Option | Shape | Trade-off |
|---|---|---|
| **A. `tauri-specta` + `specta` + `specta-typescript`, exact pins** *(recommended, kernel-architecture §5.5)* | Generates the **command signatures** as well as the types, so a renamed command or argument fails `tsc`. On 2026-11-23: `tauri-specta =2.0.0-rc.29`, which itself pins `specta =2.0.0-rc.28`, and `specta-typescript 0.0.15`. | The strongest "UI can't drift" (DD-05). It is a **release candidate** and has been for a long time, and its exact pins mean upgrades are manual. |
| B. `ts-rs` 12.0.1 (stable) + hand-written `invoke` wrappers | Generates types only. One `commands.ts` wraps `invoke`, and a Rust test asserts that the list of registered commands matches it. | Stable and simple. A wrapper can still get an argument name wrong; only the list of command names is checked. |
| C. Hand-written TypeScript | No generation. | Contradicts DD-05. |

**Spike first, and time-box it to half a day.** A passes only if all of these hold, otherwise use B:
1. It builds with `-D warnings` on Tauri 2.12.
2. `Result<T, IpcError>` comes out as a typed error union in TypeScript.
3. Tagged enums such as `SetMetricsDto` export as discriminated unions.
4. Exporting is deterministic (two runs, identical bytes).
5. Its dependencies' licenses pass `cargo deny`.

Record the outcome in DD-05.

**Drift check, either way:** an ignored-by-default test (or a `cargo xtask gen-types` command) rewrites `apps/desktop/src/bindings.ts`, and CI runs it followed by `git diff --exit-code` (kernel-architecture §7).

### T-4. App identifier and data location · *Decided: `io.github.alejandroad.gymos` (2026-11-23)*
The Tauri `identifier` (reverse-DNS) decides the OS app-data directory, so **changing it later strands every user's database**. It is fixed now.
- **The identifier:** `io.github.alejandroad.gymos`, a domain the owner controls through GitHub. Never change it without a data-migration plan.
- **The database:** `<app_data_dir>/gymos.db`, resolved by Tauri's path API in the shell and passed in as `StoreConfig` (DD-04; the store reads no paths).
- **The backup label:** the clock's UTC time as `YYYY-MM-DDTHH-MM-SSZ`, which `StoreConfig`'s label check accepts.

### T-5. Where the local UTC offset comes from · *Decided: A (2026-11-23)*
`Clock::now()` returns a `Timestamp` with the user's offset (DD-04: UTC plus the original offset). Rust's `std` can't read the local offset.

| Option | Trade-off |
|---|---|
| **A. `jiff`** (`Zoned::now().offset()`) *(recommended)* | Reads the OS time zone database correctly on Windows and macOS, including from a multi-threaded process. Dual MIT/Unlicense. Shell-only. |
| B. `chrono::Local` | Works, but it's a heavier and older API. |
| C. `time::UtcOffset::current_local_offset` | On Unix-like systems it refuses to work in a multi-threaded process (and Tauri is one) unless an "unsound" opt-in is enabled. |
| D. Always UTC (offset 0) | No dependency, but it breaks DD-04's "Monday's session stays Monday". |

Whichever is chosen, `SystemClock` is the **only** place it appears:
- Add the library's "now" functions (for `jiff`: `jiff::Zoned::now` and `jiff::Timestamp::now`) and `uuid::Uuid::now_v7` to `disallowed-methods` in `clippy.toml`.
- The two adapters opt out with one `#[expect(clippy::disallowed_methods, reason = …)]` each.

The escape hatches stay greppable, as clippy.toml already intends for `SystemTime::now`.

### T-6. The engine queries the UI needs · *Decided: A (2026-11-23)*
Today the engine can read only one exercise by ID, `last_time` and `session_verdicts`. A UI can't list anything.

| Option | Shape | Trade-off |
|---|---|---|
| **A. Three read queries** *(recommended)* | `GymOs::exercises() -> Vec<Exercise>` (live, ordered by name then ID); `GymOs::session(id) -> Session`; `GymOs::sessions_before(cursor: Option<(Timestamp, SessionId)>, limit: u16) -> Vec<SessionHeader>`, newest first. `ReadTx` gains `exercises()` and `sessions_page(…)`, with the fake, SQLite and new contract scenarios. | **Keyset pagination**, not offset, so the page is stable while new sessions are logged, and it uses the existing `sessions(started_utc_ms, id)` index. These are the queries charts and history will need anyway. |
| B. Only `exercises()` and `session(id)` | The UI remembers session IDs itself. | History disappears when the app restarts. |

The UI forms are **weight × reps only** in this PR. The DTOs, the engine and the store already handle all eight modes.

### T-7. IPC conventions and error codes · *Decided: A (2026-11-23)*
**DTO rules:**
- **Shape:**
  - JSON fields in camelCase (`serde(rename_all = "camelCase")`);
  - IDs as UUID strings;
  - enums as tagged unions (`{ "mode": "weightReps", "load": …, "reps": … }`).
- **No floats in either direction:**
  - loads as `{ hundredths: number, unit: "kg" | "lb" }`;
  - timestamps as `{ utcMs: number, offsetMin: number }`.
- **No integer above 2^53 (about 9.0e15) crosses as a JavaScript number.** A load's `Mass` in nanograms fits (at most 1e15 for 1000 kg). `Volume` (i128) doesn't, and an e1RM's bound depends on the RPE adjustment, so don't rely on it. Values the UI only *displays* (e1RM, volume) cross as **decimal strings formatted in Rust**, such as `"126.67"`, with their unit. Formatting lives in one place, and exactness stays in Rust (D10). Note that `specta-typescript` refuses 64-bit and wider integers by default, which is good, so keep that setting.
- **The caller makes the `CommandId`.** The UI generates one with `crypto.randomUUID()` per user action and **reuses it on retry** (DD-15, S-7).
- **Validation:** `TryFrom<Dto>` runs the domain constructors, so every rejection is an `INVALID_INPUT` naming the field.

**Error codes:** `IpcError { code: ErrorCode, message: String, field: Option<String> }`. The message is a generic English sentence, never an internal detail; the full error goes to the log (DD-07).

| `ErrorCode` | From |
|---|---|
| `INVALID_INPUT` | A DTO the domain constructors reject (`field` set) |
| `EXERCISE_NOT_FOUND`, `SESSION_NOT_FOUND`, `ENTRY_NOT_FOUND` | `EngineError::NotFound(Missing::…)` |
| `ENDS_BEFORE_START`, `MODE_MISMATCH`, `DUPLICATE_ENTRY` | `EngineError::Domain(DomainError::Session(…))` |
| `DATA_INCONSISTENT` | `EngineError::Domain(DomainError::Verdict(…))` (stored data is inconsistent, D-4) |
| `DATA_CORRUPT` | `RepoError::Corrupt` (the UI can offer "restore a backup") |
| `STORAGE_FAILED` | `RepoError::Backend` |
| `SCHEMA_TOO_NEW`, `STORE_UNAVAILABLE` | Startup: `OpenError::NewerSchema`, any other `OpenError` (T-8) |
| `INTERNAL` | A `spawn_blocking` join error (a panic in the kernel) |

The mapping is an exhaustive `match` with **no `_` arm on any engine or domain enum**, so a new variant can't compile until it has a code. A test constructs every variant.

### T-8. A database that can't be opened · *Decided: A (2026-11-23)*
| Option | Trade-off |
|---|---|
| **A. The app starts in a "store unavailable" state** *(recommended)* | Managed state is `enum Backend { Ready(Arc<App>), Unavailable(IpcError) }`. Every command returns the stored error, and a `startup_status` command lets the UI show a readable screen: "This database was created by a newer GymOs (schema 2; this build supports 1)", with the database path and the backup folder. Meets DD-04's "refused with a readable error". |
| B. Show a native dialog and exit | Simpler, but nothing can be inspected and the UI path for errors isn't exercised. |

### T-9. Frontend toolchain · *Decided: A (2026-11-23)*
- **pnpm** (DD-11 already names `pnpm audit`).
- **Node:** the current **Active LTS** at implementation time, pinned in `.nvmrc` and `package.json` (`engines` and `packageManager`). Confirm the exact version then; don't use 21.
- **Vite + React + TypeScript** with `strict`, `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes`.
- **ESLint** (flat config, `typescript-eslint`, `react-hooks`). The lockfile is committed.
- **No component kit and no TanStack Query in this PR.** Open question 3 stays open until the charts PR, when there's real data to choose with. A small typed client module wraps the generated bindings.

### T-10. Logging · *Decided: A (2026-11-23)*
| Option | Trade-off |
|---|---|
| **A. `tauri-plugin-log`, used from Rust only** *(recommended)* | Writes to the OS log directory and rotates. Grant **no** JavaScript permission for it, so the UI can't write to the log. |
| B. `tracing` + `tracing-appender` | More control and more wiring. |
| C. No logging | Breaks DD-07's "full detail is logged locally". |

Never log set values or notes above `debug`. Log error codes, IDs and internal detail.

### T-11. Security baseline (DD-06, OWASP) · *Decided: as listed (2026-11-23)*
Verify every key against the Tauri 2 security docs at implementation time.
- **CSP** in `tauri.conf.json`: `default-src 'self'`, no `unsafe-inline` or `unsafe-eval` for scripts, `object-src 'none'`, `base-uri 'none'`, `frame-ancestors 'none'`, and `connect-src` limited to Tauri's IPC origins. No remote content.
- **Commands need a permission.** Declare the app's commands in an app manifest (`tauri_build` attributes) so each one needs an explicit permission. `capabilities/default.json` grants the main window exactly the §6.3 commands and the smallest `core:` set the window actually needs.
- `app.security.freezePrototype: true` and `withGlobalTauri: false`. Devtools in debug builds only.
- **No plugins that grant JavaScript permissions** (no `fs`, `shell`, `http` or `dialog` from the web view).
- The isolation pattern is deferred, since there are no third-party scripts. Note it in DD-06.

### T-12. CI on Linux now compiles Tauri · *Decided: A (2026-11-23)*
`clippy --workspace` runs on Ubuntu, and Tauri on Linux needs WebKitGTK system packages. Tauri's `generate_context!` also needs `frontendDist` to exist at compile time.

| Option | Trade-off |
|---|---|
| **A. Install Tauri's Linux prerequisites in the lint job; build the frontend (4b) or keep the placeholder page (4a) before any job that compiles `gymos-desktop`** *(recommended)* | Lint stays where it is and Linux keeps compiling, which keeps the path open. Costs about a minute of apt time, so cache it. |
| B. Exclude `gymos-desktop` from Linux jobs and lint it on macOS | Saves time, but a macOS runner costs more and Linux breakage goes unseen. |

Also:
- New **app-build** job (Windows and macOS): `pnpm tauri build --debug --no-bundle`. In 4a, `cargo build -p gymos-desktop` against the placeholder.
- The `.githooks/pre-commit` build step must still pass locally, so document the frontend build in the runbook.
- `deny.toml`: add the new wrappers for `tauri` (`tauri-specta`, `tauri-plugin-log`) and **expect new licenses** in the Tauri tree. MPL-2.0 is likely; `option-ext` through `dirs` is a common one. **Each new license or exception needs the owner's approval: stop and ask; don't add it yourself** (PROMPT-3 §8).

### T-13. Frontend tests now · *Decided: A (2026-11-23)*
| Option | Trade-off |
|---|---|
| **A. Vitest + React Testing Library (mocked IPC), plus one Playwright smoke test against mocked IPC; WebDriver end-to-end later** *(recommended)* | Covers DD-09's component and mocked-IPC layers. `tauri-driver` only runs on Windows (there is no WKWebView driver on macOS), so the end-to-end test is its own ticket with the manual macOS checklist. |
| B. Everything in DD-09 option (c) now | The end-to-end setup is a project of its own and would double this PR. |

## 5. Target layout

```
Cargo.toml                         members += "apps/desktop/src-tauri" (+ "xtask" if T-3 uses it)
.gitattributes                     + *.sqlite binary
.github/dependabot.yml             + npm ecosystem (4b)
.github/workflows/ci.yml           + Linux Tauri prereqs, app-build (Win/macOS), ui job, type-drift job
crates/gymos-engine/src/queries/   + exercises.rs, sessions.rs                       (T-6)
crates/gymos-store/src/rows/       + list queries; tests/contract.rs runs the new scenarios
crates/gymos-testkit/src/          + scenarios for the new ReadTx methods; FakeStore impls
apps/desktop/
├─ package.json  pnpm-lock.yaml  .nvmrc  vite.config.ts  tsconfig.json  eslint.config.js  (4b)
├─ index.html                      (4b; in 4a, a static placeholder in frontendDist)
├─ src/                            React app (4b)
│  ├─ bindings.ts                  GENERATED (T-3), committed, drift-checked
│  ├─ ipc.ts                       typed client: commandId per action, retry reuses it
│  ├─ errors.ts                    ErrorCode → message (switch on code, never on message text)
│  ├─ screens/{Exercises,Session,History,Unavailable}.tsx
│  └─ verdict/                     Signal → sentence ("+1 rep at 100 kg on set 2 (8→9)")
└─ src-tauri/                      gymos-desktop
   ├─ Cargo.toml  build.rs  tauri.conf.json  capabilities/default.json
   ├─ src/
   │  ├─ main.rs                   one line: gymos_desktop::run()
   │  ├─ lib.rs                    run(): builder, state, commands, log plugin
   │  ├─ state.rs                  Desktop: Ports, App, Backend::{Ready, Unavailable}, startup
   │  ├─ adapters.rs  adapters/{clock,ids}.rs   SystemClock (T-5), UuidV7
   │  ├─ dto.rs  dto/{ids,units,time,sets,exercise,session,verdict}.rs
   │  ├─ error.rs                  ErrorCode, IpcError, From<EngineError>, From<OpenError>
   │  ├─ handlers.rs  handlers/*.rs  plain fns generic over P: Ports; one engine call each
   │  ├─ commands.rs               #[tauri::command] async wrappers: spawn_blocking → handler
   │  └─ bindings.rs               exports TS (T-3)
   └─ tests/{ipc_mapping,dto,handlers,adapters,startup,bindings}.rs
```

## 6. Design: what you must follow

### 6.1 Boundaries
- `gymos-desktop` depends on all three kernel crates. **No kernel crate gains `serde`, `specta` or `tauri`** (kernel-architecture §5.5): DTOs live in the shell. The wasm32 check on domain and engine must stay green.
- **Only the shell turns on UUID generation.** It enables `uuid`'s `v7` feature, plus whatever RNG feature v7 requires. Feature unification only applies to builds that include the shell; the wasm job builds domain and engine alone, so `getrandom` stays out of it. Verify this.
- **Commands contain no logic** (DD-03, DD-06): deserialize → `TryFrom` → one `GymOs` call → map. Anything more belongs in the engine.

### 6.2 Threads and state
- A Tauri command that isn't `async` runs **on the main thread** and freezes the UI. Every command is therefore `async fn` and runs its handler in `tauri::async_runtime::spawn_blocking` (kernel-architecture §5.2).
- `spawn_blocking` needs a `'static` closure, so managed state holds an `Arc<App>` that each command clones into the closure. **Never `Arc<Mutex<GymOs>>`**: locking already lives inside `SqliteStore` (kernel-architecture §9).
- **Handlers are plain functions generic over `P: Ports`**, so tests drive them with `TestGym`-style ports over `SqliteStore::in_memory()` and need no Tauri runtime.

### 6.3 The commands

| Command | Engine call | Returns |
|---|---|---|
| `startup_status` | none (reads `Backend`) | `Ready` or the `IpcError` (T-8) |
| `list_exercises` | `exercises()` | `ExerciseDto[]` |
| `create_exercise` | `execute(CreateExercise)` | `ExerciseId` |
| `start_session` | `execute(StartSession)` (`started_at: None`, so the shell clock decides) | `SessionId` |
| `add_exercise` | `execute(AddExercise)` | `SessionExerciseId` |
| `log_set` | `execute(LogSet)` | `SetId` |
| `set_deload` | `execute(SetDeload)` | unit |
| `finish_session` | `execute(FinishSession)` (`ended_at: None`) | unit |
| `get_session` | `session(id)` | `SessionDto` |
| `list_sessions` | `sessions_before(cursor, limit)` | `SessionHeaderDto[]` + next cursor |
| `session_verdicts` | `session_verdicts(id)` | `SessionVerdictsDto` |

- Every write command takes a `commandId` from the caller.
- A replayed command returns the original outcome (S-7). The UI test in §7 proves it.

### 6.4 The verdict panel
- The UI renders what the engine computed and **recomputes nothing** (product §1.2.7, DD-13).
- Each `SignalDto` carries its before and after values as formatted strings, plus its set index and direction. `verdict/` turns it into a sentence; the wording lives only there.
- Skipped rules (`E1rmAboveRepCap`) and the algorithm version are shown, so the explanation stays honest.

## 7. Tests: the oracle

The kernel's behaviour is already the oracle. **Don't change an expected value in an existing test.** New tests prove that the shell delivers that behaviour unchanged.

**PR 4a (Rust):**
- **Engine queries (T-6):** new scenarios in `gymos_testkit::scenarios`, run on the fake and on SQLite (in memory and on a file):
  - name order and tie-breaks;
  - tombstoned rows excluded;
  - a keyset page boundary with two sessions at the same `started_at`, where the larger ID comes first, matching DD-15's tie-break;
  - an empty store.
- **`ipc_mapping.rs`:** every `EngineError`, `DomainError`, `SessionError`, `VerdictError`, `Missing`, `RepoError` and `OpenError` variant maps to the code in T-7. The match is exhaustive (no `_`), and no `message` contains the internal detail string.
- **`dto.rs`:**
  - every tracking mode's DTO round-trips to and from `SetMetrics`;
  - each domain constructor's rejection is `INVALID_INPUT` with the right `field`: reps 0, RPE 21, load above 1000 kg, an empty name, an offset out of range;
  - a malformed UUID or an unknown `mode` tag is rejected;
  - no float type appears in any DTO.
- **`handlers.rs`:**
  - the walking skeleton through the handlers over `SqliteStore::in_memory()` matches **golden example A** through the DTOs: `Progressed`, e1RM `"126.67"` → `"130.00"`, volume 2300 → 2400 kg·reps. Check those numbers against `gymos_testkit::stories` before relying on them (PROMPT-2 lesson);
  - a replayed `log_set` with the same `commandId` returns the same `SetId` and writes nothing new.
- **`adapters.rs`:**
  - 10,000 consecutive `UuidV7` IDs are version 7 and strictly increasing. DD-15 breaks `started_at` ties by `SessionId`, so this must hold within one millisecond too;
  - `SystemClock`'s offset is within ±18 h, and two reads never go backwards.
- **`startup.rs`:**
  - a database file at schema 99 yields `Unavailable(SCHEMA_TOO_NEW)` and is left untouched;
  - a fresh directory yields `Ready`;
  - the backup label format passes `StoreConfig`'s check.
- **`bindings.rs`:** exporting twice produces identical bytes, and the committed `bindings.ts` is current.

**PR 4b (UI):**
- **Vitest + RTL with `invoke` mocked:**
  - the log-session flow renders the verdict sentences from a fixture `SessionVerdictsDto`;
  - every `ErrorCode` renders its message, with no raw `message` text from Rust shown;
  - a failed `log_set` retried from the UI **reuses the same `commandId`**;
  - the `Unavailable` screen shows when `startup_status` returns an error.
- **Playwright:** the app shell loads against mocked IPC and a session can be logged end to end.
- **Manual checklist** (in the PR description, run by the owner):
  - **macOS:** `pnpm tauri dev` launches, logs two sessions and shows "Progressed"; restart and history still has them; the database is in the app-data directory.
  - **Windows:** the CI app-build is green.

## 8. Engineering rules (non-negotiable)

PROMPT-3 §8 applies unchanged:
- `/** */` docs, `-D warnings`;
- no `unwrap`, `expect` or `panic` outside tests;
- no `_ =>` on domain or engine enums;
- `#[expect(.., reason)]` for every suppression;
- `BTreeMap` only;
- every public item documented, with `# Errors`;
- edit with the editor tools, not scripted slicing;
- check every number against the oracle.

**Also:**
- **Lessons from PR #15. Write the adversarial tests up front.** A review subagent found four real bugs that PR #15's own tests missed:
  - text that wasn't valid UTF-8;
  - a duplicate ID silently overwriting a row;
  - an ID reused across sessions moving the row;
  - a WAL left by another process.

  For this PR, the equivalents are:
  - malformed or hostile IPC payloads (wrong types, unknown tags, huge numbers, very long strings);
  - a double-clicked button sending the same `commandId` twice at once;
  - a panic inside a handler;
  - a database that's newer or corrupt at startup.
- **Test helpers:** integration-test helpers outside a `#[test]` function still trip the `unwrap` and `panic` lints. Put shared helpers in a `#[path]` support module, as `gymos-store/tests/support/sqlite.rs` does.
- **`main.rs` and `run()` must not `expect()` the Tauri builder** as the template does. Log the error and exit with a nonzero code, with one `#[expect(clippy::exit, reason = …)]`.
- **`print_stdout` / `print_stderr` stay warnings:** use the logger.
- **TypeScript:** `any` is banned (`@typescript-eslint/no-explicit-any`), the UI switches on `code` and never on message text (DD-07), and no `dangerouslySetInnerHTML`.
- **Each new crate or npm package goes in its own `build(...)` commit.** `cargo deny check` and `pnpm audit --prod` must pass. A new license needs the owner's approval (T-12).

**Intended commit boundaries** (one logical change each, about 200 lines or fewer, excluding lockfiles and `bindings.ts`):

*PR 4a*
1. `feat(engine): list exercises and page sessions` (with the testkit scenarios; the testkit part may be its own `test(testkit)` commit)
2. `feat(store): implement the list queries`
3. `build(desktop): scaffold the Tauri shell crate` (workspace member, `tauri.conf.json`, placeholder page, capabilities, `deny.toml` wrappers)
4. `feat(desktop): add the system clock and UUIDv7 adapters`
5. `feat(desktop): map engine errors to IPC codes`
6. `feat(desktop): add IPC DTOs`
7. `feat(desktop): wire startup and commands`
8. `build(desktop): generate TypeScript bindings` (T-3)
9. `ci: build the desktop app on Windows and macOS`

*PR 4b*
1. `build(ui): scaffold Vite, React and TypeScript with pnpm`
2. `feat(ui): add the typed IPC client and error messages`
3. `feat(ui): log a session and show its verdict`
4. `feat(ui): list past sessions`
5. `test(ui): add component and smoke tests`
6. `ci: lint, test and check UI types for drift`
7. `docs: record the shell decisions` (DD-02, DD-05, DD-06, DD-07, DD-11, runbook)

## 9. Definition of done

- [ ] Every §7 test passes. The 302 existing tests still pass, unchanged.
- [ ] `cargo fmt --check`, clippy `-D warnings`, `RUSTDOCFLAGS=-D warnings cargo doc`, `cargo deny check`, and the wasm32 check (domain and engine; `getrandom` absent) all pass.
- [ ] `pnpm lint`, `pnpm typecheck`, `pnpm test`, Playwright, `pnpm audit --prod` and the type-drift check pass in CI.
- [ ] The app builds on Windows and macOS CI. The owner's manual macOS checklist (§7) is done.
- [ ] No kernel crate depends on `serde`, `specta` or `tauri`. No command contains logic beyond one engine call. No `Arc<Mutex<GymOs>>`.
- [ ] The CSP and capabilities match T-11, and the only JavaScript-visible permissions are the §6.3 commands plus the minimal `core:` set.
- [ ] Every §4 decision is implemented as recorded. Docs are amended in their own `docs:` commit:
  - DD-05 (type generation; open question 1 resolved);
  - DD-06 (capabilities, CSP, isolation deferred);
  - DD-07 (the code table);
  - DD-11 (the new CI jobs);
  - DD-02 (stays on Tauri 2; Tauri 3 upgrade deferred, added to §5);
  - the runbook ("run the app", the frontend build before `cargo build`).
- [ ] No changes outside:
  - `apps/desktop`, `xtask`;
  - the T-6 query changes in `crates/gymos-{engine,store,testkit}`;
  - `Cargo.toml` / `Cargo.lock`, `deny.toml` (owner-approved), `clippy.toml` (T-5's disallowed methods);
  - `.github/`, `.gitattributes`, `docs/`.
- [ ] **A self-review:** before handing back each PR, spawn a review subagent with §3–§9 of this prompt. Fix what it confirms, and list what you declined and why.

## 10. After this PR

1. **PR 5, correction commands:** `EditSet`, `DeleteSet`, `RemoveExercise`, `DeleteSession` and `UpdateExercise` (name and scheme).
   - Verdicts are computed on read (DD-15), so these need nothing else today.
   - The schema is ready for them (tombstones and stable IDs, PROMPT-3 S-3).
   - Logging real sessions will need them within days.
2. **PR 6, records + schema v2:** record detection, materialized in the same `write` as each command that affects it. This is also the first real migration: the v1 fixture and backup path from PR #15 get their first real use. Questions to settle first, from PROMPT-3 §10, now with real logs to look at:
   - a `Quantity` for volume;
   - cross-unit records;
   - an added RPE raising the e1RM.
3. **Charts** (DD-05's showcase). Settle open question 3 (component kit and data fetching) there.
4. **Archive export and import** (product M1 "durable local data").
5. **The WebDriver end-to-end test on Windows**, and the manual macOS checklist made permanent (DD-09 option c).
