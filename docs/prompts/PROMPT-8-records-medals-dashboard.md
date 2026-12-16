# Handoff: every record you own (medals, the records page, and a dashboard)

**Date:** 2026-12-14 · **Owner:** Alejandro · **For:** the implementing agent, and the subagents it delegates to (§8)
**Branches:** `feat/records`, then `feat/medals`, then `feat/dashboard`, each off `main` · **Size:** three PRs, 8a, 8b and 8c (R-1), about 4–7 commits each. Stop after a PR is ready to let Alejandro commit and merge it in then go to next pr.
**Status:** ready once PROMPT-7 is merged. The owner settled R-1 to R-10 on 2026-12-14 and R-11 on 2026-12-15, all as recommended.

---

## 1. The goal, and why now

**Goal:** GymOs shows every best you have ever set, gives you a medal the moment you set a new one, and opens on a dashboard that makes you want to train.

The app's main question is "am I getting stronger?". PROMPT-7 answers it against *last time*. This work answers it against *your whole history*.

| Today | What the user feels |
|---|---|
| `gymos-domain/src/records.rs` has the types, but nothing detects a record | The best lift of your life looks like any other set |
| Nothing lists your best lifts or fastest runs | "What's my best 5 reps on bench?" means opening old workouts |
| The app opens on a form | It feels like data entry, not like *your* training |

**The bar to beat.** Strava's help pages (read 2026-12-14) describe all-time Best Efforts as your **top three** per distance, shown to subscribers. GymOs shows the top 10 and then everything below it, for lifts and runs, free, offline and over any range (product §1.2.2).

**One honest limit.** Strava finds your fastest 5 km *inside* a 12 km run because it has the GPS stream. GymOs stores a run as one distance and one time. So in this work a "5K" is a run that was about 5 km long (R-5). Never estimate a split and never scale a time. Importing streams is the next PR (§11), and it is what fully replaces Strava's feature.

**Order:** records, then medals, then the dashboard. The dashboard's best panels show records and medals, so it can't come first.

## 2. Before you start

1. **Stop if a §4 decision your PR needs isn't marked *Decided*.** Ask the owner; don't pick one yourself.
2. **PROMPT-7 is merged and green**, and the owner has done its manual check. Stop if not.
3. Read, in this order. Read what is listed, not whole folders:
   - `docs/product.md`: §1.2, §1.3, §3.4, §3.5.
   - `docs/design.md`: DD-03, DD-04, DD-05, DD-13, DD-14, DD-15, DD-16, DD-17, and open questions 3 and 7.
   - `crates/gymos-domain/src/records.rs` and `tests/records.rs`; `progression/`: `e1rm.rs`, `compare.rs`, `signals.rs` (`Volume`).
   - `crates/gymos-engine/src/queries/`: `session_verdicts.rs` (its header explains compute-on-read), `entry_guide.rs`.
   - PROMPT-7 §7 and §8. Their engineering and review rules apply here.
4. Confirm the baseline on `main`. On 2026-12-14 the PROMPT-7 working tree had **695 Rust tests (6 ignored), 194 Vitest, 7 Playwright**. If the numbers differ, report it before changing anything.
5. **Never open the owner's real database.** Use `pnpm app:dev` (DD-02) and copies of fixtures. Never run `pnpm tauri dev`.
6. **Don't commit, push or open PRs.** The owner does that.
7. **No new dependency without the owner's yes.** Only R-8 proposes one.

## 3. Scope

### In

**PR 8a: the record rules.** Domain, engine, store and IPC. No new screen.
- Every category in §5.2: weight × reps exercises, runs, and training as a whole.
- The ranking and medal rules (§5.1), from a spec and golden tables written first.

**PR 8b: records you can see.**
- A **Records page** for **everything the app can log**: every exercise you have ever done, every run distance, road and treadmill, and your training totals. It opens on your PRs only. One click shows the podium, the top 10 and the full list.
- **Medals** while logging, when a workout is finished, after a run is logged, and on past workouts and runs.

**PR 8c: the dashboard skeleton.**
- A home screen made of panels, with a frame that makes the next panel cheap to add.
- Six working panels (§5.6), a layout the user can rearrange, and a small profile (name and units).

