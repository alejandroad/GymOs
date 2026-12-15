# The GymOs archive format, version 1

An archive is one file that holds everything you logged in GymOs. It is
plain text, so you can open it in any editor, and it is documented here, so
you can read it without GymOs.

- **File:** one JSON document (RFC 8259) in UTF-8 without a byte order mark.
  GymOs names it `GymOs <date>.json`.
- **Size:** at most 64 MiB (67,108,864 bytes).
- **Schema:** [`v1.schema.json`](v1.schema.json), generated from the code.
  It describes the shape of a file. The rules under "Rules across fields"
  go beyond what it can say.
- **Example:** [`archive_v1.json`](../../crates/gymos-archive/tests/fixtures/archive_v1.json),
  written by hand from this page. GymOs's tests read it and write it back
  byte for byte.

## What is in it, and what is not

It holds every exercise, every workout session with its entries and sets,
and every activity (runs, rides and so on).

It does not hold:

- **Deleted data.** A deleted session or run is gone from the archive too.
- **Derived data.** Verdicts, paces and records are computed from what you
  logged, so GymOs computes them again after an import.
- **Anything about the app,** such as settings, logs or backups.

## The document

```json
{
  "format": "gymos-archive",
  "version": 1,
  "exportedAt": "2026-12-13T18:04:05.678-06:00",
  "exercises": [],
  "sessions": [],
  "activities": []
}
```

