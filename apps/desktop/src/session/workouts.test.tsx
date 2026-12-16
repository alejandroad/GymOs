/**
 * Starting, finding, dating and finishing workouts in the app, over mocked
 * IPC: "Start again", "When", the question at Finish, the details form,
 * the lists and the exercise picker.
 */
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { App } from "../App";
import type { ExerciseDto, MockCommandHandlers, SessionDto } from "../bindings";
import { parseLocalTime, toLocalTime } from "../format";
import { AT, BENCH, type FakeBackend, installFakeBackend, rustError } from "../test/fakeBackend";
import { findExercises } from "./findExercises";
import { toChanges, sessionDraft } from "./sessionDraft";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

const exercise = (id: string, name: string): ExerciseDto => ({ id, name, mode: "weightReps", scheme: null });
const SQUAT = exercise("squat", "Squat");
const CURL = exercise("curl", "Élévation latérale");

function workout(id: string, changes: Partial<SessionDto> = {}): SessionDto {
  return {
    id,
    startedAt: AT,
    endedAt: { utcMs: AT.utcMs + HOUR, offsetMin: AT.offsetMin },
    title: "Push day",
    note: null,
    template: null,
    deload: false,
    source: { kind: "manual" },
    entries: [BENCH, SQUAT].map(({ id: done }, index) => ({
      id: `${id}-${String(index)}`,
      exercise: done,
      mode: "weightReps",
      note: null,
      sets: [
        {
          id: `${id}-set-${String(index)}`,
          setType: "working",
          metrics: { mode: "weightReps", load: { hundredths: 10_000, unit: "kg" }, reps: 8 },
          effort: null,
          note: null,
        },
      ],
    })),
    ...changes,
  };
}

function open(sessions: SessionDto[], overrides: Partial<MockCommandHandlers> = {}): FakeBackend {
  const backend = installFakeBackend(overrides);
  backend.exercises.push(SQUAT, CURL);
  for (const session of sessions) {
    backend.sessions.set(session.id, structuredClone(session));
  }
  render(<App />);
  return backend;
}