### Out
- Best efforts inside a longer run, GPX/TCX/FIT import, heart-rate and pace streams (§11).
- Other activity types, such as rides, swims and hikes. The app has no form to log them yet. They join the Runs tab's design when they do.
- Records for the other tracking modes (holds, bodyweight reps, carries). The app can only create weight × reps exercises today, so nobody can log one. They come with each mode's form, and the rules in §5.1 already fit them.
- Measurements (body weight, VO2 max, resting HR).
- Progress rate, acceleration and plateaus (product §3.4). The dashboard gets a panel for them later.
- Drag and drop, saved layouts by name, themes, sharing, and anything social (D7).
- Birth year, reference populations and percentiles (D8).
- Points, levels, streak warnings and reminders (product §1.2.6).

## 4. Decisions

The recommended option comes first.

### R-1. How to split the work · *Decided: A (2026-12-14)*
The owner set the order: records, medals, dashboard skeleton.

| Option | Trade-off |
|---|---|
| **A. 8a rules, 8b records page and medals, 8c dashboard** *(recommended)* | The rules get their own review before any screen depends on them. Each PR can be used alone. |
| B. One PR | One review of about 16 commits, mixing rules, a migration and a chart library. |

### R-2. Store records, or compute them on read · *Decided: A (2026-12-14)*
Product §3.5 and DD-14 say records are **materialized** (stored), because "best ever" needs the whole history. Verdicts, targets and feedback are computed on read.

| Option | Trade-off |
|---|---|
| **A. Compute on read, with a measured time budget** *(recommended)* | A record can never be stale: an edit, a deletion, a backdated workout, an import or a new rule version is right on the next read. No migration, and no change to the write commands. It amends product §3.5 and DD-14. |
| B. Materialize, as the spec says | Reads stay fast at any size. Needs schema v4, and every command that changes history must recompute in the same transaction, including the import. |

**The budget decides it.** Phase 0 of 8a measures a release build on an on-disk database of 10 years: 2,000 sessions, 40,000 sets and 3,000 runs. The whole board must take at most **100 ms**, and the medals for one open card at most **20 ms** (95th percentile of 50 runs). If either misses after reasonable work on the queries, stop, show the numbers and ask about B.

### R-3. What earns a medal · *Decided: A (2026-12-14)*
The owner: gold is a PR, silver beats your second best, bronze beats your third best, across all categories.

| Option | Trade-off |
|---|---|
| **A. Read literally: you have to *beat* something** *(recommended reading)* | Your first bench ever earns nothing, because there was nothing to beat. So a new exercise doesn't hand out a medal for each of its first three workouts. |
| B. A place on the podium is enough | The first three results in every category get medals, even when each is worse than the one before. |

### R-4. Medals over time · *Decided: A (2026-12-14)*
| Option | Trade-off |
|---|---|
| **A. A medal shows what it was worth on that day; the board shows the standing today** *(recommended)* | Beating a PR doesn't take the old gold away: you did earn it. The records page still shows who is first now. |
| B. Only today's top three have medals | One list, but each new PR demotes an old one, and the medal count never grows past three per category. |

With A, medals still follow the data. If you add a forgotten heavier workout from last year, later medals are recomputed, and a gold can become a silver. That is correct, so the history simply shows the new result.

### R-5. What counts as a "5K" without GPS · *Decided: A (2026-12-14)*
| Option | Trade-off |
|---|---|
| **A. A run from 0.5% under to 5% over the distance, with its full elapsed time** *(recommended)* | True for anything at or over the distance: you covered 5 km in at most that time. The 0.5% below absorbs typed miles: 3.1 mi is 4.989 km, 0.22% short. The 5% above allows for a watch that reads long. The row always shows the real distance. |
| B. Any run at least that long | Also true, but a 10 km run would appear in the 5K list with its 10 km time. |
| C. Scale the time to the exact distance | Comparable numbers that nobody ran. Breaks "every number explains itself". |

Elapsed time, not moving time, as Strava does: standing still is part of a race. The pace on a run uses moving time (`pace.rs`), so the row must say which time it ranks.

**Distances:** the 14 that Strava tracks for running: 400 m, half mile, 1K, 1 mile, 2 miles, 5K, 10K, 15K, 10 miles, 20K, half marathon, 30K, marathon and 50K. `StandardDistance` has 1 mile, 5K, 10K, half and marathon today, so nine are new. The same rule applies to each. The 20K and half-marathon ranges overlap by 8 m (20.992 to 21.000 km), and a run in there counts for both.

