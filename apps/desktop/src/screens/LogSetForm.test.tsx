/**
 * Logging a set: a failed `log_set` retried from the UI reuses its command
 * ID (DD-15, S-7), a new submission gets a new one, and input errors are
 * shown in words, keyed on the code and field, never on Rust's message.
 */
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { LoadDto, LoggedSetDto, NewSetDto, SessionEntryDto } from "../bindings";
import type { GuideState } from "../session/useGuide";
import { installFakeBackend, noGuide, rustError } from "../test/fakeBackend";
import { LogSetForm } from "./LogSetForm";

const EMPTY_ENTRY: SessionEntryDto = { id: "entry-1", exercise: "bench", mode: "weightReps", note: null, sets: [] };

function stored(id: string, load: LoadDto): LoggedSetDto {
  return { id, setType: "working", metrics: { mode: "weightReps", load, reps: 8 }, effort: null, note: null };
}

/** A first time, read for the session as it is. */
const NOTHING: GuideState = { kind: "ready", guide: noGuide("entry-1"), current: true };

function renderForm() {
  const onLogged = vi.fn();
  render(
    <LogSetForm
      session="session-1"
      entry={EMPTY_ENTRY}
      exerciseName="Bench Press"
      state={NOTHING}
      targets
      onLogged={onLogged}
      onUnsure={() => undefined}
      onTargetsDone={() => undefined}
    />,
  );
  return onLogged;
}

async function logSet(load: string, reps: string, unit = "kg") {
  const user = userEvent.setup();
  await user.selectOptions(screen.getByLabelText("Unit"), unit);
  const loadInput = screen.getByLabelText("Load");
  const repsInput = screen.getByLabelText("Reps");
  await user.clear(loadInput);
  await user.type(loadInput, load);
  await user.clear(repsInput);
  await user.type(repsInput, reps);
  await user.click(screen.getByRole("button", { name: "Log set" }));
  return user;
}

