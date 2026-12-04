/** Logging runs over mocked IPC, and what the form sends for what was typed. */
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { RunDto } from "../bindings";
import { formatDuration, parseDuration, parseLocalTime, toLocalTime } from "../format";
import { Runs } from "../screens/Runs";
import { AT, installFakeBackend, rustError } from "../test/fakeBackend";
import { emptyRun, runDraft, type RunToSave, toRun } from "./runDraft";

const RUN: RunDto = {
  id: "run-1",
  startedAt: { utcMs: AT.utcMs + 12_345, offsetMin: AT.offsetMin },
  seconds: 1_500,
  distance: {
    millimetres: 5_000_000,
    km: { distance: "5", pace: "5:00" },
    mi: { distance: "3.11", pace: "8:03" },
  },
  environment: "outdoor",
  effort: 7,
  title: "Tempo",
  movingSeconds: 1_450,
  elevationMetres: 42,
  averageHeartRate: 160,
  maxHeartRate: 181,
  energyKcal: 410,
  note: "from Windows\r\nline two",
};

beforeEach(() => {
  localStorage.clear();
});

describe("typed times", () => {
  it.each([
    ["25:30", 1_530],
    ["1:45:00", 6_300],
    ["90:00", 5_400],
    ["30", 1_800],
    ["25:60", null],
    ["1:60:00", null],
    ["", null],
    ["25m", null],
  ])("%s is %s seconds", (text, seconds) => {
    expect(parseDuration(text)).toBe(seconds);
  });

  it("read back as they are shown", () => {
    for (const seconds of [59, 60, 1_530, 3_599, 3_600, 6_300, 90_061]) {
      expect(parseDuration(formatDuration(seconds))).toBe(seconds);
    }
  });

  it("follow this computer's clock across a daylight-saving change, and leave other zones alone", () => {
    /* New York: UTC-4 until 1 November 2026, then UTC-5. */
    vi.spyOn(Date.prototype, "getTimezoneOffset").mockImplementation(function (this: Date) {
      return this.getTime() < Date.UTC(2026, 10, 1, 6) ? 240 : 300;
    });
    const july = { utcMs: Date.UTC(2026, 6, 10, 11, 30), offsetMin: -240 };
    expect(toLocalTime(july)).toBe("2026-07-10T07:30");
    const december = { utcMs: Date.UTC(2026, 11, 1, 12, 30), offsetMin: -300 };
    expect(parseLocalTime("2026-12-01T07:30", july)).toEqual(december);
    expect(parseLocalTime("2026-12-01T07:30", null)).toEqual(december);

    const inMadrid = { utcMs: Date.UTC(2026, 6, 10, 5, 30), offsetMin: 120 };
    expect(parseLocalTime("2026-07-11T07:30", inMadrid)).toEqual({
      utcMs: Date.UTC(2026, 6, 11, 5, 30),
      offsetMin: 120,
    });
    expect(parseLocalTime("yesterday", null)).toBeNull();
  });
});

describe("toRun", () => {
  it.each(["mi", "km"] as const)("gives back an untouched run exactly, shown in %s", (unit) => {
    const saved = toRun(runDraft(RUN, unit), RUN) as RunToSave;
    expect(saved.values.distance).toEqual({ kind: "stored", millimetres: 5_000_000 });
    expect({ ...RUN, ...saved.values, startedAt: saved.startedAt, distance: RUN.distance }).toEqual(RUN);
  });

  it("sends a changed distance as typed", () => {
    expect(toRun({ ...runDraft(RUN, "mi"), distance: "3,2" }, RUN)).toMatchObject({
      values: { distance: { kind: "typed", hundredths: 320, unit: "mi" } },
    });
  });

  it("needs a start time to correct a run, not to log one", () => {
    const draft = { ...emptyRun("mi"), time: "25:00" };
    expect(toRun(draft, null)).toMatchObject({ startedAt: null, values: { seconds: 1_500, distance: null } });
    expect(toRun(draft, RUN)).toBe("Enter when the run started.");
  });
});

