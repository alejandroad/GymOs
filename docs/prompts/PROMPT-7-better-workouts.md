# Handoff: a workout you want to log (start fast, know what to beat)

**Date:** 2026-12-13 · **Owner:** Alejandro · **For:** the implementing agent, and the subagents it delegates to (§7)
**Branch:** `feat/better-workouts` off `main`, after PROMPT-6 is merged · **Size:** two PRs, 7a and 7b (W-1), about 5–7 commits each
**Status:** ready once PROMPT-6 is merged. The owner settled every §4 decision on 2026-12-13, all as recommended.

---

## 1. The goal, and why now

**Goal:** repeating last week's workout takes one action to start and one action per set, and before every set GymOs says what to beat.

GymOs can now log, correct, judge and back up a workout. What's left is that using it is slower and quieter than the product promises. The core loop (product §1.3) is "see last time **+ target to beat** → log sets fast → **live feedback**". Reading the code on 2026-12-13 shows where it falls short:

| Today | What the user feels |
|---|---|
| Every session starts empty. Each exercise is picked again from an alphabetical `<select>` (`Session.tsx`, `AddExercise`) | Retyping the same workout every week |
| The shell always starts and finishes a session "now" (`dto/session.rs`, `NewSessionDto`), although the engine takes both times | A workout typed up the next morning lands on the wrong day. Forgetting "Finish" records a 14-hour session |
| A title can't be changed after starting, and no list shows it: `SessionHeader` has none | History is a column of dates. Finding "Push day" means opening sessions one by one |
| A scheme's load step is stored and never used to suggest anything | "Last time 8, 8, 7", and the user works out the rest |
| Progress is only judged after "Finish session" | The good news arrives when it can't change the next set |

Repeating a workout of 3 exercises × 3 sets costs at least 25 actions today (counted from the code). §6 sets a budget of 11.

**This changes the order in PROMPT-6 §10, which put records next.** Reasons:
- Records celebrate sets that were logged. Fewer actions per set and correct dates come first, or the records rest on thin, misdated data.
- Records still have three open rule questions (PROMPT-3 §10), and they need real logs to settle. This PR produces those logs.
- The target needs no migration and no new archive version. Records are materialized, so they need both a migration and recomputation on every correction.

**Alternatives considered:**
- **Records first.** The 🏆 is the most motivating moment in the product. It is next (§10), on top of the live feedback built here.
- **Charts first.** There still isn't much history to draw.
- **Full templates** (named routines with planned sets). The right end state, but they need a new entity, schema v4 and archive v2. Repeating a past workout gives most of the value with none of that (W-2).

## 2. Before you start

1. **Stop if any §4 decision isn't marked *Decided*.** Ask the owner; don't pick one yourself.
2. **PROMPT-6 is merged and green**, and the owner has done its manual check. Stop if not.
3. **No new dependency is planned.** If you think you need one, ask.
4. Read, in this order. Read what is listed, not whole folders:
   - `docs/product.md`: §1.2, §1.3, §3.2, §3.3.
   - `docs/design.md`: DD-03, DD-06, DD-07, DD-13, DD-15, DD-16.
   - `crates/gymos-domain/src/progression/`: `pairing.rs`, `compare.rs`, `signals.rs`, `scheme.rs`.
   - `crates/gymos-engine/src/queries/last_time.rs`.
   - PROMPT-5 §4 (C-3, C-5, C-6) and §5 "UI", and PROMPT-6 §7 and §8. Their engineering and review rules apply here.
5. Confirm the baseline on `main`. On 2026-12-13 the PROMPT-6 working tree had **603 Rust tests (6 ignored), 122 Vitest, 5 Playwright**. If the numbers differ, report it before changing anything.
6. **Never open the owner's real database.** Use `pnpm app:dev` (DD-02) and copies of fixtures.
7. Don't commit, push or open PRs. The owner does that.

## 3. Scope

### In

**PR 7a: start fast, on the right day.** No new rules.
- Start a session with the exercises of a past one (W-2).
- Log a workout that already happened, and say when a forgotten session ended (W-3).
- Edit a session's title, note, start and end.
- History rows that say what the workout was.
- An exercise picker you type into.

**PR 7b: know what to beat.** New rules, so a spec and golden tests come first.
- A target for each set, from the exercise's scheme (§5.2).
- Feedback on each logged set: beat, matched or below (§5.3).
- Logging a set that hit its target with one action (W-5).

