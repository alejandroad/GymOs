/**
 * Logging a set: a failed `log_set` retried from the UI reuses its command
 * ID (DD-15, S-7), a new submission gets a new one, and input errors are
 * shown in words, keyed on the code and field, never on Rust's message.
 */
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { NewSetDto } from "../bindings";
import type { StartingLoad } from "../session/setDraft";
import { installFakeBackend, rustError } from "../test/fakeBackend";
import { LogSetForm } from "./LogSetForm";

function renderForm() {
  const onLogged = vi.fn();
  render(
    <LogSetForm
      session="session-1"
      entry="entry-1"
      exerciseName="Bench Press"
      start={{ load: "", unit: "kg", previous: null }}
      onLogged={onLogged}
    />,
  );
  return onLogged;
}

async function logSet(load: string, reps: string) {
  const user = userEvent.setup();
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
    await user.selectOptions(screen.getByLabelText("Unit"), "lb");
    await logSet("225", "5");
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
    const form = (start: StartingLoad) => (
      <LogSetForm session="s" entry="e" exerciseName="Bench Press" start={start} onLogged={() => undefined} />
    );
    const previous = (id: string, load: string): StartingLoad => ({ load, unit: "lb", previous: `${id} ${load}` });

    it("keeps the unit it was typed in when last time arrives in another", async () => {
      installFakeBackend();
      const user = userEvent.setup();
      const { rerender } = render(form({ load: "", unit: "lb", previous: null }));
      await user.type(screen.getByLabelText("Load"), "225");
      rerender(form({ load: "100", unit: "kg", previous: null }));
      expect(screen.getByLabelText("Load")).toHaveValue("225");
      expect(screen.getByLabelText("Unit")).toHaveValue("lb");
    });

    it("survives a correction of the previous set", async () => {
      installFakeBackend();
      const user = userEvent.setup();
      const { rerender } = render(form(previous("a", "1000")));
      await user.clear(screen.getByLabelText("Load"));
      await user.type(screen.getByLabelText("Load"), "120");
      rerender(form(previous("a", "100")));
      expect(screen.getByLabelText("Load")).toHaveValue("120");
    });

    it("follows the set just logged, including a later correction of it", async () => {
      installFakeBackend({ logSet: () => "b" });
      const { rerender } = render(form(previous("a", "100")));
      await logSet("1050", "5");
      await vi.waitFor(() => {
        expect(screen.getByLabelText("Reps")).toHaveValue("");
      });
      expect(screen.getByLabelText("Load")).toHaveValue("1050");
      rerender(form(previous("b", "1050")));
      rerender(form(previous("b", "105")));
      expect(screen.getByLabelText("Load")).toHaveValue("105");
    });
  });
});
