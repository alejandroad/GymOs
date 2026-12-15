/**
 * Logging against a target in the app, over mocked IPC: the one-action
 * button never logs a set twice or the wrong one, focus and announcements
 * follow, and a guide that can't be read never gets in the way.
 */
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { App } from "../App";
import type { EntryGuideDto, ExerciseDto, MockCommandHandlers, SessionDto } from "../bindings";
import { AT, BENCH, type FakeBackend, installFakeBackend, noGuide, rustError } from "../test/fakeBackend";

const SQUAT: ExerciseDto = { ...BENCH, id: "squat", name: "Squat" };
const load = { hundredths: 10_000, unit: "kg" } as const;

const SESSION: SessionDto = {
  id: "now",
  startedAt: AT,
  endedAt: null,
  title: "Push day",
  note: null,
  template: null,
  deload: false,
  source: { kind: "manual" },
  entries: [BENCH, SQUAT].map((e) => ({ id: `e-${e.id}`, exercise: e.id, mode: "weightReps", note: null, sets: [] })),
};

/** A guide that asks for this many sets of 100 kg × 8, with feedback on each done. */
function aiming(backend: () => FakeBackend, sets: number) {
  return ({ session, entry }: { session: string; entry: string }): EntryGuideDto => {
    const done = backend().sessions.get(session)?.entries.find((e) => e.id === entry)?.sets ?? [];
    const next = done.length < sets ? { load, reps: 8 } : null;
    return {
      ...noGuide(entry),
      hasScheme: true,
      next: { topSet: null, working: next, failure: next },
      feedback: done.map((s) => ({ set: s.id, result: "beat", reason: { kind: "reps", before: 7, after: 8, change: 1 } })),
    };
  };
}

async function open(
  /* A function when the handlers need the backend itself. */
  overrides: Partial<MockCommandHandlers> | ((backend: () => FakeBackend) => Partial<MockCommandHandlers>) = {},
  { sets = 2, session = SESSION }: { sets?: number; session?: SessionDto } = {},
): Promise<FakeBackend> {
  const backend: FakeBackend = installFakeBackend({
    entryGuide: aiming(() => backend, sets),
    ...(typeof overrides === "function" ? overrides(() => backend) : overrides),
  });
  backend.exercises.push(SQUAT);
  backend.sessions.set(session.id, structuredClone(session));
  vi.spyOn(Date, "now").mockReturnValue(AT.utcMs);
  render(<App />);
  await screen.findByRole("region", { name: "Bench Press" });
  return backend;
}

const button = (set: number, exercise = "Bench Press") =>
  screen.findByRole("button", { name: `Log 100 kg × 8, set ${String(set)} of ${exercise}` });
const logs = (backend: FakeBackend) => backend.writes.filter(([command]) => command === "log_set");

/** Waits until a press is no longer taken for a bounce of the last one. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 600));

/** Waits until the button logs, not only shows, its set. */
async function press(set: number, exercise?: string) {
  const target = await button(set, exercise);
  await vi.waitFor(() => {
    expect(target).toHaveAttribute("aria-disabled", "false");
  });
  fireEvent.click(target);
}