### Out
- Records and the 🏆 (PR 8), charts (PR 9).
- Templates as an entity, planned set counts, supersets, and reordering exercises.
- A rest timer. Sets store no time of day. Revisit once the owner knows whether they log during or after training.
- Targets for RPE-based or linear schemes, for modes other than weight × reps, and for drop and back-off sets.
- Stall handling ("you've missed this three times, drop 10%"). That is plateau detection (product §3.4).
- Verdicts on history rows. They are computed on read, so a page of 20 needs measuring first.

## 4. Decisions

The recommended option comes first.

### W-1. One PR or two · *Decided: A (2026-12-13)*
| Option | Trade-off |
|---|---|
| **A. 7a, then 7b** *(recommended)* | Each is useful alone. The new rules get their own review, and 7a isn't held up by them. |
| B. One PR | One review, about 13 commits. |

### W-2. How a workout is repeated · *Decided: A (2026-12-13)*
| Option | Trade-off |
|---|---|
| **A. "Start again" copies a past session's exercises, in order, and its title. No sets are copied** *(recommended)* | One action, no new entity, no migration. The past session stays untouched. |
| B. Named templates | Planned sets, and heavy and light days compared separately (DD-15 already reads `template`). Needs schema v4 and archive v2. |
| C. Also copy the sets, to be edited | Fast, but stores sets nobody did. Verdicts would believe them. |

With A, "last time" stays the latest session with that exercise. Someone alternating heavy and light bench is compared with the wrong day, as today. If that shows up in real logs, it is the reason to build B.

### W-3. A workout that isn't happening now · *Decided: A (2026-12-13)*
| Option | Trade-off |
|---|---|
| **A. An optional "When" on the start form. At Finish, if the session started more than 4 hours ago, ask when it ended** *(recommended)* | One question covers both cases: the workout typed up later and the forgotten Finish. A normal workout sees nothing new. |
| B. Ask for start and end every time | Always right, and two more fields in every workout. |
| C. Only allow correcting the times afterwards | Least work, but the first save is wrong and it's easy to forget. |

### W-4. Exercises with no sets when a session is finished · *Decided: A (2026-12-13)*
Repeating a workout makes this common: an exercise is planned, then skipped. Today it would be judged "Nothing to compare yet", which is false.

| Option | Trade-off |
|---|---|
| **A. Finishing from the app removes them, and the screen says so before: "2 exercises without sets will be removed"** *(recommended)* | History shows what was done. Nothing logged is lost. |
| B. Keep them, with a "Skipped" label | Keeps the plan, but every later reader must handle empty entries. |

Implement it as a field on `FinishSession`, in the same transaction. Don't change what the command does for existing callers.

### W-5. One action to log a set that hit its target · *Decided: A (2026-12-13)*
| Option | Trade-off |
|---|---|
| **A. A button that names the set: "Log 100 kg × 8". The form stays for anything else** *(recommended)* | One action per set. The user confirms the numbers by pressing a button that shows them, so C-6's rule holds: no set is logged with reps nobody did. |
| B. Prefill the reps field with the target | As fast, but pressing Enter out of habit logs reps nobody did. C-6 rejected this. |
| C. Only show the target | Safest, and no faster than today. |

### W-6. The load a new set starts with · *Decided: A (2026-12-13)*
| Option | Trade-off |
|---|---|
| **A. The next set's target load, else what C-6 says today** *(recommended)* | Right for ramped sets (90, then 100) and after a load step. Today the form repeats the previous set's load. |
| B. Leave C-6 | No change, but the form would disagree with the target next to it. |

If the user has typed a load, it always wins.

### W-7. A load step in the other unit · *Decided: A (2026-12-13)*
A scheme says +5 lb, and last time was 100 kg.

| Option | Trade-off |
|---|---|
| **A. Keep the unit of last time's set. Convert the step and round it to the nearest 0.25, never below 0.25** *(recommended)* | 100 kg → 102.25 kg. Close to the plan, and usually loadable. |
| B. Convert exactly | 102.27 kg, which no plate makes. |
| C. No target across units | Simple, and it fails silently for anyone who switches gyms. |

### W-8. Versioning the new rules · *Decided: A (2026-12-13)*
| Option | Trade-off |
|---|---|
| **A. A separate `TARGET_VERSION = 1`, shown with the explanation** *(recommended)* | Verdict rules don't change, so `ALGORITHM_VERSION` and every golden value stay as they are. |
| B. Bump `ALGORITHM_VERSION` | One number, but it claims verdicts changed. |

