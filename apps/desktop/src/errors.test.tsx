/**
 * Every error code renders its own message, chosen by code: the message
 * text Rust sends is never shown (DD-07).
 */
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { ErrorCode } from "./bindings";
import { ErrorNotice } from "./ErrorNotice";
import { ERROR_CODES, errorMessage, fieldLabel, isErrorCode } from "./errors";
import { asIpcError } from "./ipc";
import { rustError } from "./test/fakeBackend";

/** The code list from the Rust side (`ErrorCode::ALL`, tests/ipc_mapping.rs). */
const RUST_CODES: ErrorCode[] = [
  "INVALID_INPUT",
  "EXERCISE_NOT_FOUND",
  "SESSION_NOT_FOUND",
  "ENTRY_NOT_FOUND",
  "SET_NOT_FOUND",
  "ENDS_BEFORE_START",
  "SESSION_NOT_FINISHED",
  "MODE_MISMATCH",
  "DUPLICATE_ENTRY",
  "ACTIVITY_NOT_FOUND",
  "MOVING_EXCEEDS_ELAPSED",
  "MAX_HEART_RATE_BELOW_AVERAGE",
  "DETAIL_NOT_ALLOWED",
  "ARCHIVE_INVALID",
  "ARCHIVE_TOO_NEW",
  "ARCHIVE_TOO_LARGE",
  "ARCHIVE_CONFLICT",
  "PREVIEW_OUTDATED",
  "FILE_FAILED",
  "DATA_INCONSISTENT",
  "DATA_CORRUPT",
  "STORAGE_FAILED",
  "SCHEMA_TOO_NEW",
  "STORE_UNAVAILABLE",
  "INTERNAL",
];

describe("error messages", () => {
  it("covers exactly the codes Rust sends", () => {
    expect(ERROR_CODES).toEqual(RUST_CODES);
  });

  it.each(RUST_CODES)("renders %s with its own message, never Rust's", (code) => {
    render(<ErrorNotice error={rustError(code)} />);
    const alert = screen.getByRole("alert");
    expect(alert).toHaveTextContent(errorMessage(rustError(code)));
    expect(alert).not.toHaveTextContent(/RAW RUST MESSAGE/);
  });

  it("gives every code a distinct sentence", () => {
    const messages = RUST_CODES.map((code) => errorMessage(rustError(code)));
    expect(new Set(messages).size).toBe(RUST_CODES.length);
  });

  it("names the field of an INVALID_INPUT", () => {
    expect(fieldLabel("set.metrics.reps")).toBe("the reps");
    expect(fieldLabel("set.metrics.load")).toBe("the load");
    expect(fieldLabel("set.effort.halfPoints")).toBe("the RPE");
    expect(fieldLabel("set.effort.reps")).toBe("the RIR");
    expect(fieldLabel("values.effort.reps")).toBe("the RIR");
    expect(fieldLabel("exercise.scheme.maxReps")).toBe("the rep range");
    expect(fieldLabel("startedAt.utcMs")).toBe("the date");
    expect(fieldLabel("toString")).toBe("a value");
    expect(errorMessage(rustError("INVALID_INPUT", "exercise.name"))).toBe(
      "Check the name: that value isn't accepted.",
    );
  });

  it("says where an ARCHIVE_INVALID is", () => {
    expect(errorMessage(rustError("ARCHIVE_INVALID", "sessions[3].entries[0].exercise"))).toBe(
      "That file isn't a valid GymOs archive, so nothing was imported. The problem is at sessions[3].entries[0].exercise.",
    );
  });

  it("treats anything that isn't an IpcError as INTERNAL", () => {
    for (const value of [
      "a string from Tauri",
      new Error("boom"),
      null,
      undefined,
      42,
      { code: "NOT_A_CODE", message: "x", field: null },
      { code: "toString", message: "x", field: null },
      { code: "INTERNAL" },
    ]) {
      expect(asIpcError(value)).toEqual({ code: "INTERNAL", message: "", field: null });
    }
    const real = rustError("DATA_CORRUPT");
    expect(asIpcError(real)).toBe(real);
    expect(isErrorCode("__proto__")).toBe(false);
  });
});
