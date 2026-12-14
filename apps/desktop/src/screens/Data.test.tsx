/**
 * The Data screen over mocked IPC: what it says before and after an export
 * or an import, and that nothing is imported without the user's yes.
 */
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { App } from "../App";
import type { ImportPreviewDto, MockCommandHandlers } from "../bindings";
import { AT, installFakeBackend, rustError } from "../test/fakeBackend";
import { Data } from "./Data";

const NONE = { new: 0, identical: 0, deleted: 0 };

const PREVIEW: ImportPreviewDto = {
  preview: 7,
  file: "copy.json",
  exportedAt: AT,
  exercises: { new: 1, identical: 0, deleted: 0 },
  sessions: { new: 118, identical: 2, deleted: 1 },
  activities: NONE,
  conflict: null,
};

function show(overrides: Partial<MockCommandHandlers> = {}) {
  const backend = installFakeBackend({ previewImport: () => structuredClone(PREVIEW), ...overrides });
  const onImported = vi.fn();
  render(<Data database="/fake/gymos.db" onImported={onImported} />);
  return { backend, onImported, user: userEvent.setup() };
}

const openButton = () => screen.findByRole("button", { name: "Open a file…" });
const importButton = () => screen.findByRole("button", { name: "Import" });

describe("saving a copy", () => {
  it("names the file and counts what is in it", async () => {
    const { user } = show({
      exportArchive: () => ({ file: "GymOs 2026-12-13.json", exercises: 12, sessions: 1, activities: 3 }),
    });
    await user.click(screen.getByRole("button", { name: "Save a copy of everything" }));
    const saved = await screen.findByRole("status");
    expect(saved).toHaveTextContent(
      "Saved 12 exercises, 1 session and 3 runs or other activities to GymOs 2026-12-13.json.",
    );
    expect(saved).toHaveFocus();
  });

  it("shows nothing when the dialog is cancelled", async () => {
    const { user } = show({ exportArchive: () => null });
    const button = screen.getByRole("button", { name: "Save a copy of everything" });
    await user.click(button);
    await waitFor(() => {
      expect(button).toHaveFocus();
    });
    expect(button).toBeEnabled();
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("can be tried again after the file failed", async () => {
    let calls = 0;
    const { user } = show({
      exportArchive: () => {
        calls += 1;
        if (calls === 1) {
          throw rustError("FILE_FAILED");
        }
        return { file: "copy.json", exercises: 0, sessions: 0, activities: 0 };
      },
    });
    await user.click(screen.getByRole("button", { name: "Save a copy of everything" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The file couldn't be read or written.");
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("status")).toHaveTextContent("copy.json");
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("importing a copy", () => {
  it("says what would happen, then imports it once the user agrees", async () => {
    const importArchive = vi.fn(() => null);
    const { user, onImported } = show({ importArchive });
    await user.click(await openButton());

    expect(await screen.findByRole("heading", { name: /^copy\.json, saved / })).toHaveFocus();
    const said = [...document.querySelectorAll("dt, dd")].map((e) => e.textContent);
    expect(said).toEqual([
      "Exercises",
      "1 new",
      "Sessions",
      "118 new, 2 already here, 1 you deleted here will be skipped",
      "Runs and other activities",
      "none",
    ]);
    expect(importArchive).not.toHaveBeenCalled();

    await user.click(await importButton());
    const done = await screen.findByRole("status");
    expect(done).toHaveTextContent(
      "Imported 1 exercise, 118 sessions and 0 runs or other activities from copy.json.",
    );
    expect(done).toHaveFocus();
    expect(importArchive).toHaveBeenCalledTimes(1);
    expect(importArchive).toHaveBeenCalledWith(expect.objectContaining({ preview: 7 }));
    expect(onImported).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("button", { name: "Import" })).toBeNull();
  });

  it("shows nothing when the dialog is cancelled", async () => {
    const { user, backend } = show({ previewImport: () => null });
    await user.click(await openButton());
    await waitFor(async () => {
      expect(await openButton()).toHaveFocus();
    });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("group")).toBeNull();
    expect(backend.writes).toEqual([]);
  });

  it("sends nothing when the preview is cancelled", async () => {
    const { user, backend, onImported } = show();
    await user.click(await openButton());
    await user.click(await screen.findByRole("button", { name: "Cancel" }));
    expect(await openButton()).toHaveFocus();
    expect(screen.queryByRole("group")).toBeNull();
    expect(backend.writes).toEqual([]);
    expect(onImported).not.toHaveBeenCalled();
  });

  it("offers no import when nothing is new", async () => {
    const { user } = show({
      previewImport: () => ({ ...PREVIEW, exercises: NONE, sessions: { new: 0, identical: 2, deleted: 1 } }),
    });
    await user.click(await openButton());
    expect(await screen.findByText("There is nothing new to import.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Import" })).toBeNull();
    expect(screen.getByRole("button", { name: "Close" })).toBeInTheDocument();
  });

  it.each([
    [{ kind: "exercise", name: "Squat" }, /^The exercise “Squat” isn’t the same/],
    [{ kind: "session", startedAt: AT, title: "Push day" }, /^The session from .*2026.* \(Push day\) isn’t the same/],
    [{ kind: "run", startedAt: AT, title: null }, /^The run from .*2026/],
    [{ kind: "activity", startedAt: AT, title: null }, /^The activity from /],
  ] as const)("names the conflict and imports nothing: %o", async (conflict, words) => {
    const { user, backend } = show({ previewImport: () => ({ ...PREVIEW, conflict }) });
    await user.click(await openButton());
    expect(await screen.findByText(words)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Import" })).toBeNull();
    expect(backend.writes).toEqual([]);
  });

  it("retries a failed import with the same command ID", async () => {
    const ids: string[] = [];
    const { user, onImported } = show({
      importArchive: ({ commandId }) => {
        ids.push(commandId);
        if (ids.length === 1) {
          throw rustError("STORAGE_FAILED");
        }
        return null;
      },
    });
    await user.click(await openButton());
    await user.click(await importButton());
    const retry = await screen.findByRole("button", { name: "Try again" });
    expect(retry).toHaveFocus();
    expect(screen.queryByRole("button", { name: "Import" })).toBeNull();
    await user.click(retry);
    expect(await screen.findByRole("status")).toHaveTextContent("Imported");
    expect(ids).toHaveLength(2);
    expect(ids[0]).toBe(ids[1]);
    expect(onImported).toHaveBeenCalledTimes(1);
  });

  it("reads everything again if a failed import is cancelled, since it may have been applied", async () => {
    const { user, onImported } = show({
      importArchive: () => {
        throw rustError("STORAGE_FAILED");
      },
    });
    await user.click(await openButton());
    await user.click(await importButton());
    await screen.findByRole("alert");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onImported).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it.each(["PREVIEW_OUTDATED", "ARCHIVE_CONFLICT"] as const)("drops the preview on %s", async (code) => {
    const { user } = show({
      importArchive: () => {
        throw rustError(code);
      },
    });
    await user.click(await openButton());
    await user.click(await importButton());
    expect(await screen.findByRole("alert")).toHaveTextContent("nothing was imported. Open the file again");
    expect(screen.queryByRole("group")).toBeNull();
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
    expect(await openButton()).toHaveFocus();

    await user.click(await openButton());
    expect(await importButton()).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says why a file was refused, and opens another", async () => {
    let calls = 0;
    const { user } = show({
      previewImport: () => {
        calls += 1;
        if (calls === 1) {
          throw rustError("ARCHIVE_INVALID", "sessions[3].startedAt");
        }
        return structuredClone(PREVIEW);
      },
    });
    await user.click(await openButton());
    expect(await screen.findByRole("alert")).toHaveTextContent("The problem is at sessions[3].startedAt.");
    await user.click(await openButton());
    expect(await importButton()).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("one thing at a time", () => {
  const never = () => new Promise<never>(() => undefined);

  it("disables every button while an import runs", async () => {
    const { user } = show({ importArchive: never });
    await user.click(await openButton());
    await user.click(await importButton());
    for (const button of screen.getAllByRole("button")) {
      expect(button).toBeDisabled();
    }
    expect(screen.getAllByRole("button")).toHaveLength(3);
  });

  it.each([
    ["Save a copy of everything", { exportArchive: never }],
    ["Open a file…", { previewImport: never }],
  ])("disables every button while a dialog is open: %s", async (name, overrides) => {
    const { user } = show(overrides);
    await user.click(screen.getByRole("button", { name }));
    for (const button of screen.getAllByRole("button")) {
      expect(button).toBeDisabled();
    }
  });

  it("keeps the preview while a copy is saved first", async () => {
    const { user } = show({ exportArchive: () => ({ file: "before.json", exercises: 0, sessions: 0, activities: 0 }) });
    await user.click(await openButton());
    await importButton();
    await user.click(screen.getByRole("button", { name: "Save a copy of everything" }));
    expect(await screen.findByRole("status")).toHaveTextContent("before.json");
    expect(await importButton()).toBeEnabled();
  });

  it("forgets the last import once another file is being opened", async () => {
    const { user } = show();
    await user.click(await openButton());
    await user.click(await importButton());
    await screen.findByRole("status");
    installFakeBackend({ previewImport: never });
    await user.click(await openButton());
    expect(screen.queryByRole("status")).toBeNull();
  });
});

describe("the Data screen in the app", () => {
  it("says where the database and its backups are", async () => {
    installFakeBackend();
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Data" }));
    expect(screen.getByRole("heading", { level: 1, name: "Data" })).toBeInTheDocument();
    expect(screen.getByText("/tmp/gymos.db")).toBeVisible();
    expect(screen.getByText(/saves a backup in the same folder/)).toBeVisible();
  });

  it("still shows how an export ended after a visit to another screen", async () => {
    let fail: () => void = () => undefined;
    installFakeBackend({
      exportArchive: () =>
        new Promise<never>((_, reject) => {
          fail = () => {
            reject(rustError("DATA_INCONSISTENT"));
          };
        }),
    });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Data" }));
    await user.click(screen.getByRole("button", { name: "Save a copy of everything" }));
    await user.click(screen.getByRole("button", { name: "History" }));
    expect(screen.queryByRole("button", { name: "Save a copy of everything" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Data" }));
    expect(await openButton()).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "History" }));
    fail();
    await user.click(screen.getByRole("button", { name: "Data" }));
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(screen.getByText(/^No copy was saved\./)).toBeVisible();
  });
});

describe("the app after an import", () => {
  it("opens an unfinished session and lists the exercises that came with it", async () => {
    const backend = installFakeBackend({
      previewImport: () => structuredClone(PREVIEW),
      importArchive: () => {
        backend.exercises.push({ id: "00000000-0000-7000-8000-00000000be02", name: "Squat", mode: "weightReps", scheme: null });
        backend.sessions.set("s1", {
          id: "s1",
          startedAt: AT,
          endedAt: null,
          title: null,
          note: null,
          template: null,
          deload: false,
          source: { kind: "manual" },
          entries: [],
        });
        return null;
      },
    });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Data" }));
    await user.click(await openButton());
    await user.click(await importButton());
    expect(await screen.findByRole("button", { name: "Current session" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Exercises" }));
    expect(await screen.findByText("Squat")).toBeInTheDocument();
  });
});
