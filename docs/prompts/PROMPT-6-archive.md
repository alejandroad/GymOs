# Handoff: your data in an open archive (export and import)

**Date:** 2026-12-05 · **Owner:** Alejandro · **For:** the implementing agent, and the subagents it delegates to (§7)
**Branch:** `feat/archive` off `main` (PR #24 merged) · **Size:** two PRs, 6a and 6b (A-1), about 5–7 commits each
**Status:** ready. The owner settled every §4 decision on 2026-12-05, all as recommended, and approved the two dependencies in A-6 and A-9.

---

## 1. The goal, and why now

**Goal:** everything logged in GymOs can be saved to one file the owner keeps elsewhere, and brought back into an empty GymOs with nothing lost or changed.

Since PR #24, real workouts and runs live only in GymOs, on one disk:
- **Pre-migration backups don't protect against losing the disk.** `gymos.db.<time>.bak` sits next to the database and is only written before a schema change.
- **"Your data, in an open format" is a principle** (product §1.2.4: full export at any time, documented and versioned, with full round-trip import). It is also the M1 device-transfer story (old handoff E8, kernel-architecture §4 and §5.5).
- **Records come next (PR 7)** and are materialized. The archive must never contain derived data (product §3.5: records are "never synced and never exported"). Settling that boundary before records exist keeps it simple.

**Alternatives considered:**
- **Records first.** More visible, but a disk failure would still lose everything.
- **Copying `gymos.db`.** It is a full backup, and the runbook now says how. But it isn't documented, versioned or readable outside GymOs, and it carries tombstones and local logs.
- **CSV export.** Useful in a spreadsheet, but lossy (no set types, IDs or provenance) and with no round trip. It is a later, separate feature (§3 Out).

## 2. Before you start

1. **Stop if any §4 decision isn't marked *Decided*.** Ask the owner; don't pick one yourself.
2. **Stop if a needed dependency isn't approved** in A-6 or A-9. Never add one to work around a refusal.
3. Read, in this order. Read what is listed, not whole folders:
   - `docs/design.md`: DD-03, DD-04 (schemas v1–v3, tombstones), DD-06, DD-07, DD-14 (runs), DD-15.
   - `docs/product.md`: §1.2, §3.5, D10.
   - `docs/research/kernel-architecture.md` §4 (the `gymos-archive` crate) and §5.5 (serialization boundaries).
   - `docs/research/domain-model-decisions.md`: the serde boundary, and why text rejects control characters.
   - PROMPT-5 §5–§8. Its engineering rules and review process carry over (§8).
4. Confirm the baseline is green on `main`: **455 Rust tests (5 ignored), 91 Vitest, 4 Playwright.** Use the runbook's "Everything, before opening a PR". If the numbers differ, report it before changing anything.
5. **Never open the owner's real database.** Use `pnpm app:dev`, which has its own data folder (DD-02), and copies of fixtures. The owner's manual check (§6) is the only time real data meets the new build.
6. Don't commit, push or open PRs. The owner does that.

## 3. Scope

### In

**PR 6a: format and kernel**
- A new crate, `gymos-archive`. It owns the archive format, its DTOs and its documentation, and does no I/O: bytes in, domain values out, and back.
- Engine: a read-only snapshot for export, an import preview, and one `ImportArchive` command.
- The archive specification and schema in `docs/archive/`, plus a committed golden archive.

**PR 6b: shell and UI**
- IPC: `export_archive`, `preview_import`, `import_archive`.
- Native save and open dialogs, opened from Rust (A-6). The web view never sees or sends a file path.
- A "Data" screen: export; import with a preview and a confirmation; where the database and its backups are.

### Out
- CSV export, imports from other apps (Strong, Hevy, Garmin), and `raw/` artifacts: these come with importers (E10).
- Merging two diverged databases. That is sync (M2) and needs clocks (A-3).
- Purging tombstones (C-4 deferred it to "with export"). It is its own decision, because deleting data on disk can't be undone. Propose it in §10, don't build it.
- Scheduled or automatic exports, and reminders (no dark patterns, product §1.2.6).
- Encryption and compression.

## 4. Decisions

Each decision lists the recommended option first.

### A-1. One PR or two · *Decided: A (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. 6a format and kernel, then 6b shell and UI** *(recommended)* | The public format gets its own review, as the migration did in 5a. |
| B. One PR | One review, about 12 commits. |

### A-2. The container · *Decided: A (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. One UTF-8 JSON file, `GymOs <date>.json`** *(recommended)* | Readable in any editor, no new dependency, small at personal scale (a few MB for years of training). Raw import artifacts would later need a zip, which is archive v2. |
| B. A zip with `manifest.json` and one `.ndjson` file per entity (the old E8 plan) | Ready for `raw/` and streaming, and has checksums. Needs a zip crate (approval), and can't be read without unpacking. |

### A-3. What import does with data already in the database · *Decided: A (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. Add what's missing, accept what's identical, refuse the whole import if any ID differs** *(recommended)* | Restores into an empty database, and re-importing the same file changes nothing. Never overwrites anything. |
| B. Empty database only | Simplest, but importing a second time fails, even with the same file. |
| C. Merge, newest wins | Needs per-field clocks. That is sync (M2). |

### A-4. A deleted session or run in the target database · *Decided: A (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. Never revive it; skip it and count it in the preview** *(recommended)* | Matches PROMPT-5's rule that a late retry never revives a deletion. Needs a store read that sees tombstones. |
| B. Revive it | Simple (`save_session` already upserts), but an old archive silently undoes deletions. |

### A-5. Encodings inside the archive · *Decided: A (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. Readable and exact** *(recommended)* | Timestamps in RFC 3339 with their offset, at millisecond precision. Loads as a decimal string plus the unit entered (`"102.5"`, `"kg"`). Distances in metres as a decimal string. Durations in whole seconds. Enums as lowercase codes. IDs as UUID strings. No floats anywhere. |
| B. Mirror the database (hundredths, millimetres, `utc_ms` plus offset) | Trivial to map, but hard for anyone else to read, which is the point of an open format. |

### A-6. File dialogs · *Decided: A, dependency approved (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. `tauri-plugin-dialog`, used from Rust only** *(recommended)* | Rust opens the dialog, then reads or writes the file. No JavaScript permission and no path in IPC, so a compromised web view can't name a file. Add it as a `tauri` wrapper in `deny.toml`, like `tauri-plugin-log`. |
| B. The dialog and fs plugins from JavaScript | The usual Tauri recipe, but it grants the web view file-system permissions. |
| C. No dialog: export to a fixed folder | No dependency, but import still has to pick a file. |

### A-7. Format versions and unknown fields · *Decided: A (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. `"format": "gymos-archive"` and an integer `"version"`. Refuse newer versions (`ARCHIVE_TOO_NEW`) and unknown fields. Any change to the format is a new version** *(recommended)* | Strict and predictable: a newer GymOs never writes a file an older one misreads. Older versions are upgraded on read. |
| B. Ignore unknown fields | More forgiving, but data the reader doesn't understand is dropped silently on the next export. |

### A-8. Size and safety limits on import · *Decided: A (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. Refuse files over 64 MiB before parsing. Read with `serde_json`'s default nesting limit. Validate everything before writing anything** *(recommended)* | Bounded memory. A hostile file can't partly apply. |
| B. Stream without a limit | Nothing personal-scale needs it. |

### A-9. The published schema · *Decided: A, dependency approved (2026-12-05)*
| Option | Trade-off |
|---|---|
| **A. Generate `docs/archive/v1.schema.json` from the DTOs with `schemars`, and check it for drift like `bindings.ts`** *(recommended)* | One source of truth, so the schema can't disagree with the code. |
| B. Write the schema by hand | No dependency, but nothing keeps it in step with the code. |

## 5. Design: what you must follow

**Boundaries (DD-03, kernel-architecture §5.5)**
- `gymos-archive` depends on `gymos-domain` and `serde`/`serde_json` (plus `schemars` if A-9 = A). It doesn't depend on `gymos-engine`, `gymos-store` or Tauri. Add its edge to the root `Cargo.toml` comment, and to `deny.toml` if a ban applies.
- No domain or engine type derives `serde`. Archive DTOs convert with `From` and `TryFrom`, and `TryFrom` runs the domain constructors, so parsing is validation (DD-08).
- A rejected value names its path, such as `sessions[3].entries[0].sets[2].reps`. The path crosses IPC as `INVALID_INPUT`'s `field`. Never echo the value (S-5, T-10).
- Export is deterministic: entities sorted by ID, and fields in a fixed order. Two exports of the same data differ only in `exportedAt`.

**Engine**
- `GymOs::export_snapshot()`: one `store.read`, every live exercise, session (with entries and sets) and activity.
- `GymOs::preview_import(&Archive)`: read-only. It returns what would happen: new, identical, deleted here (skipped, A-4), and the first conflict if any.
- `ImportArchive`: one command, one `store.write`, all or nothing. It re-checks everything the preview checked inside the transaction. It stores a unit `CommandOutcome::ArchiveImported` (the counts come from the preview), so a retry is a replay (S-7).
- Before writing, the import checks:
  - every entry names an exercise that is in the archive or the database;
  - every entry's mode equals its exercise's mode (DD-15);
  - IDs are unique across the archive, and no ID already belongs to a different aggregate (the store's ownership rules, S-3).

  A failed check is an error, never a partial import.
- Add port methods only where existing ones can't do the job (seeing tombstones for A-4 is one such case). Each new port method gets a contract scenario that runs on the fake and on SQLite.
- Provenance is kept as exported. A manual session stays `manual`. The archive is not one of the third-party `ImportFormat`s.

**Shell (DD-06, DD-07)**
- Commands stay thin: open the dialog on the blocking pool, read or write the file, make one engine call, map the result.
- Export writes to a temporary file in the same folder, then renames it, so a crash never leaves a half-written archive.
- New error codes are added to the exhaustive matches and to the UI's message table, and the compiler must force both. Expect: `ARCHIVE_INVALID` (with `field`), `ARCHIVE_TOO_NEW`, `ARCHIVE_TOO_LARGE`, `ARCHIVE_CONFLICT`, `FILE_FAILED`. A cancelled dialog is not an error: it returns `null`.
- `command_names.rs`, the capability and the bindings are updated together. Dialog permissions are never granted to JavaScript.

**UI**
- One "Data" screen.
- **Export:** "Save a copy of everything" opens the save dialog. The result names the file and the counts.
- **Import:** open the file, show the preview in words ("118 new sessions, 2 already here, 1 you deleted here will be skipped"), then confirm, then show the result. A conflict names the first conflicting item and imports nothing.
- PROMPT-5's UI rules apply. Writes go through `useAction` with a key that includes what is sent; "Try again" submits what the screen shows now; focus is kept somewhere sensible, including after a disabled button. A preview older than the database it describes must not be importable.

## 6. Tests: the oracle

Write the oracle **before** the code. The golden archive is written by hand from the spec.

**Golden**
- `crates/gymos-archive/tests/fixtures/archive_v1.json` is written by hand from `docs/archive/README.md`. It covers every tracking mode, set type and effort scale, a deload, a template ID, an unfinished session, an imported session, notes with newlines and Unicode, and runs with and without every optional detail. Freeze it once v1 is released.
- Parsing the golden file gives exactly the domain values a test builds by hand. Encoding those values gives the golden file byte for byte, apart from `exportedAt`.

**Round trip**
- Export the schema v3 fixture's history, import it into an empty database, and export again. The two archives are identical apart from `exportedAt`. Every session's verdicts and every run's pace are equal before and after.
- Properties (256 cases): any valid session and activity from `gymos_testkit::strategies` survives encode then decode unchanged.

**Import semantics (fake and SQLite)**
- Importing into an empty database adds everything. Importing the same archive again changes nothing, and the preview reports all items as identical.
- One changed set in the archive makes the import refuse. The error names the item, and no row in any table changes.
- A session deleted in the target is skipped and stays deleted (A-4 = A).
- Retrying an `ImportArchive` command with the same ID replays: nothing is written twice.

**Hostile input** (each refused with the right code, writing nothing)
- Truncated JSON; a wrong `format`; `version` 2; an unknown field.
- A set in the wrong mode for its exercise; an entry naming a missing exercise; a duplicate ID; an ID owned by another aggregate.
- Text with control characters; a load over 1000 kg; a timestamp without an offset; a file over the limit.

**Shell and UI**
- Handler tests over SQLite run export to a temporary path and import from it. Dialogs sit behind a small trait so tests need no window.
- Vitest: a cancelled dialog shows nothing; the preview's words; Cancel sends nothing; a conflict imports nothing; a retry reuses its command ID.
- Playwright: export, then import the same file. The preview reports everything as already there.

**Prove the tests bite:** for each hostile case, and for the A-3 and A-4 rules, break the code once and watch the test fail. Report which mutations you tried.

**Manual, by the owner:** export the real database. Import the file into a fresh `pnpm app:dev` database. Compare history, verdicts and runs side by side. Open the file in a text editor and check that it reads as documented.

## 7. How to run this work: orchestration and delegation

You are the orchestrator: you own the plan, the integration, and every claim in the final report. Delegate only where a fresh context or parallel work clearly pays. Subagents start cold, so give each one everything it needs and nothing else.

**Phases and gates.** Don't start a phase until the previous gate passes.

| Phase | Who | Gate |
|---|---|---|
| 0. Baseline and reading (§2) | you | baseline numbers match; every decision is *Decided* |
| 1. Spike: the dialog plugin's Rust-only API on Tauri 2.12, its license and dependency tree, and `cargo deny` with it as a wrapper | one research subagent, read-only, time-boxed | a report under 300 words with versions and evidence; no repo changes |
| 2. Spec and golden file (§6) | you | the owner can read `docs/archive/README.md` and the golden file and recognise their data |
| 3a. `gymos-archive`: DTOs, conversions, golden and property tests | one implementer subagent in its own git worktree | its tests pass; it touched only `crates/gymos-archive` and `docs/archive` |
| 3b. Engine snapshot, preview, `ImportArchive`, ports, contract scenarios, stories | you, at the same time as 3a (disjoint files) | fake and SQLite agree |
| 4. Integrate, then 6a review | you, then one review subagent | findings fixed or declined with a reason |
| 5. Shell and UI (PR 6b) | you | every runbook check passes |
| 6. 6b review | one review subagent with PROMPT-5's UI checklist | findings fixed or declined with a reason |

**Every brief to a subagent states:**
1. the goal in one sentence;
2. the exact files or tree to read;
3. what it may and may not touch ("read-only", or "only `crates/gymos-archive`");
4. the constraints that apply (§5, §8);
5. what "done" looks like, as commands that pass;
6. the report format, with a word limit;
7. "Report what you verified by running something separately from what you only read."

**Reviews work as in PROMPT-5, which found real bugs.**
- Freeze the PR as a git tree object (a temporary index plus `write-tree`; no commit) and a diff file.
- The reviewer extracts the tree elsewhere and runs adversarial tests there. It never edits the repo or opens real data.
- Ask for at most 10–12 findings, ranked, each with a scenario, whether it was reproduced, and the smallest fix.
- Treat findings as claims: reproduce each before fixing it, add a regression test, and prove the test fails without the fix.

**Context hygiene.** Don't paste long files into briefs; point to paths and line ranges. Don't read a subagent's raw transcript; use its report. Don't start a second subagent on work one is already doing.

**Ask the owner, don't guess, when:**
- a decision is missing or doesn't fit what you find in the code;
- a new dependency or license is involved;
- anything touches the real database or the app identifier;
- a test's expected value from this prompt disagrees with the spec. Check every number here against the spec; earlier prompts had errors.

## 8. Engineering rules

PROMPT-3 §8, PROMPT-4 §8 and PROMPT-5 §7 apply unchanged. These are the lessons from PR #24:
- **Use the dev identifier.** `pnpm app:dev` for any run of the real app. Never `pnpm tauri dev` while the real database could be touched.
- **Snapshot as you go.** After each passing step, record the tree with a temporary index. The owner gets clean commit boundaries without any commit being made.
- **A form's "Try again" submits the form.** Typed values stay as typed when data arrives later. A failed reload retries the same read. These were PROMPT-5's review findings; don't reintroduce them.
- **Windows through CI early.** Ask the owner to open a draft PR after 6a's first commits. Path handling, temporary files and renames behave differently on Windows.
- **Edit with the editor tools.** Use scripted edits only for mechanical, verified replacements.

**Intended commits**

*6a:* `build(archive): add the gymos-archive crate` → `docs(archive): specify archive v1 and add the golden file` → `feat(archive): encode and decode archive v1` → `feat(engine): export snapshot and import preview` → `feat(engine): import an archive in one command` → `test(store): run the archive stories on sqlite` → `docs(design): record the archive decisions`

*6b:* `build(desktop): add tauri-plugin-dialog for Rust` → `feat(desktop): export and import commands` → `feat(ui): the data screen` → `test(ui): export and import smoke test` → `docs: runbook and design`

Each commit builds and passes on its own. Deliver them as a patch series under `target/prompt-6-patches/`, checked to reproduce the working tree, unless the owner prefers one squashed change.

## 9. Definition of done

- [ ] Every §6 test passes, the mutations in §6 were tried, and no existing expected value changed.
- [ ] Every check in the runbook's "Everything, before opening a PR" passes, and CI is green on Windows, macOS and Linux.
- [ ] `docs/archive/README.md` specifies v1 completely, and `v1.schema.json` matches the code (A-9).
- [ ] The owner's manual check is done.
- [ ] Docs amended in their own commit: a new DD-16 (archive), DD-03 (the crate and its edges), DD-06 and DD-07 (commands and codes), the runbook ("Back up and restore with an archive").
- [ ] No dependency beyond those approved in A-6 and A-9; `cargo deny check` passes.
- [ ] A review subagent checked each PR against §3–§8. Everything it confirmed is fixed, and anything declined is listed with the reason.
- [ ] The final report:
  - what was built, and what was verified by running it versus only read;
  - deviations from this prompt, with the reason for each;
  - open risks;
  - the commit boundaries.

## 10. After this PR

1. **PR 7, records.** Settle PROMPT-3 §10's questions using the real logs. Records are derived, so the archive excludes them and import recomputes them: add that to the round-trip test.
2. **PR 8, charts.** Settle open question 3.
3. **Small items found during PR #24.** Each is its own ticket:
   - Elevation in feet for runners who use miles.
   - `edit_run` on an activity that isn't a run would drop its linked session. The UI can't do this today; make the engine refuse it.
   - Keep the app to a single instance. This needs a plugin, so it needs approval.
   - The Tauri WebDriver end-to-end job (DD-11).
4. **Purge deleted data** (C-4), now that export exists: a decision with a clear warning, since it can't be undone.