### R-6. Treadmill and road · *Decided: A (2026-12-14)* · design.md open question 7
| Option | Trade-off |
|---|---|
| **A. Two lists. A run with no environment counts as road** *(recommended)* | A treadmill's distance is the machine's estimate, so it can't take a road record. |
| B. One list, with a treadmill label | Simpler, but one badly calibrated treadmill holds your 5K forever. |

### R-7. The e1RM behind a record · *Decided: A (2026-12-14)* · PROMPT-3 §10
Verdicts add reps in reserve: 100 kg × 8 at RPE 8 counts as 10 reps, so 133.3 kg instead of 126.7.

| Option | Trade-off |
|---|---|
| **A. Records use the reps you did, and ignore RPE and RIR** *(recommended)* | A record is something you lifted, not something you rated. Adding an RPE to an old set can never create a PR. Records and dashboard charts use this number, labelled "e1RM from reps done". |
| B. Use the verdict's e1RM | One number everywhere, but rating a set "easy" wins gold. |

### R-8. Charts · *Decided: A (2026-12-14)* · DD-05, design.md open question 3
| Option | Trade-off |
|---|---|
| **A. TradingView Lightweight Charts for lines and bars over time; our own SVG for the Records page, the calendar and sparklines** *(recommended)* | The real thing for the look the owner wants: crosshair, zoom, pan. One dependency, no React wrapper. |
| B. Our own SVG for everything | No dependency, but crosshair, zoom and time axes are weeks of work to do well. |
| C. ECharts | Covers every chart type, but is much larger and looks less like a trading screen. |

**Checks before you build on A** (a spike of half a day at most, in a *production* build, because the dev CSP is looser):
- It must draw under the current CSP (`style-src 'self'`). Don't loosen the CSP. Its logo option (`attributionLogo`) adds a `<style>` element, which that CSP should block. Turn the logo off and give the attribution another way.
- Its licence requires naming TradingView with a link and the text of its NOTICE file. Read both files in the version you install, and put the notice on a visible "About" section.
- `cargo deny` doesn't cover npm, so record the version, licence, size and dependencies for the owner.

**No component kit and no TanStack Query.** The app has its own styles and a typed client, and neither library solves a problem we have. This closes open question 3.

### R-9. Where the profile lives · *Decided: A (2026-12-14)*
| Option | Trade-off |
|---|---|
| **A. Schema v4: one `profile` row with the display name and the two units. The panel layout stays in `localStorage`** *(recommended)* | Units finally have one home and a toggle (D10), and the distance unit leaves `localStorage`, as DD-14 planned. Layout is a view setting, so losing it costs nothing. |
| B. All of it in `localStorage` | No migration, but your name and units vanish if the web view's data is cleared. |

The archive doesn't include the profile yet. Adding it means archive v2 (DD-16: any change is a new version), and measurements will need v2 anyway. Say so on the Data screen.

### R-10. What the app opens on · *Decided: A (2026-12-14)*
| Option | Trade-off |
|---|---|
| **A. The dashboard, unless a workout is unfinished. It has "Start again" for recent workouts** *(recommended)* | It is your home. Repeating a workout stays one action, so PROMPT-7's budget of 11 holds. |
| B. The log screen, as today | Fastest to log, but the dashboard is something you have to look for. |

### R-11. How many medals are too many · *Decided: A (2026-12-15)*
The Records page mockup ran §5.1–5.3 on made-up training: 12 exercises, 174 workouts, 14 months of steady progress. It gave **614 golds, about 3.5 per workout.** Half came from rep maxes alone, because changing rep ranges keeps finding a rep count you haven't pushed yet. Real training will give other numbers, but the direction is clear.

| Option | Trade-off |
|---|---|
| **A. Full medals for e1RM, heaviest load, runs and the overall records. The other rep maxes and the two volumes say "Best 8-rep max" in plain text, without a medal** *(recommended)* | Gold stays rare enough to feel like something. In the mockup's data, about 1 gold per workout. Every record is still kept, ranked and shown. |
| B. Medals for every category, as first asked | The most rewarding at first. After a month, a workout without gold feels like a bad one. |

With A, change §5.3 (families, badge and counts) and the golden table's rep max and volume columns before writing the rules.

## 5. Design: what you must follow

