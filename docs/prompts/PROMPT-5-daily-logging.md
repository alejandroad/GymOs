# Handoff: trustworthy daily logging (corrections and "last time")

**Date:** 2026-12-03 · **Owner:** Alejandro · **For:** the implementing agent
**Branch:** `feat/corrections` off `main`, after PR #17 is merged · **Size:** two PRs, 5a and 5b (§4 C-1), about 6–8 commits each
**Status:** ready once PR #17 is merged. The owner settled every §4 decision on 2026-12-03, all as recommended.

---

## 1. The goal, and why now

**Goal:** the owner can log every real workout in GymOs, and trust what it says.

The walking skeleton (PROMPT-4) runs end to end, but two things stop it from being used every day:
- **A typo is permanent.** A set logged as 1000 kg instead of 100 can't be fixed. Verdicts are computed from history (DD-15), so one bad set also misjudges the next session.
- **"Last time" is invisible while training.** It is the first step of the core loop and feature priority 1 (product §1.3). The engine has had a `last_time` query since PR #12, but no IPC command or screen uses it. Today you only learn how you did after finishing.

**Why before records (PR 6):**
- Records are materialized (DD-14), so every correction must also recompute them. With corrections in place first, record detection is written once against the complete set of writes.
- The open record questions (PROMPT-3 §10) need real logs, and real logs need a usable app.

**Alternatives considered:**
- **Records first.** More impressive in a demo, but built on data that can't be corrected.
- **Charts first.** The showcase surface (DD-05), but there is almost no history to draw yet.
- **Corrections only**, as PROMPT-4 §10 planned. "Last time" adds one thin read command and no new rules, and it is what makes someone open the app mid-workout.

**A correction to PROMPT-4 §10.** It says the schema is ready for correction commands. The tombstones and stable IDs are, but `applied_commands` is not: its v1 `CHECK` lists the six existing outcomes and SQLite rejects any other. This PR therefore carries **the first real migration** (C-2).

## 2. Before you start

1. **PR #17 is merged and green.** As of 2026-12-03 it is red because part of the work was never committed (see `git status`), and its commit message isn't a Conventional Commit. Stop if it isn't merged.
2. Every §4 decision is marked *Decided*. If one isn't, ask.
3. Read:
   - `docs/design.md`: DD-03, DD-04, DD-06, DD-07, DD-13, DD-15.
   - `docs/product.md`: §1.2, §1.3, §3.2, §3.5 and D10.
   - PROMPT-3 §8 and PROMPT-4 §6 and §8. The same engineering rules apply.
   - `gymos-engine/src/command.rs` ("Creating versus correcting") and `gymos-store/src/rows/session.rs` (`save_session`).
4. Confirm the baseline is green: **371 Rust tests, 39 Vitest tests, 1 Playwright test.**
5. **Back up the owner's real database** before running the new build. It holds real sessions, and this PR migrates it: copy the whole `~/Library/Application Support/io.github.alejandroad.gymos/` folder while the app is closed.
6. Don't commit, push or open PRs. The owner does that.

## 3. Scope

### In

**PR 5a: kernel and IPC**
- Five commands: `EditSet`, `DeleteSet`, `RemoveExercise`, `DeleteSession`, `UpdateExercise` (name and scheme).
- Schema v2 (C-2), with its fixture and upgrade test.
- IPC commands for those five, plus the read command `last_time`.

**PR 5b: UI**
- Edit and delete a set; remove an exercise; delete a session; edit an exercise.
- "Last time" next to each exercise while logging.
- Resume an unfinished session when the app starts.
- Load and unit prefilled (C-6).

### Out
- Records, charts, templates, export/import.
- The "target to beat" and live `beat` / `matched` / `below` feedback (product §3.2). They are new rules that need a spec and golden tests.
- Undo (C-5), reordering, and changing a session's start or end time.
- Deleting an exercise. Its history references it, so it needs an "archive" decision first.
- Forms for modes other than weight × reps. Sets in other modes can be deleted but not edited.

## 4. Decisions

