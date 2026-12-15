/**
 * Correcting a session in the app, over mocked IPC: edits keep what they
 * don't touch, retries reuse their command ID and never hit another target,
 * and Cancel sends nothing.
 */
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { App } from "../App";
import type { LoggedSetDto, MockCommandHandlers, NewSetDto, SessionDto } from "../bindings";
import { AT, BENCH, type FakeBackend, installFakeBackend, noGuide, rustError } from "../test/fakeBackend";

function set(id: string, kg: number, note: string | null = null): LoggedSetDto {
  return {
    id,
    setType: "working",
    metrics: { mode: "weightReps", load: { hundredths: kg * 100, unit: "kg" }, reps: 8 },
    effort: null,
    note,
  };
}

const UNFINISHED: SessionDto = {
  id: "session-1",
  startedAt: AT,
  endedAt: null,
  title: "Push day",
  note: null,
  template: null,
  deload: false,
  source: { kind: "manual" },
  entries: [
    {
      id: "entry-1",
      exercise: BENCH.id,
      mode: "weightReps",
      note: null,
      sets: [set("set-a", 100, "paused"), set("set-b", 1000)],
    },
  ],
};

/** The app, resumed into an unfinished session with two sets. */
async function resumed(overrides: Partial<MockCommandHandlers> = {}): Promise<FakeBackend> {
  const backend = installFakeBackend(overrides);
  backend.sessions.set(UNFINISHED.id, structuredClone(UNFINISHED));
  render(<App />);
  await screen.findByText("100 kg × 8");
  return backend;
}