## 5. Design: what you must follow

### 5.1 Sessions (7a)

**Engine and domain**
- `StartSession` gets `repeat: Option<SessionId>`. It loads the source in the same `write`. A missing or deleted source is `NotFound`. New entries get new IDs. The deload mark, the note and the template are **not** copied.
- `EditSession { session, title, note, started_at, ended_at }` carries complete new values, not a patch (C-3). The one exception is `ended_at`: `None` keeps the end as it is. The command never finishes or reopens a session, so an end time for an unfinished one is refused, with its own `SessionError` variant and error code.
- The domain changes both times in one step, with the rule that a session can't end before it starts. Setting them one at a time would reject valid moves.
- Changing a start time can change which session is "last time" for others. Verdicts are computed on read (DD-15), so nothing else needs updating. Test it.
- No migration: the columns exist, and since schema v2 `applied_commands` accepts any outcome kind. Archive v1 already has the title, the note and both times. If you find you need either, stop and ask.

**Shell**
- Dates the user enters go through `TimestampDto::entered` (PROMPT-6). It refuses years that would stop every export. Also refuse a start in the future, as `INVALID_INPUT` on `startedAt`: such a session would never be anyone's "last time".

**Trap: an unfinished session that isn't the newest.** `unfinishedSession` in `ipc.ts` reads one row, the newest session, and checks whether it is finished. Once a workout can start in the past, an unfinished one can sit below a finished one and would never be offered again. Add an engine query for unfinished sessions, with its port method and contract scenario. With more than one, the start screen lists them all.

**UI**
- **Start screen:** the last few workouts first, each with "Start again". Below that, an empty session with title and "When".
- **History row:** title, date, the exercise names, and the number of sets. The data comes from one query per page, not one per row. "Start again" is also in an opened past session.
- **Exercise picker:** a text field that filters the list as you type, with Enter adding the first match. If nothing matches exactly, offer "Create “…”" with the text already filled in. Matching ignores case and accents, so "bench" finds "Bench Press" before a duplicate is created. Use a labelled input and plain buttons rather than a hand-made ARIA combobox.

### 5.2 The target (7b)

A pure function in `gymos-domain/src/progression/target.rs`, over the same baseline as verdicts and "last time" (DD-15). It reads **pairable** sets only (`pairing::is_pairable`).

1. No target if there is no baseline, no scheme, no pairable baseline set, the current session is a deload, or the mode isn't weight × reps.
2. **Step.** If every pairable set reached the top of the range: each set's load plus the increment, for the **bottom** of the range. If any new load would exceed `Load::MAX`, there is no target.
3. **Hold.** Otherwise: each set keeps its load. A set below the top of the range aims for one more rep. A set at or above the top repeats its reps.

Each target says why, from its inputs: *"Last time: 8, 8, 7 at 100 kg. One more rep on set 3 completes 6–8."* or *"All sets reached 8. Add 2.5 kg and aim for 6."* Rust sends the numbers; the UI writes the sentence (DD-13, `sentences.ts`).

### 5.3 Feedback on a set (7b)

Each pairable set is compared with the baseline set that `pair_sets` gives it. Loads compare with `compare_loads`, so the 0.5% kg/lb tolerance applies. First match wins:

| # | Compared with its pair | Result |
|---|---|---|
| 1 | Same load, different reps | more: **beat**; fewer: **below** |
| 2 | Same reps, different load | more: **beat**; less: **below** |
| 3 | Same load and reps, both rated | easier: **beat**; harder: **below**; else **matched** |
| 4 | Same load and reps, not both rated | **matched** |
| 5 | Load above the baseline's top pairable load, with reps at or above the scheme's minimum | **beat** (a load step) |
| 6 | Anything else | by exact e1RM: higher **beat**, equal **matched**, lower **below**; if either is above the 12-rep cap, **can't compare** |

- A set with no pair, a warm-up, a drop and a back-off get no label. No label is not bad news.
- Say what changed: "Beat: +1 rep", never only a colour.
- **The verdict is still the judge.** A set's label and the exercise's verdict can disagree, because the verdict looks at all sets together. Don't change the verdict to agree.
- **Labels can move.** Pairing depends on every set logged so far, so a later top set can re-pair an earlier set. Recompute on each read, and never store a label.

### 5.4 One read for the whole card
One query, `entry_guide(session, entry)`, returns the baseline, the targets, the next target and each set's feedback, from one snapshot. Its IPC command replaces `last_time`, so the card can't show a target from one read and "last time" from another. The next target depends on the set type (a top set pairs first), so return it for each pairable type, and the form shows the one for the type selected.