| Field | Type | Meaning |
|---|---|---|
| `format` | text | Always `gymos-archive`. |
| `version` | integer | The version of this format: `1`. |
| `exportedAt` | timestamp | When the file was written. |
| `exercises` | list | Every [exercise](#exercise). |
| `sessions` | list | Every [session](#session). |
| `activities` | list | Every [activity](#activity). |

All six are required. The lists may be empty.

## How values are written

There are no fractional numbers anywhere, because many programs round them.
A value that can have decimals is text.

| Kind of value | Form | Example |
|---|---|---|
| **ID** | A UUID, in lowercase with hyphens. | `"019b1f3a-7c00-7000-8000-000000000001"` |
| **Timestamp** | RFC 3339, always with milliseconds and the local UTC offset at that moment: `YYYY-MM-DDThh:mm:ss.sss±hh:mm`. UTC is `+00:00`, not `Z`. The offset is within ±18:00. The year is 0000 to 9999, both locally and in UTC. | `"2026-12-01T07:30:00.000-06:00"` |
| **Load** | The number as it was typed, up to 2 decimals, and its unit: `kg` or `lb`. At most 1000 kg. | `{ "value": "102.5", "unit": "kg" }` |
| **Distance** | Metres, up to 3 decimals. More than 0, at most 1,000,000. | `"21097.5"` |
| **Time taken** | Whole seconds. | `5400` |
| **Code** | One of the lowercase words listed on this page. | `"top_set"` |
| **Name** | One line of 1 to 100 characters. | `"Bench Press"` |
| **Note** | 1 to 2,000 characters. May contain line breaks (`\n`) and tabs. | `"felt strong\nslept well"` |

- **Decimals** have no sign, no exponent and no leading zeros. GymOs writes
  them without trailing zeros (`"102.5"`, `"100"`) and also reads `"102.50"`.
- **Text** has no whitespace at either end: no character with the Unicode
  property `White_Space`, which includes tabs, line breaks and no-break
  spaces. It has no control characters (U+0000 to U+001F and U+007F to
  U+009F), other than the line breaks and tabs inside a note. Lengths count
  Unicode code points.
- **An optional value that isn't known is left out.** GymOs also reads
  `null` as "not known".

## Exercise

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | ID | yes | |
| `name` | name | yes | |
| `mode` | code | yes | How its sets are measured: see [tracking modes](#tracking-modes). |
| `scheme` | object | no | How it progresses. |
| `scheme.minReps`, `scheme.maxReps` | integer | yes | The rep range, 1 to 1000. The minimum is at most the maximum. |
| `scheme.increment` | load | yes | The load to add at the top of the range. More than 0. |

## Session

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | ID | yes | |
| `startedAt` | timestamp | yes | |
| `endedAt` | timestamp | no | Left out while the session is unfinished. Not before `startedAt`. |
| `title` | name | no | |
| `template` | ID | no | The template it was started from. Templates are not in the archive. |
| `deload` | true or false | yes | Whether you marked it as a deload. |
| `note` | note | no | |
| `source` | source | yes | See [source](#source). |
| `entries` | list | yes | The exercises done, in order. |

### Entry

One exercise within a session. The same exercise may appear more than once.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | ID | yes | |
| `exercise` | ID | yes | The exercise done. |
| `mode` | code | yes | The exercise's tracking mode, which decides the fields of every set below. |
| `note` | note | no | |
| `sets` | list | yes | The sets, in order. |

### Set

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | ID | yes | |
| `type` | code | yes | `warmup`, `working`, `drop`, `failure`, `top_set` or `backoff`. |
| `load` | load | by mode | The load lifted, held or carried. |
| `addedLoad` | load | by mode | Load added to body weight. |
| `assistance` | load | by mode | Load taken off body weight by a band or machine. |
| `reps` | integer | by mode | 1 to 1000. |
| `durationSeconds` | integer | by mode | 1 to 86,400 (24 hours). |
| `distanceMetres` | distance | by mode | |
| `effort` | object | no | Exactly one of `{ "rpe": "8.5" }` (text, `"1"` to `"10"` in steps of 0.5, with at most one decimal) or `{ "rir": 2 }` (an integer, 0 to 10 reps in reserve). |
| `note` | note | no | |

### Tracking modes

A set has exactly the measurements of its entry's mode. Any other one is an
error.

| `mode` | For example | Required | Optional |
|---|---|---|---|
| `weight_reps` | bench press | `load`, `reps` | |
| `bodyweight_reps` | push-up | `reps` | |
| `weighted_bodyweight` | weighted pull-up | `addedLoad`, `reps` | |
| `assisted_bodyweight` | assisted pull-up | `assistance`, `reps` | |
| `duration` | plank | `durationSeconds` | `load` |
| `distance_load` | farmer's carry | `load`, `distanceMetres` | `durationSeconds` |
| `reps_only` | burpees | `reps` | |
| `time_reps` | swings in a minute | `reps`, `durationSeconds` | |

## Activity

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | ID | yes | |
| `kind` | code | yes | See below. |
| `startedAt` | timestamp | yes | |
| `elapsedSeconds` | integer | yes | Start to finish, stops included. 1 to 604,800 (7 days). |
| `movingSeconds` | integer | no | Time spent moving. At least 1, at most `elapsedSeconds`. |
| `distanceMetres` | distance | no | Only for kinds that cover a distance. |
| `elevationGainMetres` | integer | no | 0 to 20,000. |
| `averageHeartRate` | integer | no | Beats per minute, 20 to 250. |
| `maxHeartRate` | integer | no | 20 to 250, and not below `averageHeartRate`. |
| `energyKcal` | integer | no | 0 to 20,000. |
| `perceivedEffort` | integer | no | How hard it felt, 1 to 10. |
| `environment` | code | no | `indoor` or `outdoor`. |
| `title` | name | no | |
| `note` | note | no | |
| `linkedSession` | ID | no | The session this activity summarizes. Only for `strength_training`. |
| `source` | source | yes | See [source](#source). |

Kinds that may have a distance: `run`, `ride`, `swim`, `walk`, `hike`,
`row`, `elliptical`, `paddle`, `ski`, `skate`, `team_sport`, `golf`,
`other`.

Kinds that may not: `stair_stepper`, `strength_training`, `hiit`,
`pilates`, `yoga`, `dance`, `combat`, `climbing`, `racket_sport`.

## Source

Where a session or activity came from. It is either the text `"manual"`
(typed into GymOs) or an import from another app:

```json
{ "import": { "format": "strong", "importerVersion": 3 } }
```

`format` is `strong`, `hevy`, `garmin_activities` or `garmin_vo2max`.
`importerVersion` is an integer from 0 to 65,535. Importing an archive
changes neither: a workout you typed stays `manual`.

## Rules across fields

- An ID is used once per kind of thing in the whole file: no two exercises,
  sessions, entries, sets or activities share one. An entry or a set
  belongs to one session only.
- An entry's `exercise` is in the archive, or already in the GymOs that
  imports it, and has the same `mode`.
- A `linkedSession` is in the archive, or known to the GymOs that imports it.

## What GymOs writes

Exporting the same data twice gives the same bytes, apart from `exportedAt`:

- Exercises, sessions and activities are sorted by ID. Entries and sets stay
  in the order they were done.
- Fields come in the order of the tables above.
- The file is indented by two spaces, text is not escaped beyond what JSON
  requires, and the file ends with a line break.

None of this matters when reading: GymOs accepts any order and any layout.

## What GymOs does when importing

Nothing is written until the whole file has been checked. Each exercise,
session and activity is compared with the database by ID:

| In the database | What happens |
|---|---|
| Not there | It is added. |
| There, and identical | Nothing. Importing a file twice changes nothing. |
| Deleted there | It is skipped. An import never brings back what you deleted. |
| There, but different | **The whole import is refused** and nothing is written. |
| Not there, but one of its entry or set IDs belongs to another session, even a deleted one | **The whole import is refused.** |

A link to a session that was deleted counts as no link.

## Versions

Any change to the format, even a new optional field, is a new `version`.
GymOs refuses a file with a newer version than it knows, and a file with a
field this page doesn't list, instead of dropping what it doesn't
understand. Newer versions of GymOs will keep reading version 1.