describe("the start screen", () => {
  it("starts a past workout again with one click, and a retry starts only one", async () => {
    const ids: string[] = [];
    const repeats: (string | null)[] = [];
    open([workout("old")], {
      startSession: ({ commandId, session }) => {
        ids.push(commandId);
        repeats.push(session.repeat);
        throw rustError("STORAGE_FAILED");
      },
    });
    const recent = await screen.findByRole("region", { name: "Recent workouts" });
    expect(recent).toHaveTextContent("2 sets · Bench Press, Squat");
    const user = userEvent.setup();
    await user.click(within(recent).getByRole("button", { name: /^Start again: Push day, / }));
    await user.click(await screen.findByRole("button", { name: "Try again" }));
    await vi.waitFor(() => {
      expect(ids).toHaveLength(2);
    });
    expect(new Set(ids).size).toBe(1);
    expect(repeats).toEqual(["old", "old"]);
  });

  it("opens the new session with the same exercises and no sets", async () => {
    open([workout("old")]);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: /^Start again/ }));
    expect(await screen.findByRole("heading", { level: 1, name: "Push day" })).toHaveFocus();
    expect(screen.getByRole("region", { name: "Bench Press" })).toHaveTextContent("No sets yet.");
    expect(screen.getByRole("region", { name: "Squat" })).toHaveTextContent("No sets yet.");
  });

  it("shows every Start again alike, so none looks like a different action", async () => {
    open([workout("a", { title: "Push day" }), workout("b", { title: "Upper Body" }), workout("c", { title: "Legs" })]);
    const recent = await screen.findByRole("region", { name: "Recent workouts" });
    await vi.waitFor(() => {
      expect(within(recent).getAllByRole("button", { name: /^Start again/ })).toHaveLength(3);
    });
    const looks = within(recent)
      .getAllByRole("button", { name: /^Start again/ })
      .map((button) => button.className);
    expect(new Set(looks)).toEqual(new Set(["secondary"]));
  });

  it("doesn't offer a workout with nothing to repeat", async () => {
    open([workout("empty", { entries: [] })]);
    await screen.findByRole("button", { name: "Start session" });
    await expect.poll(() => screen.queryByRole("button", { name: /^Start again/ })).toBeNull();
  });

  it("lists every session in progress, also one older than a finished one", async () => {
    open([
      workout("newest", { title: "Leg day" }),
      workout("a", { title: "Forgotten", endedAt: null, startedAt: { ...AT, utcMs: AT.utcMs - 48 * HOUR } }),
      workout("b", { title: "Also open", endedAt: null, startedAt: { ...AT, utcMs: AT.utcMs - 24 * HOUR } }),
    ]);
    const open_ = await screen.findByRole("region", { name: "In progress" });
    expect(within(open_).getAllByRole("listitem")).toHaveLength(2);
    await userEvent.click(within(open_).getByRole("button", { name: /^Resume session: Forgotten/ }));
    expect(await screen.findByRole("heading", { level: 1, name: "Forgotten" })).toBeInTheDocument();
  });

  it("only offers finished workouts to start again", async () => {
    open([workout("a", { endedAt: null }), workout("b", { endedAt: null }), workout("old", { title: "Leg day" })]);
    const recent = await screen.findByRole("region", { name: "Recent workouts" });
    expect(within(recent).getAllByRole("listitem")).toHaveLength(1);
    expect(recent).toHaveTextContent("Leg day");
  });

  it("says so when sessions in progress can't be looked up", async () => {
    open([workout("a", { endedAt: null })], {
      unfinishedSessions: () => {
        throw rustError("STORAGE_FAILED");
      },
    });
    expect(await screen.findByText(/Sessions in progress couldn't be read/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start session" })).toBeEnabled();
  });

  it("starts a workout on the day it happened", async () => {
    const backend = open([]);
    fireEvent.change(await screen.findByLabelText("When (leave empty for now)"), {
      target: { value: "2026-03-04T18:30" },
    });
    await userEvent.click(screen.getByRole("button", { name: "Start session" }));
    await screen.findByRole("button", { name: "Finish session" });
    const [started] = [...backend.sessions.values()];
    expect(started && toLocalTime(started.startedAt)).toBe("2026-03-04T18:30");
  });

  it("says in words that a start can't be in the future", async () => {
    open([], {
      startSession: () => {
        throw rustError("INVALID_INPUT", "startedAt");
      },
    });
    await userEvent.click(await screen.findByRole("button", { name: "Start session" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The start can't be in the future.");
  });
});

describe("finishing", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });
  const inProgress = workout("now", { endedAt: null });
  /** The app, open on a session that started this long ago. */
  async function startedAgo(ms: number, session = inProgress): Promise<FakeBackend> {
    vi.spyOn(Date, "now").mockReturnValue(session.startedAt.utcMs + ms);
    const backend = open([session]);
    await userEvent.click(await screen.findByRole("button", { name: "Finish session" }));
    return backend;
  }

  it("doesn't ask about a workout of 3:59", async () => {
    const backend = await startedAgo(4 * HOUR - MINUTE);
    await screen.findByRole("region", { name: "Did you progress?" });
    expect(backend.writes.map(([command]) => command)).toEqual(["finish_session"]);
  });

  it("asks when one of 4:01 ended, and saves that time", async () => {
    const backend = await startedAgo(4 * HOUR + MINUTE);
    const ended = screen.getByLabelText(/^When did it end\?/);
    expect(ended).toHaveFocus();
    expect(backend.writes).toEqual([]);

    /* The start is only where the field begins: it isn't an answer. */
    await userEvent.click(screen.getByRole("button", { name: "Finish session" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Enter when the session ended.");
    expect(backend.writes).toEqual([]);

    const at = toLocalTime({ utcMs: AT.utcMs + HOUR, offsetMin: -new Date(AT.utcMs + HOUR).getTimezoneOffset() });
    fireEvent.change(ended, { target: { value: at } });
    await userEvent.click(screen.getByRole("button", { name: "Finish session" }));
    await screen.findByRole("region", { name: "Did you progress?" });
    expect(backend.sessions.get("now")?.endedAt).toEqual(parseLocalTime(at, inProgress.startedAt));
  });

  it("doesn't take the old start for an answer after the start is corrected", async () => {
    const backend = await startedAgo(10 * HOUR);
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Edit details" }));
    const form = screen.getByRole("form", { name: "Edit session details" });
    const earlier = { utcMs: AT.utcMs - 2 * HOUR, offsetMin: AT.offsetMin };
    fireEvent.change(within(form).getByLabelText("Started"), { target: { value: toLocalTime(earlier) } });
    await user.click(within(form).getByRole("button", { name: "Save" }));
    await screen.findByRole("button", { name: "Edit details" });
    await user.click(screen.getByRole("button", { name: "Finish session" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Enter when the session ended.");
    expect(backend.sessions.get("now")?.endedAt).toBeNull();
  });

  it("asks afresh when the question is opened again", async () => {
    await startedAgo(5 * HOUR);
    const field = () => screen.findByLabelText(/^When did it end\?/);
    fireEvent.change(await field(), { target: { value: "2026-11-23T12:34" } });
    await userEvent.keyboard("{Escape}");
    await userEvent.click(await screen.findByRole("button", { name: "Finish session" }));
    expect(await field()).toHaveValue(toLocalTime(AT));
  });

  it("reads the session again if finishing failed, because it may have worked", async () => {
    const [done, skipped] = inProgress.entries;
    const entries = done && skipped ? [done, { ...skipped, sets: [] }] : [];
    for (const [ago, button] of [
      [HOUR, "Dismiss"],
      [5 * HOUR, "Keep going"],
    ] as const) {
      vi.spyOn(Date, "now").mockReturnValue(AT.utcMs + ago);
      const backend: FakeBackend = open([{ ...inProgress, entries }], {
        finishSession: ({ session }) => {
          /* Applied, but the reply is lost. */
          const stored = backend.sessions.get(session);
          if (stored !== undefined && done !== undefined) {
            stored.endedAt = { ...AT, utcMs: AT.utcMs + HOUR };
            stored.entries = [done];
          }
          throw rustError("STORAGE_FAILED");
        },
      });
      const finish = () => screen.findByRole("button", { name: "Finish session" });
      await userEvent.click(await finish());
      if (button === "Keep going") {
        fireEvent.change(screen.getByLabelText(/^When did it end\?/), { target: { value: "2026-11-23T23:34" } });
        await userEvent.click(await finish());
      }
      await screen.findByRole("alert");
      await userEvent.click(screen.getByRole("button", { name: button }));
      await vi.waitFor(() => {
        expect(screen.queryByRole("region", { name: "Squat" })).toBeNull();
      });
      expect(screen.queryByRole("button", { name: "Finish session" })).toBeNull();
      cleanup();
    }
  });

  it("leaves the session as it is when the question is cancelled", async () => {
    const backend = await startedAgo(5 * HOUR);
    await userEvent.keyboard("{Escape}");
    expect(await screen.findByRole("button", { name: "Finish session" })).toHaveFocus();
    expect(backend.writes).toEqual([]);
  });

  it("says before how many exercises will be removed", async () => {
    const [done, skipped] = inProgress.entries;
    const entries = done && skipped ? [done, { ...skipped, sets: [] }, { ...skipped, id: "kept", note: "sore", sets: [] }] : [];
    open([{ ...inProgress, entries }]);
    expect(await screen.findByRole("button", { name: "Finish session" })).toHaveAccessibleDescription(
      "1 exercise without sets will be removed: Squat.",
    );
  });
});

describe("a session's details", () => {
  it("are corrected, and an untouched time is sent back exactly as stored", async () => {
    const backend = open([workout("old", { startedAt: { ...AT, utcMs: AT.utcMs + 12_345 } })]);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "History" }));
    await user.click(await screen.findByRole("button", { name: /^Push day, / }));
    await user.click(await screen.findByRole("button", { name: "Edit details" }));
    const form = screen.getByRole("form", { name: "Edit session details" });
    await user.clear(within(form).getByLabelText("Title"));
    await user.type(within(form).getByLabelText("Note"), "Slept badly");
    await user.click(within(form).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Slept badly")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Edit details" })).toHaveFocus();
    const stored = backend.sessions.get("old");
    expect(stored?.title).toBeNull();
    expect(stored?.startedAt.utcMs).toBe(AT.utcMs + 12_345);
    expect(stored?.endedAt?.utcMs).toBe(AT.utcMs + HOUR);
  });

  it("can be saved after the session was finished meanwhile", async () => {
    vi.spyOn(Date, "now").mockReturnValue(AT.utcMs + HOUR);
    const backend = open([workout("now", { endedAt: null })]);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Edit details" }));
    await user.type(screen.getByLabelText("Note"), "Slept badly");
    await user.click(screen.getByRole("button", { name: "Finish session" }));
    await screen.findByRole("region", { name: "Did you progress?" });
    await user.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByRole("button", { name: "Edit details" });
    expect(backend.sessions.get("now")?.note).toBe("Slept badly");
    expect(backend.sessions.get("now")?.endedAt).toEqual({ utcMs: AT.utcMs + HOUR, offsetMin: AT.offsetMin });
  });

  it("are read again when a failed save is cancelled, because it may have worked", async () => {
    const backend: FakeBackend = open([workout("now", { endedAt: null })], {
      editSession: ({ session, changes }) => {
        Object.assign(backend.sessions.get(session) ?? {}, { title: changes.title });
        throw rustError("STORAGE_FAILED");
      },
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Edit details" }));
    await user.type(screen.getByLabelText("Title"), " 2{Enter}");
    await screen.findByRole("alert");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Push day 2" })).toBeInTheDocument();
  });

  it("don't include an end the user left alone, and need both times", () => {
    const session = workout("old");
    const draft = sessionDraft(session);
    expect(toChanges(draft, session)).toMatchObject({ startedAt: session.startedAt, endedAt: null });
    expect(toChanges({ ...draft, started: "" }, session)).toBe("Enter when the session started.");
    expect(toChanges({ ...draft, ended: "" }, session)).toBe("Enter when the session ended.");
  });
});

describe("correcting what was refused", () => {
  /** Every call, in order: its command ID and everything else it sent. */
  type Sent = [string, unknown][];
  const refusing = (sent: Sent) => ({ commandId, ...rest }: { commandId: string }) => {
    sent.push([commandId, rest]);
    throw rustError("STORAGE_FAILED");
  };
  /** After a failure, different values are a new command, not a retry of the old one. */
  async function expectTwoCommands(sent: Sent) {
    await vi.waitFor(() => {
      expect(sent).toHaveLength(2);
    });
    expect(sent[1]?.[0]).not.toBe(sent[0]?.[0]);
    expect(sent[1]?.[1]).not.toEqual(sent[0]?.[1]);
  }

  it("sends a new session's corrected values", async () => {
    const sent: Sent = [];
    open([], { startSession: refusing(sent) });
    const title = await screen.findByLabelText("Title (optional)");
    await userEvent.type(title, "Pus{Enter}");
    await screen.findByRole("alert");
    await userEvent.type(title, "h{Enter}");
    await expectTwoCommands(sent);
  });

  it("repeats the workout chosen now", async () => {
    const sent: Sent = [];
    open([workout("a"), workout("b", { title: "Leg day" })], { startSession: refusing(sent) });
    await userEvent.click(await screen.findByRole("button", { name: /^Start again: Push day/ }));
    await screen.findByRole("alert");
    await userEvent.click(screen.getByRole("button", { name: /^Start again: Leg day/ }));
    await expectTwoCommands(sent);
  });

  it("sends the corrected details", async () => {
    const sent: Sent = [];
    open([workout("now", { endedAt: null })], { editSession: refusing(sent) });
    await userEvent.click(await screen.findByRole("button", { name: "Edit details" }));
    await userEvent.type(screen.getByLabelText("Title"), "s{Enter}");
    await screen.findByRole("alert");
    await userEvent.type(screen.getByLabelText("Title"), "!{Enter}");
    await expectTwoCommands(sent);
  });

  it("finishes at the corrected time", async () => {
    const sent: Sent = [];
    vi.spyOn(Date, "now").mockReturnValue(AT.utcMs + 10 * HOUR);
    open([workout("now", { endedAt: null })], { finishSession: refusing(sent) });
    await userEvent.click(await screen.findByRole("button", { name: "Finish session" }));
    for (const time of ["2026-11-23T20:00", "2026-11-23T21:00"]) {
      fireEvent.change(screen.getByLabelText(/^When did it end\?/), { target: { value: time } });
      await userEvent.click(screen.getByRole("button", { name: "Finish session" }));
      await screen.findByRole("alert");
    }
    await expectTwoCommands(sent);
  });

  it("adds the exercise chosen now", async () => {
    const sent: Sent = [];
    open([workout("now", { endedAt: null, entries: [] })], { addExercise: refusing(sent) });
    await userEvent.click(await screen.findByRole("button", { name: "Add Squat" }));
    await screen.findByRole("alert");
    await userEvent.click(screen.getByRole("button", { name: "Add Bench Press" }));
    await expectTwoCommands(sent);
  });
});

describe("times", () => {
  it("are corrected in the zone they were recorded in", () => {
    const here = -new Date(AT.utcMs).getTimezoneOffset();
    const tokyo = { utcMs: AT.utcMs, offsetMin: here === 540 ? 600 : 540 };
    const session = workout("old", { startedAt: tokyo, endedAt: { ...tokyo, utcMs: AT.utcMs + HOUR } });
    const ended = toLocalTime({ ...tokyo, utcMs: AT.utcMs + 2 * HOUR });
    const changes = toChanges({ ...sessionDraft(session), ended }, session);
    expect(changes).toMatchObject({ endedAt: { offsetMin: tokyo.offsetMin } });
  });

  it("stay on their side of the hour that repeats when clocks go back", () => {
    vi.stubEnv("TZ", "Europe/Madrid");
    /* 02:10 and 02:50, the second time round (UTC+1). */
    const second = { utcMs: Date.UTC(2026, 9, 25, 1, 10), offsetMin: 60 };
    expect(new Date(second.utcMs).getTimezoneOffset()).toBe(-60);
    expect(parseLocalTime("2026-10-25T02:45", second)).toEqual({
      utcMs: Date.UTC(2026, 9, 25, 1, 45),
      offsetMin: 60,
    });
    /* An hour that only exists once has only one offset. */
    expect(parseLocalTime("2026-10-24T02:45", second)?.offsetMin).toBe(120);
    vi.unstubAllEnvs();
  });
});

describe("history", () => {
  it("says what each session was without opening it, and starts one again", async () => {
    const backend = open([workout("old", { deload: true })]);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "History" }));
    const row = await within(await screen.findByRole("list", { name: "Past sessions" })).findByRole("listitem");
    expect(row).toHaveTextContent("Push day");
    expect(row).toHaveTextContent("2 sets · Bench Press, Squat");
    expect(row).toHaveTextContent("Deload");
    await user.click(within(row).getByRole("button", { name: /^Push day, / }));
    await user.click(await screen.findByRole("button", { name: "Start again" }));
    expect(await screen.findByRole("button", { name: "Finish session" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Current session" })).toHaveAttribute("aria-current", "page");
    expect(backend.sessions.size).toBe(2);
  });
});

describe("the exercise picker", () => {
  const names = (typed: string) =>
    findExercises([BENCH, exercise("i", "Incline Bench Press"), CURL, SQUAT], typed).matches.map((e) => e.name);

  it("ignores case, accents and word order, and puts the closest first", () => {
    expect(names("bench")).toEqual(["Bench Press", "Incline Bench Press"]);
    expect(names("elevation")).toEqual(["Élévation latérale"]);
    expect(names("press inc")).toEqual(["Incline Bench Press"]);
    expect(names("quat")).toEqual(["Squat"]);
    expect(names("deadlift")).toEqual([]);
    expect(findExercises([SQUAT], " SQUAT ").exact).toBe(true);
    expect(findExercises([SQUAT], "squa").exact).toBe(false);
  });

  it("adds the first match with Enter", async () => {
    const backend = open([workout("now", { endedAt: null, entries: [] })]);
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Add an exercise"), "squ{Enter}");
    expect(await screen.findByRole("region", { name: "Squat" })).toBeInTheDocument();
    expect(screen.getByLabelText("Add an exercise")).toHaveValue("");
    expect(backend.sessions.get("now")?.entries.map((e) => e.exercise)).toEqual([SQUAT.id]);
  });

  it("offers to create what isn't there, with the name filled in", async () => {
    const backend = open([workout("now", { endedAt: null, entries: [] })]);
    const user = userEvent.setup();
    const field = await screen.findByLabelText("Add an exercise");
    await user.type(field, "bench");
    expect(screen.getByRole("button", { name: "Create “bench”" })).toBeInTheDocument();
    await user.type(field, " press");
    expect(screen.queryByRole("button", { name: /^Create/ })).toBeNull();

    await user.clear(field);
    await user.type(field, "Deadlift{Enter}");
    expect(screen.getByLabelText("Name")).toHaveValue("Deadlift");
    expect(backend.writes).toEqual([]);
    await user.click(screen.getByRole("button", { name: "Create and add" }));
    expect(await screen.findByRole("region", { name: "Deadlift" })).toBeInTheDocument();
  });
});