**UI**
- The card reads top to bottom: last time, target with its reason, logged sets with their feedback, then "Log 100 kg × 8" and the form.
- Without a scheme, one quiet line offers to set one. Product §3.2 says new exercises default to double progression, but the form has it switched off. Switch it on for new exercises, with the range visible and editable. Existing exercises don't change. This amends DD-15's "no default until the user sets one" for the form only: the engine still stores exactly what it is sent.
- A failed read never blocks logging, as with "last time" today.
- The one-action button goes through `useAction`, and its key includes the set's number. Two identical sets in a row must be two sets, while a retry of one must stay one.
- After logging, focus stays on the button while there is a next target. After the last one it moves to the next exercise that has one, and then to Finish, so a whole workout can be logged from the keyboard.
- Announce the feedback through a live region without moving focus.
- "Below" is information, not a failure: no red, no exclamation marks (product §1.2.6).

## 6. Tests: the oracle

Write the oracle before the code. **The numbers below were checked on 2026-12-13** with a throwaway model of §5.2 and §5.3 that calls the real e1RM and verdict code. Still check each one against the spec.

**Golden targets.** Scheme 6–8, +2.5 kg unless stated:

| Last time (kg × reps) | Target | Kind |
|---|---|---|
| 100 × 8, 8, 7 | 100 × 8, 8, 8 | hold |
| 100 × 8, 8, 8 | 102.5 × 6, 6, 6 | step |
| 100 × 7, 6, 5 | 100 × 8, 7, 6 | hold |
| 100 × 9, 8, 6 | 100 × 9, 8, 7 | hold |
| 100 × 10, 8, 8 | 102.5 × 6, 6, 6 | step |
| 90 × 8, 100 × 6 | 90 × 8, 100 × 7 | hold |
| warm-up 60 × 10, 100 × 8, drop 80 × 10 | 102.5 × 6 (one set) | step |
| top set 100 × 6, then 90 × 8, 8 | 100 × 7, then 90 × 8, 8 | hold |
| 100 × 8, step of 5 lb | 102.25 × 6 | step (W-7) |
| 1000 × 8 | none | over the limit |
| no scheme; a deload now; only warm-ups last time | none | |

**Golden feedback.** Last time 100 × 8, same scheme:

| Now | Result |
|---|---|
| 100 × 9 / × 8 / × 7 | beat / matched / below |
| 102.5 × 8 | beat |
| 102.5 × 6 with the scheme / without it | beat (load step) / below (e1RM 126.7 → 123.0) |
| 102.5 × 5 | below |
| 95 × 11 / 95 × 10 / 90 × 10 | beat / matched (both e1RMs are exactly 126⅔) / below |
| 100 × 8 at RPE 8, last time RPE 9 / unrated | beat / matched |
| 220.5 lb × 8 | matched |
| 90 × 18, last time 100 × 15 | can't compare |

**Traps to pin down**
- Last time 90 × 8 and 100 × 8; now 95 × 6 and 100 × 8. Set 1 must **not** be a load step, because 95 isn't above the old top load. It is `matched` (both e1RMs are exactly 114), while the verdict is `Regressed` on volume: a label and the verdict disagreeing, as §5.3 allows.
- Last time top, working, working. One working set now pairs with the top set. Logging a top set next re-pairs it with the first working set.

**Property (256 cases):** for any history and scheme, hitting every target exactly makes the verdict `Progressed`. The model held for 580,063 random histories, 200,000 of them mixing kg and lb within a session. This ties the target to the verdict: if either rule changes, it fails.

**Sessions (fake and SQLite)**
- Start again: same exercises in the same order, new IDs, no sets, no deload, and the source unchanged. An exercise that appears twice stays twice. A retry with the same command ID starts one session.
- Moving a session's start before another one swaps which is "last time", and both verdicts follow.
- An unfinished session older than a finished one is still found.
- Finishing with empty entries removes only those. A session whose entries are all empty can still be finished.
- Export, import and export again after `EditSession` gives the same archive.

**UI**
- Vitest: the 4-hour question appears at 4 hours and a minute but not at 3:59; a typed load is kept when the target arrives; two one-action sets have two command IDs, and a retry reuses one; a failed `entry_guide` still lets a set be logged.
- **Playwright, the budget:** with a finished workout of 3 exercises × 3 sets, repeating it at target takes **11 actions**: start, 9 sets, finish. Count them in the test. Then do it again with the keyboard only.