describe("one action for a set at its target", () => {
  it("logs two identical sets as two sets, saying how each compared", async () => {
    const backend = await open();
    await press(1);
    await press(2);
    const sets = await screen.findByRole("list", { name: "Sets of Bench Press" });
    await vi.waitFor(() => {
      expect(within(sets).getAllByText("Beat: +1 rep")).toHaveLength(2);
    });
    expect(new Set(logs(backend).map(([, id]) => id)).size).toBe(2);
    const card = screen.getByRole("region", { name: "Bench Press" });
    expect(within(card).getByRole("status")).toHaveTextContent("Bench Press: set 2 logged. Beat: +1 rep.");
    await vi.waitFor(() => {
      expect(within(card).queryByRole("button", { name: /^Log 100 kg/ })).toBeNull();
    });
  });

  it("retries with the same command ID, then logs the next set with a new one", async () => {
    const ids: string[] = [];
    await open((backend) => ({
      logSet: ({ commandId, entry, set }) => {
        ids.push(commandId);
        if (ids.length < 3) {
          throw rustError("STORAGE_FAILED");
        }
        backend()
          .sessions.get("now")
          ?.entries.find((e) => e.id === entry)
          ?.sets.push({ id: commandId, ...set });
        return commandId;
      },
    }));
    await press(1);
    await userEvent.click(await screen.findByRole("button", { name: "Try again" }));
    /* Pressing the button again is a retry of the same set too. */
    await press(1);
    await press(2);
    await vi.waitFor(() => {
      expect(ids).toHaveLength(4);
    });
    expect(new Set(ids.slice(0, 3)).size).toBe(1);
    expect(ids[3]).not.toBe(ids[0]);
  });

  it("doesn't take the next set for a retry of one that was logged by hand instead", async () => {
    const ids: string[] = [];
    await open(
      (backend) => ({
        logSet: ({ commandId, entry, set }) => {
          ids.push(commandId);
          if (ids.length === 1) {
            throw rustError("STORAGE_FAILED");
          }
          backend()
            .sessions.get("now")
            ?.entries.find((e) => e.id === entry)
            ?.sets.push({ id: commandId, ...set });
          return commandId;
        },
      }),
      { sets: 3 },
    );
    await press(1);
    await screen.findByRole("alert");
    const form = screen.getByRole("form", { name: "Log a set of Bench Press" });
    await userEvent.type(within(form).getByLabelText("Reps"), "8{Enter}");
    await press(2);
    await vi.waitFor(() => {
      expect(ids).toHaveLength(3);
    });
    expect(new Set(ids).size).toBe(3);
  });

  it("waits for the saved set to be shown, however long that takes", async () => {
    let slow: Promise<void> | null = null;
    let show: () => void = () => undefined;
    const backend = await open((backend) => ({
      getSession: async ({ session }) => {
        await slow;
        return structuredClone(backend().sessions.get(session) ?? SESSION);
      },
    }));
    await button(1);
    slow = new Promise((resolve) => {
      show = resolve;
    });
    await press(1);
    await settle();
    /* Still names set 1, which is saved: pressing it would log it twice. */
    const target = await button(1);
    expect(target).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(target);
    show();
    await button(2);
    expect(logs(backend)).toHaveLength(1);
  });

  it("moves focus to the reps when the next target can't be read", async () => {
    let fail = false;
    await open((backend) => ({
      entryGuide: (args) => {
        if (fail) {
          throw rustError("STORAGE_FAILED");
        }
        return aiming(backend, 2)(args);
      },
    }));
    const first = await button(1);
    await vi.waitFor(() => {
      expect(first).toHaveAttribute("aria-disabled", "false");
    });
    fail = true;
    first.focus();
    await userEvent.keyboard("{Enter}");
    const form = screen.getByRole("form", { name: "Log a set of Bench Press" });
    await vi.waitFor(() => {
      expect(within(form).getByLabelText("Reps")).toHaveFocus();
    });
  });

  it("ignores a double-click, a held Enter and a press before the guide is read again", async () => {
    const waiting: (() => void)[] = [];
    let reads = 0;
    const opened = await open((backend) => ({
      entryGuide: async (args) => {
        reads += 1;
        /* Each card reads once at first; the next read waits. */
        if (reads > 2) {
          await new Promise<void>((resolve) => {
            waiting.push(resolve);
          });
        }
        return aiming(backend, 2)(args);
      },
    }));
    const first = await button(1);
    fireEvent.click(first, { detail: 1 });
    fireEvent.click(first, { detail: 2 });
    await vi.waitFor(() => {
      expect(logs(opened)).toHaveLength(1);
    });
    const second = await button(2);
    expect(second).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(second, { detail: 1 });
    expect(fireEvent.keyDown(second, { key: "Enter", repeat: true })).toBe(false);
    for (const release of waiting.splice(0)) {
      release();
    }
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(logs(opened)).toHaveLength(1);
    /* Even a fast read doesn't let the second click of a double-click through. */
    await vi.waitFor(() => {
      expect(second).toHaveAttribute("aria-disabled", "false");
    });
    fireEvent.click(second, { detail: 2 });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(logs(opened)).toHaveLength(1);
  });

  it("keeps focus while there is a next set, then moves to the next exercise, then to Finish", async () => {
    await open();
    const user = userEvent.setup();
    const ready = async (set: number, exercise: string) => {
      const target = await button(set, exercise);
      await vi.waitFor(() => {
        expect(target).toHaveFocus();
        expect(target).toHaveAttribute("aria-disabled", "false");
      });
    };
    (await button(1)).focus();
    await ready(1, "Bench Press");
    await user.keyboard("{Enter}");
    await ready(2, "Bench Press");
    await user.keyboard("{Enter}");
    await ready(1, "Squat");
    await user.keyboard("{Enter}");
    await ready(2, "Squat");
    await user.keyboard("{Enter}");
    await vi.waitFor(() => {
      expect(screen.getByRole("button", { name: "Finish session" })).toHaveFocus();
    });
  });

  it("logs the set type that is selected", async () => {
    const backend = await open();
    const form = screen.getByRole("form", { name: "Log a set of Bench Press" });
    await userEvent.selectOptions(within(form).getByLabelText("Set type"), "failure");
    await userEvent.click(await screen.findByRole("button", { name: /^Log 100 kg × 8, Failure/ }));
    await vi.waitFor(() => {
      expect(backend.sessions.get("now")?.entries[0]?.sets[0]?.setType).toBe("failure");
    });
    /* A warm-up has no target. */
    await userEvent.selectOptions(within(form).getByLabelText("Set type"), "warmup");
    const card = screen.getByRole("region", { name: "Bench Press" });
    await vi.waitFor(() => {
      expect(within(card).queryByRole("button", { name: /^Log 100 kg/ })).toBeNull();
    });
  });
});

