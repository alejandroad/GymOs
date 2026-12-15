/** History pages are appended once, however often the button is clicked. */
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";

import type { SessionSummaryDto } from "../bindings";
import { AT, installFakeBackend } from "../test/fakeBackend";
import { History } from "./History";

const header = (id: string): SessionSummaryDto => ({
  id,
  startedAt: AT,
  endedAt: AT,
  template: null,
  deload: false,
  title: id,
  exercises: [],
  sets: 0,
});

it("appends an older page once when the button is double-clicked", async () => {
  installFakeBackend({
    listSessions: async ({ cursor }) => {
      if (cursor === null) {
        return { sessions: [header("new")], next: { startedAt: AT, id: "new" } };
      }
      await new Promise((resolve) => setTimeout(resolve, 50));
      return { sessions: [header("old")], next: null };
    },
  });
  render(<History names={new Map()} onOpen={() => undefined} />);
  await userEvent.dblClick(await screen.findByRole("button", { name: "Show older sessions" }));
  await expect.poll(() => screen.queryByRole("button", { name: "Show older sessions" })).toBeNull();
  await new Promise((resolve) => setTimeout(resolve, 80));
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
});