**Prove the tests bite:** break each numbered rule in §5.2 and §5.3 once and watch a test fail. Report which mutations you tried.

**Manual, by the owner:** log one real workout from "Start again", and type up another from a past day. Say where you hesitated. That is worth more than any test here.

## 7. How to run this work

PROMPT-6 §7 applies: you own the plan, the integration and every claim; briefs are self-contained; reviews run on a frozen tree, and every finding is reproduced before it is fixed.

| Phase | Who | Gate |
|---|---|---|
| 0. Baseline and reading (§2) | you | the numbers match; every decision is *Decided* |
| 1. 7a: engine and store, then shell and UI | you | fake and SQLite agree; every runbook check passes |
| 2. 7a review | one review subagent | findings fixed, or declined with a reason |
| 3. 7b: golden tables and the property, **failing**, then the rules | you | each test was seen failing first |
| 4. 7b: `entry_guide`, shell, UI | you | the 11-action test passes |
| 5. 7b review | two review subagents, in parallel | as above |

- **7b's rules reviewer** gets §5.2–5.3 and the code, but not your tests. It writes its own examples from the spec and compares.
- **7b's experience reviewer** gets the built UI on the fake backend and one instruction: log a workout using only the keyboard, then only the mouse, at 720 px wide, in light and dark. It reports every hesitation, every lost focus and every sentence that could be misread, with screenshots.

**Look at every screen you change** before calling it done: screenshots in light and dark, at the minimum width, and with the longest names the domain allows.

## 8. Engineering rules

PROMPT-3 §8, PROMPT-4 §8, PROMPT-5 §7 and PROMPT-6 §8 apply unchanged. Lessons from PROMPT-6:
- **Re-read §3 "In" before asking for a review.** A required part of the Data screen was missing until a reviewer compared it with the prompt.
- **A long action outlives its screen.** Leaving the screen must not lose its result or unlock its buttons.
- **Test what the user would lose.** The first version of the export passed every test with its safe replacement removed. Mutate the safety properties first.
- **Write down what a label means when two rules disagree** (§5.3), before someone "fixes" one of them.

**Intended commits**

*7a:* `feat(engine): repeat a past session` → `feat(engine): edit a session and find unfinished ones` → `feat(store): session summaries for history` → `feat(desktop): IPC for starting, editing and finishing` → `feat(ui): start again and log a past workout` → `feat(ui): readable history and the exercise picker` → `docs`

*7b:* `test(domain): golden targets and set feedback` together with `feat(domain): targets and set feedback` → `feat(engine): the entry guide` → `feat(desktop): replace last_time with entry_guide` → `feat(ui): target, feedback and one-action sets` → `test(ui): the action budget` → `docs`

Each commit builds and passes on its own. Deliver them as patch series in `target/prompt-7-patches/`, checked to reproduce the working tree.

## 9. Definition of done

- [ ] Every §6 test passes, the mutations were tried, and no existing expected value changed.
- [ ] A 3 × 3 workout is repeated in 11 actions, and also with the keyboard only.
- [ ] Every check in the runbook's "Everything, before opening a PR" passes, and CI is green on Windows, macOS and Linux.
- [ ] The owner's manual check is done.
- [ ] No migration, no archive version, and no dependency was added.
- [ ] Docs amended in their own commit: a new DD-17 (targets and set feedback), DD-06 (commands), DD-07 (the new code), DD-15 (repeating and editing sessions, and the form's default scheme), and the new files in DD-13's placement list.
- [ ] Each PR was reviewed as in §7. What was confirmed is fixed, and what was declined is listed with the reason.
- [ ] The final report covers: what was built; what was verified by running it versus only read; deviations with reasons; open risks; commit boundaries.

## 10. After this PR

1. **PR 8, records and the 🏆.** It appears in the live feedback built here. Settle PROMPT-3 §10's questions first, with real logs: a `Quantity` for volume, cross-unit records, and an added RPE raising the e1RM. (That last one already shows here: rating a set that was unrated last time is "matched" in §5.3 but `Progressed` in the verdict.)
2. **PR 9, charts.** Settle open question 3 (component kit and data fetching).
3. **Templates,** if real logs show heavy and light days compared with each other (W-2).
4. **Small items,** each its own ticket, carried over from PROMPT-6 §10: elevation in feet, `edit_run` refusing other activities, a single app instance, the WebDriver job, and purging deleted data.