describe("starting the app", () => {
  it("resumes an unfinished session", async () => {
    await resumed();
    expect(screen.getByRole("heading", { name: "Push day" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Current session" })).toBeInTheDocument();
  });

  it("offers a new session when the newest one is finished", async () => {
    const backend = installFakeBackend();
    backend.sessions.set(UNFINISHED.id, { ...structuredClone(UNFINISHED), endedAt: AT });
    render(<App />);
    expect(await screen.findByRole("button", { name: "Start session" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Resume session/ })).toBeNull();
  });

  it("still allows a new session when the history can't be read", async () => {
    installFakeBackend({
      listSessions: () => {
        throw rustError("STORAGE_FAILED");
      },
      unfinishedSessions: () => {
        throw rustError("STORAGE_FAILED");
      },
    });
    render(<App />);
    expect(await screen.findByRole("button", { name: "Start session" })).toBeInTheDocument();
  });

  it("leads back to a session that was left for now", async () => {
    const user = userEvent.setup();
    await resumed();
    await user.click(screen.getByRole("button", { name: "Leave for now" }));
    await user.click(await screen.findByRole("button", { name: /^Resume session/ }));
    expect(await screen.findByRole("heading", { name: "Push day" })).toHaveFocus();
  });
});

describe("last time", () => {
  it("is shown next to the exercise and fills in the load, never the reps", async () => {
    const backend = installFakeBackend({
      entryGuide: ({ entry }) => ({
        ...noGuide(entry),
        baseline: {
          session: "old",
          startedAt: AT,
          rule: { kind: "sameExercise" },
          entry: { id: "old-entry", exercise: BENCH.id, mode: "weightReps", note: null, sets: [set("old-set", 95)] },
        },
      }),
    });
    const [entry] = UNFINISHED.entries;
    backend.sessions.set(UNFINISHED.id, structuredClone({ ...UNFINISHED, entries: entry ? [{ ...entry, sets: [] }] : [] }));
    render(<App />);
    expect(await screen.findByRole("list", { name: "Last time: Bench Press" })).toHaveTextContent("95 kg × 8");
    const form = screen.getByRole("form", { name: "Log a set of Bench Press" });
    expect(within(form).getByLabelText("Load")).toHaveValue("95");
    expect(within(form).getByLabelText("Unit")).toHaveValue("kg");
    expect(within(form).getByLabelText("Reps")).toHaveValue("");
  });

  it("doesn't block logging when it can't be read", async () => {
    const user = userEvent.setup();
    const backend = await resumed({
      entryGuide: () => {
        throw rustError("STORAGE_FAILED");
      },
    });
    expect(await screen.findByText(/Last time couldn't be read/)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
    const form = screen.getByRole("form", { name: "Log a set of Bench Press" });
    await user.type(within(form).getByLabelText("Reps"), "6{Enter}");
    await vi.waitFor(() => {
      expect(backend.sessions.get(UNFINISHED.id)?.entries[0]?.sets).toHaveLength(3);
    });
  });

  it("reads as the first time when there is no baseline", async () => {
    await resumed();
    expect(await screen.findByText("First time")).toBeInTheDocument();
  });
});

describe("editing a set", () => {
  it("keeps the note and sends the complete set", async () => {
    const user = userEvent.setup();
    const backend = await resumed();
    await user.click(screen.getByRole("button", { name: "Edit set 1 of Bench Press" }));
    const form = screen.getByRole("form", { name: "Edit set 1 of Bench Press" });
    await user.clear(within(form).getByLabelText("Reps"));
    await user.type(within(form).getByLabelText("Reps"), "9{Enter}");
    expect(await screen.findByText("100 kg × 9")).toBeInTheDocument();
    expect(backend.sessions.get(UNFINISHED.id)?.entries[0]?.sets[0]).toEqual({
      ...set("set-a", 100, "paused"),
      metrics: { mode: "weightReps", load: { hundredths: 10_000, unit: "kg" }, reps: 9 },
    });
    expect(screen.getByRole("button", { name: "Edit set 1 of Bench Press" })).toHaveFocus();
  });

  it("retries with the same command ID, and changed values are a new command", async () => {
    const user = userEvent.setup();
    const sent: { commandId: string; values: NewSetDto }[] = [];
    await resumed({
      editSet: ({ commandId, values }) => {
        sent.push({ commandId, values });
        throw rustError("STORAGE_FAILED");
      },
    });
    await user.click(screen.getByRole("button", { name: "Edit set 2 of Bench Press" }));
    const form = screen.getByRole("form", { name: "Edit set 2 of Bench Press" });
    await user.click(within(form).getByRole("button", { name: "Save" }));
    await user.click(await within(form).findByRole("button", { name: "Try again" }));
    await user.type(within(form).getByLabelText("Reps"), "0");
    await user.click(within(form).getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
      expect(sent).toHaveLength(3);
    });
    expect(sent[1]?.commandId).toBe(sent[0]?.commandId);
    expect(sent[2]?.commandId).not.toBe(sent[0]?.commandId);
    expect(sent[2]?.values.metrics).toMatchObject({ reps: 80 });
  });
});

it("saves what was typed after a failure, and Cancel sends nothing", async () => {
  const user = userEvent.setup();
  const notes: (string | null)[] = [];
  await resumed({
    editSet: ({ values }) => {
      notes.push(values.note);
      throw rustError("STORAGE_FAILED");
    },
  });
  await user.click(screen.getByRole("button", { name: "Edit set 2 of Bench Press" }));
  const form = screen.getByRole("form", { name: "Edit set 2 of Bench Press" });
  await user.click(within(form).getByRole("button", { name: "Save" }));
  await within(form).findByRole("alert");
  await user.type(within(form).getByLabelText("Note"), "elbow pain");
  await user.click(within(form).getByRole("button", { name: "Try again" }));
  await vi.waitFor(() => {
    expect(notes).toEqual([null, "elbow pain"]);
  });
  await user.click(within(form).getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("form", { name: "Edit set 2 of Bench Press" })).toBeNull();
  expect(notes).toHaveLength(2);
});

describe("deleting", () => {
  it("shows the truth after cancelling a delete whose reply was lost", async () => {
    const user = userEvent.setup();
    const backend = await resumed({
      deleteSet: () => {
        backend.sessions.get(UNFINISHED.id)?.entries[0]?.sets.pop();
        throw rustError("INTERNAL");
      },
    });
    await user.click(screen.getByRole("button", { name: "Delete set 2 of Bench Press" }));
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    await screen.findByRole("button", { name: "Try again" });
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    await vi.waitFor(() => {
      expect(screen.queryByText("1000 kg × 8")).toBeNull();
    });
  });

  it("asks first, names the set, and Cancel sends nothing", async () => {
    const user = userEvent.setup();
    const backend = await resumed();
    const trigger = screen.getByRole("button", { name: "Delete set 2 of Bench Press" });
    await user.click(trigger);
    const question = screen.getByRole("alertdialog", { name: "Delete set 2 of Bench Press, 1000 kg × 8?" });
    expect(within(question).getByRole("button", { name: "Cancel" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(trigger).toHaveFocus();

    await user.click(trigger);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(backend.writes).toEqual([]);
  });

  it("never resends a failed delete for another set", async () => {
    const user = userEvent.setup();
    const sent: { commandId: string; set: string }[] = [];
    await resumed({
      deleteSet: ({ commandId, set: target }) => {
        sent.push({ commandId, set: target });
        throw rustError("STORAGE_FAILED");
      },
    });
    for (const n of ["1", "2"]) {
      await user.click(screen.getByRole("button", { name: `Delete set ${n} of Bench Press` }));
      const question = screen.getByRole("alertdialog", { name: new RegExp(`set ${n} `) });
      await user.click(within(question).getByRole("button", { name: "Delete" }));
      await user.click(await within(question).findByRole("button", { name: "Try again" }));
    }
    expect(sent.map((s) => s.set)).toEqual(["set-a", "set-a", "set-b", "set-b"]);
    expect(sent[1]?.commandId).toBe(sent[0]?.commandId);
    expect(sent[3]?.commandId).toBe(sent[2]?.commandId);
    expect(sent[2]?.commandId).not.toBe(sent[0]?.commandId);
  });

  it("removes an exercise, then the session", async () => {
    const user = userEvent.setup();
    const backend = await resumed();
    await user.click(screen.getByRole("button", { name: "Remove Bench Press" }));
    const remove = screen.getByRole("alertdialog", { name: "Remove Bench Press and its 2 sets from this session?" });
    await user.click(within(remove).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => {
      expect(screen.queryByRole("region", { name: "Bench Press" })).toBeNull();
    });
    expect(screen.getByRole("heading", { name: "Push day" })).toHaveFocus();

    await user.click(screen.getByRole("button", { name: "Delete session" }));
    const question = screen.getByRole("alertdialog", { name: /^Delete Push day from .*, with 0 exercises and 0 sets\?$/ });
    await user.click(within(question).getByRole("button", { name: "Delete" }));
    expect(await screen.findByRole("heading", { name: "Log a session" })).toHaveFocus();
    expect(backend.sessions.size).toBe(0);
  });
});

it("renames an exercise and gives it a scheme", async () => {
  const user = userEvent.setup();
  const backend = installFakeBackend();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Exercises" }));
  await user.click(await screen.findByRole("button", { name: "Edit Bench Press" }));
  const form = screen.getByRole("form", { name: "Edit Bench Press" });
  await user.clear(within(form).getByLabelText("Name"));
  await user.type(within(form).getByLabelText("Name"), "Paused Bench");
  await user.click(within(form).getByLabelText("Use double progression"));
  await user.click(within(form).getByRole("button", { name: "Save" }));
  expect(await screen.findByText("Paused Bench")).toBeInTheDocument();
  expect(backend.exercises[0]).toEqual({
    ...BENCH,
    name: "Paused Bench",
    scheme: { minReps: 6, maxReps: 8, increment: { hundredths: 500, unit: "lb" } },
  });
});

it("creates an exercise without leaving the session, and adds it", async () => {
  const user = userEvent.setup();
  const backend = await resumed();
  await user.click(screen.getByRole("button", { name: "New exercise" }));
  const form = screen.getByRole("form", { name: "New exercise" });
  await user.type(within(form).getByLabelText("Name"), "Overhead Press{Enter}");
  const card = await screen.findByRole("region", { name: "Overhead Press" });
  expect(within(card).getByLabelText("Load")).toHaveFocus();
  expect(backend.writes.map(([command]) => command)).toEqual(["create_exercise", "add_exercise"]);
});

it("doesn't offer to create an exercise while the list can't be read", async () => {
  await resumed({
    listExercises: () => {
      throw rustError("STORAGE_FAILED");
    },
  });
  expect(await screen.findByText("Loading your exercises…")).toBeInTheDocument();
  expect(screen.queryByRole("form", { name: "New exercise" })).toBeNull();
});