describe("the runs screen", () => {
  it("retries a failed run with the same command ID", async () => {
    const sent: string[] = [];
    installFakeBackend({
      logRun: ({ commandId }) => {
        sent.push(commandId);
        throw rustError("MOVING_EXCEEDS_ELAPSED");
      },
    });
    const user = userEvent.setup();
    render(<Runs />);
    const form = screen.getByRole("form", { name: "Log a run" });
    await user.type(within(form).getByLabelText("Time"), "25:00{Enter}");
    expect(await within(form).findByRole("alert")).toHaveTextContent("moving time can't be longer");
    await user.click(within(form).getByRole("button", { name: "Try again" }));
    await vi.waitFor(() => {
      expect(sent).toHaveLength(2);
    });
    expect(sent[1]).toBe(sent[0]);
  });

  it("sends the corrected time when a rejected run is tried again", async () => {
    const sent: { commandId: string; seconds: number }[] = [];
    installFakeBackend({
      logRun: ({ commandId, run }) => {
        sent.push({ commandId, seconds: run.seconds });
        if (run.seconds === 0) {
          throw rustError("INVALID_INPUT", "run.seconds");
        }
        return "run-1";
      },
    });
    const user = userEvent.setup();
    render(<Runs />);
    const form = screen.getByRole("form", { name: "Log a run" });
    const time = within(form).getByLabelText("Time");
    await user.type(time, "0{Enter}");
    expect(await within(form).findByRole("alert")).toHaveTextContent("Check the time");
    await user.clear(time);
    await user.type(time, "25:00");
    await user.click(within(form).getByRole("button", { name: "Try again" }));
    await vi.waitFor(() => {
      expect(sent.map((s) => s.seconds)).toEqual([0, 1_500]);
    });
    expect(sent[1]?.commandId).not.toBe(sent[0]?.commandId);
  });

  it("reads the list again, not an older page, after a failed reload", async () => {
    const reads: (string | null)[] = [];
    let failing = false;
    const backend = installFakeBackend({
      listRuns: ({ cursor }) => {
        reads.push(cursor?.id ?? null);
        if (failing) {
          throw rustError("STORAGE_FAILED");
        }
        return { runs: structuredClone(backend.runs), next: { startedAt: AT, id: "older" } };
      },
    });
    backend.runs.push(structuredClone(RUN));
    const user = userEvent.setup();
    render(<Runs />);
    await user.click(await screen.findByRole("button", { name: /^Delete run from/ }));
    failing = true;
    await user.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Delete" }));
    const retry = await screen.findByRole("button", { name: "Try again" });
    failing = false;
    await user.click(retry);
    expect(await screen.findByText("No runs yet.")).toBeInTheDocument();
    expect(reads).toEqual([null, null, null]);
  });

  it("edits a run's note and deletes the run", async () => {
    const backend = installFakeBackend();
    backend.runs.push(structuredClone(RUN));
    const user = userEvent.setup();
    render(<Runs />);
    await user.click(await screen.findByRole("button", { name: /^Edit run from/ }));
    const form = screen.getByRole("form", { name: "Edit run" });
    await user.clear(within(form).getByLabelText("Note"));
    await user.type(within(form).getByLabelText("Note"), "calm");
    await user.click(within(form).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("calm")).toBeInTheDocument();
    expect(backend.runs).toEqual([{ ...RUN, note: "calm" }]);

    await user.click(screen.getByRole("button", { name: /^Delete run from/ }));
    const question = screen.getByRole("alertdialog", { name: /^Delete the run from .*, 3\.11 mi\?$/ });
    await user.click(within(question).getByRole("button", { name: "Delete" }));
    expect(await screen.findByText("No runs yet.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Runs" })).toHaveFocus();
  });

  it("changes the form's unit with the list's, but never under a typed distance", async () => {
    installFakeBackend();
    const user = userEvent.setup();
    render(<Runs />);
    await user.selectOptions(screen.getByLabelText("Show in"), "km");
    expect(screen.getByLabelText("Unit")).toHaveValue("km");
    await user.type(screen.getByLabelText("Distance"), "5");
    await user.selectOptions(screen.getByLabelText("Show in"), "mi");
    expect(screen.getByLabelText("Unit")).toHaveValue("km");
  });
});