### 5.1 Ranking and medals

Pure functions in `gymos-domain`. They take efforts in date order and return places and medals.

1. **Effort.** One per category per session (or per run, week or month): the best value there. Three sets at 100 kg are one effort, so one workout can't fill the podium. If sets tie, the first one holds it.
2. **Order.** By start time in UTC, then by ID, as DD-15 orders sessions.
3. **Place.** A new effort goes directly above the first effort on the list that it *beats*, or at the end if it beats none. So a tie ranks below the earlier one: whoever did it first keeps the place.
4. **Medal.** Gold, silver or bronze if it went in at place 1, 2 or 3 above an effort that was there. No medal if it was added at the end.
5. **Beats.** Use the 0.5% kg/lb rule of `compare.rs`: exact in one unit, tolerant across units. 220.5 lb is 17 g more than 100 kg, and that is not a PR.

**Trap: don't sort the board.** The tolerant comparison isn't transitive (A ties B and B ties C, but A beats C), so a sort with it can give any order, and Rust's sort may panic. A sort by exact mass can put a lift first that never earned gold. Rule 3 builds the list one effort at a time, so the board always agrees with the medals.

**What counts**
- Every set except a warm-up, as in DD-13. Deload sets count too: the mark changes what a workout is compared with, not what was lifted.
- The board counts finished sessions only. The open session shows what it *would* earn now.
- Deleted data never counts.

**Versioning.** Add `RECORDS_VERSION`, separate from `ALGORITHM_VERSION`, as `TARGET_VERSION` is. A new record rule changes no verdict.

### 5.2 The categories

| Subject | Categories |
|---|---|
| Weight × reps | Rep max for 1–20 reps (the heaviest load for at least that many) · e1RM, up to 12 reps · best set volume · best session volume |
| Run | Fastest at each distance in R-5, road and treadmill apart · longest distance · longest time · biggest week · biggest month |
| Everything | Most volume in one session · most sessions in a month · longest run of training weeks |

- **The other modes have no categories yet** (§3). Match them by name in the code, never with `_ =>`, so adding a mode's form points here.
- **The 1-rep max and "heaviest load" are the same number,** since a 1RM is the heaviest load for at least one rep. Show one row and give one medal.
- **Most reps at each load** (product §3.5) is on the exercise's page but earns no medals. There is a category for every load you ever used, so it would hand out medals for trivia.
- **Weeks start on Monday,** in the time zone where the workout was logged. A week or month can earn a medal once it is over. Until then it shows "so far".
- **The training-week streak has no medal and no warning.** It is a fact on the board. Don't show it as something about to be lost.

**Types to fix first** (PROMPT-3 §10)
- `Quantity` can't hold a volume or an e1RM: `Mass` stops at 1,000 kg. Add a variant for `Volume` and one for `E1rm`, compared with their exact integers.
- Two different sets can have equal e1RMs (95 × 10 and 100 × 8), but `E1rm` derives `==` from its inputs. Ranking must use `cmp_exact`, never `==`.

### 5.3 From many medals to one badge

100 kg × 8 is an attempt at eight rep maxes, the e1RM and two volumes. Showing eleven medals would make all of them worthless.

- **Medal families (R-11 A):** e1RM and heaviest load (the 1-rep max, §5.2). Each gives at most one medal per exercise per session.
- **Mentions, without a medal:** the rep maxes for 2–20 reps, set volume and session volume. They are still ranked, kept and shown on the Records page. While logging they appear as plain text, naming the highest rep count beaten ("Best 8-rep max"), and only when no medal is shown or as the badge's extra lines.
- **The badge on a set** shows its best medal and how many other medals: "Gold · e1RM · +1". Ties in colour go in the order e1RM, then heaviest load. A set with no medal but a mention shows the mention alone, in plain text.
- **Opening the badge explains each one:** "e1RM: 126.7 kg. Before: 123.0 kg on 3 Nov." Mentions follow, in plain text. The rule version is there too.
- **Medal counts** count family medals. Mentions are never counted.
- Runs and training as a whole have one family per category in §5.2. The fastest 1K and the fastest 5K are two families.

### 5.4 Engine, store and IPC