/** The form of the first card. */
const benchForm = () => within(screen.getByRole("form", { name: "Log a set of Bench Press" }));

describe("only what the user said is logged", () => {
  it("holds the button back while the form has another set in it", async () => {
    const backend = await open();
    const target = await button(1);
    await userEvent.type(benchForm().getByLabelText("Reps"), "7");
    expect(target).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(target);
    expect(logs(backend)).toHaveLength(0);
    await userEvent.clear(benchForm().getByLabelText("Reps"));
    /* Choosing a scale isn't a rating yet; a value is. */
    await userEvent.selectOptions(benchForm().getByLabelText("Effort"), "rpe");
    expect(target).toHaveAttribute("aria-disabled", "false");
    await userEvent.type(benchForm().getByLabelText("RPE value"), "9");
    expect(target).toHaveAttribute("aria-disabled", "true");
    await userEvent.clear(benchForm().getByLabelText("RPE value"));
    await userEvent.type(benchForm().getByLabelText("Load"), "102.5");
    expect(target).toHaveAttribute("aria-disabled", "true");
  });

  it("asks for the set type and the rating each time", async () => {
    const backend = await open();
    await userEvent.selectOptions(benchForm().getByLabelText("Set type"), "warmup");
    await userEvent.selectOptions(benchForm().getByLabelText("Effort"), "rpe");
    await userEvent.type(benchForm().getByLabelText("RPE value"), "5");
    await userEvent.type(benchForm().getByLabelText("Load"), "40");
    await userEvent.type(benchForm().getByLabelText("Reps"), "10{Enter}");
    await button(2);
    await settle();
    await userEvent.type(benchForm().getByLabelText("Reps"), "8{Enter}");
    await vi.waitFor(() => {
      expect(backend.sessions.get("now")?.entries[0]?.sets).toMatchObject([
        { setType: "warmup", effort: { scale: "rpe", halfPoints: 10 } },
        { setType: "working", effort: null, metrics: { load, reps: 8 } },
      ]);
    });
  });

  it("takes a second quick press for a bounce", async () => {
    const backend = await open({}, { sets: 1 });
    await press(1);
    /* The card's last target: focus isn't on the next exercise yet. */
    await screen.findByRole("list", { name: "Sets of Bench Press" });
    await userEvent.keyboard("{Enter}");
    expect(logs(backend)).toHaveLength(1);
    await vi.waitFor(async () => {
      expect(await button(1, "Squat")).toHaveFocus();
    });

    /* And in the form, the second Enter isn't an error. */
    await userEvent.type(benchForm().getByLabelText("Reps"), "8{Enter}{Enter}");
    await settle();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("logs every set typed quickly one after another", async () => {
    const backend = await open();
    const reps = benchForm().getByLabelText("Reps");
    for (const count of [1, 2, 3]) {
      fireEvent.change(reps, { target: { value: "5" } });
      fireEvent.submit(screen.getByRole("form", { name: "Log a set of Bench Press" }));
      await vi.waitFor(() => {
        expect(logs(backend)).toHaveLength(count);
      });
    }
  });

  it("clears the reps of a set that was saved though its reply was lost", async () => {
    await open((backend) => ({
      logSet: ({ commandId, entry, set }) => {
        backend()
          .sessions.get("now")
          ?.entries.find((e) => e.id === entry)
          ?.sets.push({ id: commandId, ...set });
        throw rustError("STORAGE_FAILED");
      },
    }));
    await button(1);
    await userEvent.type(benchForm().getByLabelText("Reps"), "8{Enter}");
    await userEvent.click(await screen.findByRole("button", { name: "Dismiss" }));
    await button(2);
    expect(benchForm().getByLabelText("Reps")).toHaveValue("");
    expect(benchForm().getByLabelText("Reps")).toHaveFocus();
  });
});

describe("what a screen reader hears", () => {
  const said = () => within(screen.getByRole("region", { name: "Bench Press" })).getByRole("status").textContent;

  it("is each change once, with its exercise", async () => {
    await open();
    await press(1);
    await vi.waitFor(() => {
      expect(said()).toBe("Bench Press: set 1 logged. Beat: +1 rep.");
    });
    const region = within(screen.getByRole("region", { name: "Bench Press" })).getByRole("status");
    const heard: string[] = [];
    new MutationObserver(() => heard.push(region.textContent)).observe(region, { childList: true, characterData: true, subtree: true });
    /* Another exercise's set reads every card again. */
    await press(1, "Squat");
    await button(2, "Squat");
    await settle();
    expect(heard).toEqual([]);

    await userEvent.click(screen.getByRole("button", { name: "Delete set 1 of Bench Press" }));
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => {
      expect(said()).toBe("Bench Press: set 1 deleted.");
    });
  });

  it("is told in the card when a saved set can't be shown", async () => {
    let fail = false;
    await open((backend) => ({
      getSession: ({ session }) => {
        if (fail) {
          throw rustError("STORAGE_FAILED");
        }
        return structuredClone(backend().sessions.get(session) ?? SESSION);
      },
    }));
    await button(1);
    fail = true;
    await press(1);
    const card = within(screen.getByRole("region", { name: "Bench Press" }));
    expect(await card.findByText(/Set 1 was logged, but the screen couldn't be updated/)).toBeInTheDocument();
    fail = false;
    await userEvent.click(card.getByRole("button", { name: "Update it" }));
    await button(2);
    expect(card.queryByText(/couldn't be updated/)).toBeNull();
  });
});

it("gives focus back to the button after a retry", async () => {
  let failures = 1;
  await open((backend) => ({
    logSet: ({ commandId, entry, set }) => {
      if (failures > 0) {
        failures -= 1;
        throw rustError("STORAGE_FAILED");
      }
      backend()
        .sessions.get("now")
        ?.entries.find((e) => e.id === entry)
        ?.sets.push({ id: commandId, ...set });
      return commandId;
    },
  }));
  await press(1);
  await userEvent.click(await screen.findByRole("button", { name: "Try again" }));
  await vi.waitFor(async () => {
    expect(await button(2)).toHaveFocus();
  });
});

describe("when the guide can't be read", () => {
  it("still logs a set", async () => {
    const backend = await open({
      entryGuide: () => {
        throw rustError("STORAGE_FAILED");
      },
    });
    const form = screen.getByRole("form", { name: "Log a set of Bench Press" });
    await userEvent.type(within(form).getByLabelText("Load"), "60");
    await userEvent.type(within(form).getByLabelText("Reps"), "8{Enter}");
    await vi.waitFor(() => {
      expect(logs(backend)).toHaveLength(1);
    });
    expect(screen.getAllByText(/Last time couldn't be read/)).toHaveLength(2);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("the scheme", () => {
  it("can be set from the card, with the range filled in", async () => {
    const entries = SESSION.entries.slice(0, 1);
    const backend = await open({ entryGuide: ({ entry }) => noGuide(entry) }, { session: { ...SESSION, entries } });
    await userEvent.click(await screen.findByRole("button", { name: "Set a rep range for Bench Press" }));
    const form = screen.getByRole("form", { name: "Set a rep range for Bench Press" });
    expect(within(form).getByLabelText("Fewest reps")).toHaveValue("6");
    await userEvent.click(within(form).getByRole("button", { name: "Save" }));
    await vi.waitFor(() => {
      expect(backend.exercises[0]?.scheme).toEqual({ minReps: 6, maxReps: 8, increment: { hundredths: 500, unit: "lb" } });
    });
    await vi.waitFor(() => {
      expect(screen.getByRole("heading", { name: "Bench Press" })).toHaveFocus();
    });
  });

  it("is offered in the unit the exercise is logged in", async () => {
    const [bench] = SESSION.entries;
    const sets = [{ id: "a", setType: "working", metrics: { mode: "weightReps", load, reps: 8 }, effort: null, note: null }] as const;
    const entries = bench ? [{ ...bench, sets: [...sets] }] : [];
    await open({ entryGuide: ({ entry }) => noGuide(entry), listExercises: () => [{ ...BENCH, scheme: null }] }, { session: { ...SESSION, entries } });
    await userEvent.click(await screen.findByRole("button", { name: "Set a rep range for Bench Press" }));
    const form = screen.getByRole("form", { name: "Set a rep range for Bench Press" });
    expect(within(form).getByDisplayValue("2.5")).toBeInTheDocument();
    expect(within(form).getByLabelText("Unit")).toHaveValue("kg");
  });

  it("isn't asked for in a deload", async () => {
    await open({ entryGuide: ({ entry }) => noGuide(entry) }, { session: { ...SESSION, deload: true } });
    await screen.findAllByText("First time");
    expect(screen.queryByText(/No target without/)).toBeNull();
  });

  it("is on for a new exercise and can be switched off, and stays off for an existing one", async () => {
    const backend = await open();
    await userEvent.click(screen.getByRole("button", { name: "Exercises" }));
    const form = screen.getByRole("form", { name: "New exercise" });
    const scheme = within(form).getByRole("checkbox", { name: "Use double progression" });
    expect(scheme).toBeChecked();
    expect(within(form).getByLabelText("Most reps")).toHaveValue("8");
    await userEvent.click(scheme);
    await userEvent.type(within(form).getByLabelText("Name"), "Curl");
    await userEvent.click(within(form).getByRole("button", { name: "Create exercise" }));
    await vi.waitFor(() => {
      expect(backend.exercises.at(-1)).toMatchObject({ name: "Curl", scheme: null });
    });
    await userEvent.click(await screen.findByRole("button", { name: "Edit Squat" }));
    const edit = screen.getByRole("form", { name: "Edit Squat" });
    expect(within(edit).getByRole("checkbox", { name: "Use double progression" })).not.toBeChecked();
  });
});