### C-1. One PR or two · *Decided: A (2026-12-03)*
| Option | Trade-off |
|---|---|
| **A. 5a kernel and IPC, then 5b UI** *(recommended)* | The migration gets its own focused review. |
| B. One PR | One review, about 15 commits. |

### C-2. Schema v2 for `applied_commands` · *Decided: A (2026-12-03)*
SQLite can't alter a `CHECK`, so the table is rebuilt: create, copy, drop, rename. Nothing references it. `0001_initial.sql` is not edited: databases with real data already use it.

| Option | Trade-off |
|---|---|
| **A. Rebuild without the list of outcome kinds** *(recommended)* | `codes.rs` already rejects an unknown kind on read. Later commands need no migration. Keep `STRICT` and the ID length checks. |
| B. Rebuild with a longer list | The database validates more, but every new command needs another rebuild. |
| C. No migration: reuse an existing outcome, such as `SetLogged` for an edit | Stores a false record of what happened. |

Consequence: once migrated, an older build refuses the database (`SCHEMA_TOO_NEW`). That is by design (DD-04), and the automatic backup is the way back.

### C-3. What an edit sends · *Decided: A (2026-12-03)*
| Option | Trade-off |
|---|---|
| **A. The set's complete new values** *(recommended)* | Same shape and validation as `LogSet`. No "missing or cleared?" ambiguity. The ID and position stay. |
| B. Only changed fields | Smaller payload, and null becomes ambiguous for effort and note. |

### C-4. Deleting · *Decided: A (2026-12-03)*
| Option | Trade-off |
|---|---|
| **A. Tombstones, as today** *(recommended)* | Sync needs them (DD-04), and a mistake is recoverable from the file. Deleted data stays on disk, so document it; a purge comes with export. |
| B. Delete rows | Frees space, but breaks future sync. |

### C-5. Protecting against accidental deletes · *Decided: A (2026-12-03)*
| Option | Trade-off |
|---|---|
| **A. Confirm in the page, naming what is deleted** *(recommended)* | Simple, keyboard-accessible, no Tauri plugin. Focus starts on Cancel. |
| B. Delete at once, with Undo | Nicer for frequent actions, but needs restore commands. Revisit after real use. |

### C-6. Which unit and load a new set starts with · *Decided: A (2026-12-03)*
D10 says pounds by default; the form shipped with kilograms.

| Option | Trade-off |
|---|---|
| **A. The previous set in this entry, else the matching set last time, else empty in lb** *(recommended)* | Most sets need only the reps typed. Meets D10 without a settings screen. |
| B. Always empty, in lb | Meets D10, more typing. |

Reps are never prefilled: a set must not be logged with reps nobody did.

## 5. Design: what you must follow

**Domain**
- `SessionExercise`: replace a set by ID, with the same mode check as `push_set`, and remove one. `Session`: remove an entry. Fields stay private.

**Engine**
- One file and one `CommandOutcome` variant per command, each making one `store.write`. Load the session first, so a deleted session is `NotFound` and can't be revived by `save_session`.
- `EditSet` and `DeleteSet` name the session, entry and set. Add `Missing::Set`.
- `WriteTx::delete_session` is the only new port method. Removing a set or entry is already handled by `save_session`.
- `UpdateExercise` never changes the tracking mode (DD-15).
- Nothing recomputes verdicts. They are computed on read.

**Shell**
- The new `Missing::Set` maps to `SET_NOT_FOUND`. The exhaustive matches and the UI's message table fail to compile until it is handled; don't silence them.
- Each handler lists every other `CommandOutcome`. Before adding variants, move that into one place as a `refactor` commit.
- Every new command goes in `command_names.rs` and the capability, and the bindings are regenerated.

**UI**
- Writes go through `useAction`, with a `key` that includes the target's ID. Otherwise deleting set B after a failed delete of set A would resend A.
- The set form drops notes today. **Editing must keep the set's note.**
- "Last time" renders the `BaselineDto` from Rust and computes nothing. No baseline reads as "First time", not as an error, and a failed read must not block logging.
- On start, if the newest session is unfinished, open it.
- After an edit or delete, reload the session and its verdicts, and keep keyboard focus somewhere sensible.