- **Queries:** the board (current best of every category, with how it climbed), one category's efforts (paged, 10 first), the medals of one session or run, and recent medals. Medals for the open card go into `entry_guide`, so the card still comes from one read.
- **The store gets one new read** for history, with a fixed number of SQL statements however many sessions there are. Never call `session(id)` in a loop. The in-memory fake and SQLite share the contract scenarios.
- **Rust sends text for every number** (DD-05: no floats, decimal strings) and enough to explain it. The UI writes the sentences and computes nothing. That includes chart points, which need a number: send exact integers (for example hundredths in the display unit) and give the UI one function that scales them.
- **A failed records read never blocks logging.** The card works without medals.

### 5.5 The screens for 8b

**The Records page is the showpiece of 8b.** The owner wants the best-looking records page there is, so design comes first here. It works in two levels: **the wall shows only your PRs, and a click opens the story behind one.** The top 10 never appears on the wall.

It covers everything the app can log ("ALL my records ALL"). Bench, 1K, 5K and 10K are examples, never a fixed list. The page is built from the history, so a new exercise appears after its first finished workout without a code change.

**The starting point is the clickable mockup,** [GymOs records page](https://claude.ai/artifact/6xiLtsj18mRqU6AHaXcm4J) (private to the owner; its data is made up). Match its hierarchy, density and medal shapes. It loads web fonts: the app must bundle its fonts, because the CSP allows only its own files.

**Level 1: the wall**
- **The spotlight,** across the top: your newest gold, large, with what it beat and by how much ("126.7 kg, up 3.7 kg"), and your medal counts beside it.
- Three tabs: **Lifts**, **Runs** and **Overall**. The spotlight stays above them.
- **Lifts: one tile per exercise,** for every exercise. A tile has the name, one big number (the best e1RM), the set that did it ("100 kg × 8"), the date, and a small line of how the PR climbed. If no set had an e1RM, the big number is the heaviest load.
- **Runs: the pace curve.** Your best pace at each distance you have run, on one chart from 400 m to 50K. It shows at a glance where you are strong. Below it, one tile per distance with the time as the big number. Distances you have never run fold into one line, "9 more distances". Road and treadmill are a switch.
- **Runs, below the distances:** tiles for longest distance, longest time, biggest week and biggest month.
- **Overall:** tiles for most volume in a session, most sessions in a month and the longest run of training weeks.
- **Only fresh PRs show gold.** Every tile on this page is a PR, so a medal on each would mean nothing. A PR from the last 30 days has a gold medal and a "New" label, on its tile and on the pace curve. Older ones have neither. Tiles sort by last trained, newest PR or name, with the search from PROMPT-7.
- **A best that never beat anything has no medal** (R-3). Its tile says "First result", so the wall agrees with the medal rules.

**Level 2: one record**
- It opens as a full page with a Back button, not a pop-up. Back returns to the same tile, with the scroll position and focus where they were.
- Top to bottom:
  1. **The PR,** large, with its date, the workout it came from, and how long it has stood.
  2. **The podium:** your three best today, side by side.
  3. **The climb:** a step line of the PR over time. Each step is a day you beat yourself, and opens that workout.
  4. **The top 10,** then "Show all 143". Never hide the rest.
- **An exercise also has its strength curve:** the best load for each rep count from 1 to 20, on one chart. Clicking a point opens that rep max. A switch changes the ranked list between e1RM (first), each rep max, set volume and session volume. Most reps at each load is a table below it.
- **A ranked list** is a real table: place today, medal, value, how it was done, and the date, which opens that workout. The medal is the one earned *that day* (R-4), so 3rd place today can carry a gold. Label the column "Earned", so the two don't look like a mistake.
- An empty category says what would fill it: "No 10K yet. A run between 9.95 and 10.5 km counts."

**Rules for the visuals**
- **Nothing is smoothed or guessed.** Both curves join real results with straight lines. A distance or rep count without a result has no point. The strength curve can never rise with more reps, because a rep max counts every set with *at least* that many. If it does, the data is wrong: test it.
- **The pace curve needs a stated time.** Records rank elapsed time (R-5), so this pace is the record run's elapsed time over its real distance, and the chart says so. Faster is up.
- **Draw them in our own SVG** (R-8), so 8b needs no chart library.
- **The tile grows into its page** with the browser's View Transitions API, if the web view has it. Check WebView2 on Windows and WKWebView on macOS. Without it, or with reduced motion, the page just opens. Don't add an animation library.
- **The whole tile is one control,** with a name that makes sense read aloud: "Bench press, best e1RM 126.7 kg, 3 November, PR".
- **One query fills the wall,** climbs included. A tile never loads by itself. A record's page has its own query.

**Medals in the flow**
- **On the set,** the moment it is logged, next to the PROMPT-7 feedback. A better set later in the workout takes the badge over, because a session has one effort. Announce it in the existing live region.
- **On finishing:** a summary with the verdict tally and the medals, best first. Finishing is already saved by then, so closing the app loses nothing.
- **After logging a run,** and on rows in History and Runs.
- **No medals is a normal workout.** Say what happened and nothing about what was missed.

### 5.6 The dashboard (8c)

**The frame matters more than the panels.** A panel is one entry in a typed registry: ID, title, sizes allowed, the query it uses and the component. The frame owns the heading, loading, empty and error states, and the size. One failed panel never breaks the others. Adding a seventh panel must touch one folder and one line of the registry.

| Panel | Shows |
|---|---|
| **Lift ticker** | Your most-trained lifts across the top: current e1RM, change over the range, a sparkline |
| **Strength chart** | e1RM of one lift, one point per session, with medals marked on the line |
| **Training calendar** | A year of days, darker for more sets, with runs marked. A day opens its workouts |
| **Medals** | Counts of gold, silver and bronze in the range, and the latest ones |
| **Weekly volume** | One bar per week |
| **Running bests** | Your best at each distance you have run, with the date |

- **One range for the page:** 1M, 3M, 6M, 1Y, All. Nothing is locked or cut off.
- **Every panel shows real data or an honest empty state.** No sample numbers, and no "coming soon" panels.
- **Arranging:** "Edit layout" lets you move a panel earlier or later, switch its size and hide it, all with buttons. Use a CSS grid, so no layout library is needed. If dragging is added later, the buttons stay (WCAG 2.2, 2.5.7).
- **Changes are neutral where "up" isn't simply better.** Weekly volume has no green or red.
- **Profile:** name and units, opened from the dashboard's header. "Good to see you, Sam" only if a name was given.

### 5.7 How it should look and feel (8b and 8c)

The owner wants it to feel like a trading terminal, and to feel cool to use. Aim for **dense, calm and exact**, not for decoration.

- **Dark is the showcase; light must be just as finished.** The app keeps following the system setting.
- **Numbers are the design.** Tabular figures, right-aligned columns, large values with small units. A change always has a sign and an arrow.
- **One surface.** Thin lines between panels, small radii, no shadows, no gradients behind text, and one accent colour. Medals are the only other strong colour, which is what makes them feel special.
- **Crosshair.** Hovering the strength chart shows the exact value, the set and the date. Arrow keys move it point by point.
- **Speed is part of the look.** Show the last data while reading again. No spinner for reads under 200 ms, and no layout shift when data arrives.
- **The medal moment.** A new medal appears once, in under 600 ms, without moving the layout, taking focus or delaying the next set. On the finish screen they arrive one after another. With `prefers-reduced-motion` they are simply there. No sound, no confetti.

**Accessibility is a requirement,** checked against WCAG 2.2 AA:
- A medal is never only a colour: a different shape and the words "PR", "2nd best" or "3rd best" (1.4.1).
- Medals, lines and calendar cells have at least 3:1 contrast against what is next to them, in both themes (1.4.11). Plain gold on white fails.
- Each chart has a one-sentence summary and a "Show as table" button. A canvas says nothing to a screen reader.
- Everything works with the keyboard, at 720 px wide and at 200% zoom.

Put colours, spacing and type sizes in CSS variables first (in 8b), and build the tiles and panels from them. Change the existing screens only where they would clash.

## 6. Tests: the oracle

Write the golden tables first, as data files, and see each one fail. Check every number by hand.

**Medals for the heaviest load, one set per session**

| # | Load | List afterwards | Medal |
|---|---|---|---|
| 1 | 100 kg | 100 | none: the first |
| 2 | 95 kg | 100, 95 | none: beats nothing |
| 3 | 102.5 kg | **102.5**, 100, 95 | gold |
| 4 | 100 kg | 102.5, 100, **100**, 95 | bronze: ties #1, beats 95 |
| 5 | 97.5 kg | 102.5, 100, 100, **97.5**, 95 | none: 4th |
| 6 | 102.5 kg | 102.5, **102.5**, 100, … | silver: ties the best |
| 7 | 102.5 kg | 102.5, 102.5, **102.5**, 100, … | bronze |
| 8 | 102.5 kg | fourth | none: repeating a weight stops paying |

**All families, bench press, one set per session**

| # | Set | e1RM | Heaviest load (medal) | e1RM (medal) | Rep max mention (2–20) | Set volume mention |
|---|---|---|---|---|---|---|
| 1 | 100 × 5 | 116.67 | none: the first | none | none | 500: none |
| 2 | 95 × 10 | 126.67 | none: 2nd | gold | 2nd for 2–5 reps, first for 6–10: none | 950: best |
| 3 | 102.5 × 6 | 123.00 | **gold** | silver | **best 6-rep max** | 615: 2nd |
| 4 | 100 × 8 | 126.67 | bronze: ties 100 × 5, beats 95 | silver: an exact tie with #2 | **best 8-rep max** (7 and 8 best, 6 2nd, 2–5 3rd) | 800: 2nd |

With one set per session, session volume equals set volume. Mentions are ranked like medals (§5.1) but give no medal; "best" is the place a gold would have been.

**The fastest 5K** (4.975 to 5.25 km)

| # | Run | Medal |
|---|---|---|
| 1 | 5.00 km, 25:00 | none: the first |
| 2 | 3.1 mi (4.989 km), 24:30 | gold |
| 3 | 5.30 km, 24:00 | not a 5K |
| 4 | 5.20 km, 24:45 | silver |
| 5 | 4.95 km, 23:00 | not a 5K |
| 6 | 5.00 km, moving 23:30, elapsed 26:00 | none: 4th, by elapsed time |
| 7 | 5.00 km on a treadmill, 22:00 | none: the first treadmill 5K |
| 8 | 5.00 km, 24:30 | silver: ties the best |

**Traps**
- 100 kg, then 220.5 lb: no medal. Then 222 lb (100.70 kg): gold.
- 100, 95, 102.5 (gold). Now add a forgotten 105 kg *before* them: the 102.5 becomes silver, and nothing else has a medal.
- Rating an old set RPE 8 changes no record (R-7).
- 13 reps has no e1RM but still counts for rep maxes 1–13. A set of 25 counts for 1–20.
- Three equal sets in one session are one effort.
- An exercise that appears twice in a session has one session volume.
- 23:30 on Sunday and 00:30 on Monday fall in different weeks, by the local time stored with each.
- Deleting the session that holds gold promotes the next one, and later medals are recomputed.

**Properties** (256 cases each)
- The board always matches a replay from zero, after any mix of log, edit, delete and import.
- Nothing on the board beats its number 1.
- Entries in one unit are always in exact order.
- The order in which workouts are *typed in* changes nothing; only their dates matter.
- Export, then import into an empty database: the same board and the same medals. The archive contains no records.

**Screens**
- Vitest: the badge's sentence for each family, every empty state, a failed read, and reduced motion.
- Playwright: a PR while logging, on the finish screen, then in the spotlight of the Records page; from the wall to a distance's top 10 and back, with focus on the same tile; an exercise created in the test appearing on the page; rearranging panels with only the keyboard; and **PROMPT-7's 11-action budget, now from the dashboard.**
- In the built app: every chart draws, with no CSP errors in the console.

**Mutations to try** before asking for a review: accept ties as wins, drop the kg/lb tolerance, count warm-ups, use moving time, count two efforts per session, and give the first result a medal. Each must fail a test.

## 7. Performance

- The budget in R-2, as a script the owner can run. Not a CI gate: shared runners are too noisy for it.
- In CI, test the number of SQL statements instead. It must not grow with the history.
- The dashboard with 10 years of data is ready within 500 ms in a release build, and panels load independently.

## 8. How to run this work

PROMPT-6 §7 and PROMPT-7 §7 apply: you own the plan, the integration and every claim. Reviews run on a frozen tree, and every finding is reproduced before it is fixed.

| Phase | Who | Gate |
|---|---|---|
| 0. Baseline, reading, and R-2's measurement | you | the numbers match; the budget is met, or the owner has decided |
| 1. 8a: golden tables **failing**, then rules, store, engine, IPC | you | each test was seen failing first |
| 2. 8a review | one rules reviewer | findings fixed, or declined with a reason |
| 3. 8b: tokens, the wall, a record's page, then medals in the flow | you | the owner has approved the look; a real workout on the dev database earns the right medals |
| 4. 8b review | one experience reviewer | as above |
| 5. 8c: R-8's spike, the frame, then panels one at a time | you | the spike's result is reported before the dependency is added |
| 6. 8c review | one experience and one accessibility reviewer, in parallel | as above |

- **The rules reviewer** gets §5.1–5.3 and the code, but not your tests. It writes its own examples and compares.
- **The experience reviewer** gets the built UI and real-looking data for three cases: a new user, one month and ten years. It reports every hesitation, and every place that looks like a generic template.
- **Show the owner the look early, twice.** In 8b, after the tokens, the spotlight, the Lifts wall and one exercise's page. In 8c, after the first two panels. Each time, send screenshots in dark and light, with a few records and with many, and wait for a yes before building the rest.

## 9. Engineering rules

PROMPT-3 §8, PROMPT-4 §8, PROMPT-5 §7, PROMPT-6 §8 and PROMPT-7 §8 apply unchanged. From PROMPT-7:
- **A label can be right by the rules and wrong for the user.** A set that did exactly what its target asked read as "below". Try each badge on a real week of training before you call it done.
- **Pin exact against tolerant.** A mutation that swapped them survived until a test used both units.
- **Say it once in the code and once in the docs.** The header of `session_verdicts.rs` says records are materialized. Update it with R-2.

**Intended commits**

*8a:* `feat(domain): volume and e1RM as record values` → `test(domain): golden records and medals` together with `feat(domain): rank efforts and award medals` → `feat(store): read the training history` → `feat(engine): records and medals` → `feat(desktop): IPC for records` → `docs`

*8b:* `feat(ui): design tokens` → `feat(ui): the records wall` → `feat(ui): a record's page` → `feat(ui): medals on sets and runs` → `feat(ui): the finish summary` → `docs`

*8c:* `feat(store): schema v4, the profile` → `feat(desktop): profile and dashboard queries` → `build(ui): add lightweight-charts` → `feat(ui): the dashboard frame` → `feat(ui): six panels` → `docs`

Each commit builds and passes on its own. Deliver them as patch series in `target/prompt-8-patches/`, checked to reproduce the working tree.

## 10. Definition of done

- [ ] Every §6 test passes, the mutations were tried, and no existing expected value changed.
- [ ] The Records page shows every exercise with a finished workout, all 14 run distances (road and treadmill), and the overall records. Each shows its PR on the wall, and one click opens its podium, its top 10, and then all of them. A test adds a new exercise and a first run at each distance and finds them all on the page.
- [ ] A PR shows its medal on the set, on the finish screen, in History and on the dashboard, and all four agree.
- [ ] The R-2 budget was measured, and the numbers are in the report.
- [ ] 8a and 8b add no migration and no dependency. 8c adds schema v4, with a frozen fixture, a backup and an upgrade test. The archive version doesn't change.
- [ ] The CSP is unchanged, and the TradingView notice is visible.
- [ ] Every check in the runbook's "Everything, before opening a PR" passes, and CI is green on Windows, macOS and Linux.
- [ ] The owner's manual check is done for each PR.
- [ ] Docs amended in their own commits: a new DD-18 (records and medals) and DD-19 (the dashboard), DD-14 and product §3.5 (R-2, the nine new distances), DD-05 (charts), DD-04 (v4), DD-06 (new commands), and open questions 3 and 7 closed.
- [ ] The final report covers: what was built; what was verified by running it versus only read; deviations with reasons; open risks; commit boundaries.

## 11. After this PR

1. **PR 9, best efforts inside a run.** Import GPX and TCX files, such as those in Strava's own account export, and find the fastest time at all 14 distances inside every run. This is what makes Strava's paid feature unnecessary. It needs stream storage, archive v2 and a change to D5 (endurance at summary level), so it gets its own decisions. FIT files are the hard part: many exports are FIT, and D1 rules out Garmin's SDK.
2. **PR 10, progress rate** (product §3.4): the trend, acceleration and plateaus, as a new dashboard panel.
3. **Measurements:** body weight first. It unlocks relative strength.
4. **The other tracking modes:** a form for each, with its records (product §3.5).
5. **Small items,** carried over from PROMPT-7 §10.