describe("LogSetForm", () => {
  it("retries a failed log_set with the same command ID, and a new set gets a new one", async () => {
    const sent: { commandId: string; set: NewSetDto }[] = [];
    let failures = 1;
    installFakeBackend({
      logSet: ({ commandId, set }) => {
        sent.push({ commandId, set });
        if (failures > 0) {
          failures -= 1;
          throw rustError("STORAGE_FAILED");
        }
        return `set-${String(sent.length)}`;
      },
    });
    const onLogged = renderForm();

    const user = await logSet("102.5", "8");
    expect(await screen.findByRole("alert")).toHaveTextContent("Saving or reading your data failed. Try again.");
    expect(screen.queryByText(/RAW RUST MESSAGE/)).toBeNull();
    expect(onLogged).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Try again" }));
    await vi.waitFor(() => {
      expect(onLogged).toHaveBeenCalledOnce();
    });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(sent).toHaveLength(2);
    expect(sent[1]?.commandId).toBe(sent[0]?.commandId);
    expect(sent[1]?.set).toEqual(sent[0]?.set);
    expect(sent[0]?.set).toEqual({
      setType: "working",
      metrics: { mode: "weightReps", load: { hundredths: 10_250, unit: "kg" }, reps: 8 },
      effort: null,
      note: null,
    });

    await logSet("102.5", "7");
    await vi.waitFor(() => {
      expect(onLogged).toHaveBeenCalledTimes(2);
    });
    expect(sent).toHaveLength(3);
    expect(sent[2]?.commandId).not.toBe(sent[0]?.commandId);
  });

  it("treats pressing Log set again with the same values as a retry", async () => {
    const ids: string[] = [];
    installFakeBackend({
      logSet: ({ commandId }) => {
        ids.push(commandId);
        throw rustError("STORAGE_FAILED");
      },
    });
    renderForm();
    await logSet("100", "8");
    await screen.findByRole("alert");
    await logSet("100", "8");
    await vi.waitFor(() => {
      expect(ids).toHaveLength(2);
    });
    expect(ids[1]).toBe(ids[0]);
    /* Corrected values are a new set. */
    await logSet("100", "9");
    await vi.waitFor(() => {
      expect(ids).toHaveLength(3);
    });
    expect(ids[2]).not.toBe(ids[0]);
  });

  it("sends RPE in half-points and the chosen set type", async () => {
    const sent: NewSetDto[] = [];
    installFakeBackend({
      logSet: ({ set }) => {
        sent.push(set);
        return "set-1";
      },
    });
    renderForm();
    const user = userEvent.setup();
    await user.selectOptions(screen.getByLabelText("Set type"), "topSet");
    await user.selectOptions(screen.getByLabelText("Effort"), "rpe");
    await user.type(screen.getByLabelText("RPE value"), "8.5");
    await logSet("225", "5", "lb");
    await vi.waitFor(() => {
      expect(sent).toHaveLength(1);
    });
    expect(sent[0]).toEqual({
      setType: "topSet",
      metrics: { mode: "weightReps", load: { hundredths: 22_500, unit: "lb" }, reps: 5 },
      effort: { scale: "rpe", halfPoints: 17 },
      note: null,
    });
  });

  it("names the rejected field when Rust says INVALID_INPUT", async () => {
    installFakeBackend({
      logSet: () => {
        throw rustError("INVALID_INPUT", "set.metrics.reps");
      },
    });
    renderForm();
    await logSet("100", "0");
    expect(await screen.findByRole("alert")).toHaveTextContent("Check the reps: that value isn't accepted.");
  });

  it("catches a malformed number before sending anything", async () => {
    const logSetHandler = vi.fn(() => "set-1");
    installFakeBackend({ logSet: logSetHandler });
    renderForm();
    await logSet("heavy", "8");
    expect(await screen.findByRole("alert")).toHaveTextContent("Enter the load as a number");
    expect(logSetHandler).not.toHaveBeenCalled();
  });

  describe("the load for the next set", () => {
    const lb = (pounds: number): LoadDto => ({ hundredths: pounds * 100, unit: "lb" });
    const form = (sets: LoggedSetDto[], state: GuideState = NOTHING) => (
      <LogSetForm
        session="s"
        entry={{ ...EMPTY_ENTRY, sets }}
        exerciseName="Bench Press"
        state={state}
        targets
        onLogged={() => undefined}
        onUnsure={() => undefined}
        onTargetsDone={() => undefined}
      />
    );
    /** A guide whose next working set is 8 reps at this many kilograms. */
    const aimingFor = (kilograms: number): GuideState => {
      const target = { load: { hundredths: kilograms * 100, unit: "kg" }, reps: 8 } as const;
      return {
        kind: "ready",
        current: true,
        guide: { ...noGuide("entry-1"), next: { topSet: null, working: target, failure: null } },
      };
    };

    it("is the next target's, ahead of the previous set's", () => {
      installFakeBackend();
      render(form([stored("a", lb(200))], aimingFor(100)));
      expect(screen.getByLabelText("Load")).toHaveValue("100");
      expect(screen.getByLabelText("Unit")).toHaveValue("kg");
      expect(screen.getByLabelText("Reps")).toHaveValue("");
    });

    it("keeps what was typed, and its unit, when the target arrives", async () => {
      installFakeBackend();
      const user = userEvent.setup();
      const { rerender } = render(form([], { kind: "loading" }));
      await user.type(screen.getByLabelText("Load"), "225");
      rerender(form([], aimingFor(100)));
      expect(screen.getByLabelText("Load")).toHaveValue("225");
      expect(screen.getByLabelText("Unit")).toHaveValue("lb");
    });

    it("survives a correction of the previous set", async () => {
      installFakeBackend();
      const user = userEvent.setup();
      const { rerender } = render(form([stored("a", lb(1000))]));
      await user.clear(screen.getByLabelText("Load"));
      await user.type(screen.getByLabelText("Load"), "120");
      rerender(form([stored("a", lb(100))]));
      expect(screen.getByLabelText("Load")).toHaveValue("120");
    });

    it("follows the set just logged, including a later correction of it", async () => {
      installFakeBackend({ logSet: () => "b" });
      const a = stored("a", lb(100));
      const { rerender } = render(form([a]));
      await logSet("1050", "5", "lb");
      await vi.waitFor(() => {
        expect(screen.getByLabelText("Reps")).toHaveValue("");
      });
      expect(screen.getByLabelText("Load")).toHaveValue("1050");
      rerender(form([a, stored("b", lb(1050))]));
      rerender(form([a, stored("b", lb(105))]));
      expect(screen.getByLabelText("Load")).toHaveValue("105");
    });
  });
});