## 6. Tests: the oracle

Existing expected values don't change, **except** assertions of the latest schema version, which becomes 2: in `gymos-store/tests/open.rs` and `apps/desktop/src-tauri/tests/startup.rs`. The v1 fixture stays frozen at version 1.

**Verdicts after a correction.** Start from golden example A (bench at 100 kg: 8, 8, 7, then 8, 9, 7, which is `Progressed`). Each row starts fresh and runs on the fake and on SQLite:

| Correction | Second session becomes |
|---|---|
| Edit its set 2 to 8 reps | `Matched` |
| Edit its set 2 to 7 reps | `Regressed` |
| Delete the first session | `InsufficientData` |
| Remove bench from the first session | `InsufficientData` |

**Migration**
- The v1 fixture upgrades, reads back identically, and leaves a backup. A command recorded under v1 still replays with its original outcome.
- A migration that fails part-way leaves the database at v1 and usable.
- Add a v2 fixture.

**Adversarial, written up front**
- A late retry of the `LogSet` that created a since-deleted set returns the old ID and does **not** bring the set back.
- Deleting twice: the same command ID replays; a new ID is `NotFound`.
- Two edits of one set at once leave one complete result, never a mix.
- Editing a set to another tracking mode is `MODE_MISMATCH` and changes nothing.
- A set ID that belongs to another entry or session is `SET_NOT_FOUND`.
- A deleted session is gone from history, from "last time" and from direct reads.

**UI**
- Vitest: an edit keeps the note; a retry reuses the command ID; Cancel sends nothing; a failed `last_time` still allows logging; an unfinished session resumes.
- Playwright: log a wrong set, fix it, delete another, finish.

**Manual, by the owner:** open the real database with the new build, check that history is intact and a `.bak` file exists, then log one real workout.

## 7. Engineering rules

PROMPT-3 §8 and PROMPT-4 §8 apply unchanged. Two lessons from PR #17:
- **Test on Windows through CI early.** A default Tauri feature would have crashed every Windows test binary, and nothing on macOS showed it. Open a draft PR after the first few commits.
- **Check that everything is committed.** `git status` must be clean before a push; CI sees only what was committed.

**Intended commits**

*5a:* `feat(domain)` edit and remove sets and entries → `refactor(desktop)` outcome handling → `feat(store)` schema v2 → `feat(engine)` set corrections → `feat(engine)` session and exercise corrections → `feat(desktop)` IPC commands and bindings → `docs`

*5b:* `feat(ui)` last time → `feat(ui)` edit and delete sets → `feat(ui)` delete sessions, remove and edit exercises → `feat(ui)` resume and prefill → `test(ui)` smoke test

Each commit builds and passes on its own.

## 8. Definition of done

- [ ] Every §6 test passes, and no other existing expected value changed.
- [ ] Every check in the runbook's "Everything, before opening a PR" passes, and CI is green on Windows, macOS and Linux.
- [ ] The owner's manual check is done on the real database.
- [ ] `0001_initial.sql` and the v1 fixture are unchanged.
- [ ] Docs amended in their own commit: DD-04 (schema v2), DD-07 (`SET_NOT_FOUND`), DD-15 (correction commands), and the runbook (restoring a backup).
- [ ] No new dependency without the owner's approval.
- [ ] A review subagent has checked each PR against §3–§8. Fix what it confirms, and list what was declined and why.

## 9. After this PR

1. **PR 6, archive export and import.** Proposed ahead of records: once real workouts live only in GymOs, losing the disk loses everything, and "your data, in an open format" is a principle (product §1.2.4). The automatic backups sit on the same disk and only run before a migration.
2. **PR 7, records.** Settle PROMPT-3 §10's questions first, using the real logs.
3. **PR 8, charts.** By then there is history to draw. Settle open question 3.
4. **Target to beat and live set feedback,** after a rule spec with golden examples.
