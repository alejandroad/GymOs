/**
 * The app over mocked IPC: the walking-skeleton flow ends in the verdict
 * sentences, and a database that can't be opened shows the unavailable
 * screen instead (T-8).
 */
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";

import { App } from "./App";
import { installFakeBackend, rustError } from "./test/fakeBackend";

describe("logging a session", () => {
  it("starts, adds an exercise, logs a set, finishes and shows the verdict", async () => {
    const backend = installFakeBackend();
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "Start session" }));
    await user.click(await screen.findByRole("button", { name: "Add Bench Press" }));
    const form = await screen.findByRole("form", { name: "Log a set of Bench Press" });
    await user.type(within(form).getByLabelText("Load"), "100");
    await user.selectOptions(within(form).getByLabelText("Unit"), "kg");
    await user.type(within(form).getByLabelText("Reps"), "9");
    await user.click(within(form).getByRole("button", { name: "Log set" }));
    expect(await screen.findByText("100 kg × 9")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Finish session" }));
    const panel = await screen.findByRole("region", { name: "Did you progress?" });
    expect(within(panel).getByText("Progressed")).toBeInTheDocument();
    expect(within(panel).getByText("1 progressed")).toBeInTheDocument();
    const changes = within(panel).getByRole("list", { name: "Changes in Bench Press" });
    expect(within(changes).getAllByRole("listitem").map((item) => item.textContent)).toEqual([
      "Estimated 1RM up: 126.67 → 130.00 kg",
      "More reps at 100 kg on working set 2 (8 → 9)",
      "Volume up: 2300 → 2400 kg·reps",
    ]);
    expect(within(panel).getByText(/Compared with the last session with this exercise/)).toBeInTheDocument();
    expect(within(panel).getByText("Rules version 1")).toBeInTheDocument();

    expect(backend.writes.map(([command]) => command)).toEqual([
      "start_session",
      "add_exercise",
      "log_set",
      "finish_session",
    ]);
    const ids = backend.writes.map(([, id]) => id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const id of ids) {
      expect(id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/);
    }
  });

  it("marks a session as a deload", async () => {
    const backend = installFakeBackend();
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Start session" }));
    await user.click(await screen.findByRole("checkbox", { name: "This is a deload session" }));
    expect(await screen.findByRole("checkbox", { name: "This is a deload session" })).toBeChecked();
    expect([...backend.sessions.values()].map((s) => s.deload)).toEqual([true]);
  });
});

describe("startup", () => {
  it("shows a readable screen when the database is from a newer GymOs", async () => {
    const backend = installFakeBackend();
    backend.status = {
      state: "unavailable",
      error: rustError("SCHEMA_TOO_NEW"),
      database: "/Users/me/Library/Application Support/io.github.alejandroad.gymos/gymos.db",
      backups: "/Users/me/Library/Application Support/io.github.alejandroad.gymos",
      schema: { found: 2, supported: 1 },
    };
    render(<App />);

    expect(await screen.findByRole("heading", { name: "GymOs can't open your data" })).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("This database was created by a newer version of GymOs.");
    expect(screen.getByText(/uses schema 2; this build supports up to schema 1/)).toBeInTheDocument();
    expect(screen.getByText(/io\.github\.alejandroad\.gymos\/gymos\.db$/)).toBeInTheDocument();
    expect(screen.queryByText(/RAW RUST MESSAGE/)).toBeNull();
    expect(screen.queryByRole("navigation")).toBeNull();
  });

  it("shows the unavailable screen when startup_status itself fails", async () => {
    installFakeBackend({
      startupStatus: () => {
        throw rustError("STORE_UNAVAILABLE");
      },
    });
    render(<App />);
    expect(await screen.findByRole("alert")).toHaveTextContent("The database couldn't be opened.");
  });

  it("shows a rejection that isn't an IpcError as INTERNAL, never its raw text", async () => {
    installFakeBackend({
      listExercises: () => {
        throw "invalid args `exercise` for command `list_exercises`: secret detail";
      },
    });
    render(<App />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Something went wrong inside GymOs. Try again.");
    expect(screen.queryByText(/secret detail/)).toBeNull();
  });
});
