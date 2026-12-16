/** Entered values are read and shown exactly, from integers. */
import { describe, expect, it } from "vitest";

import {
  formatEffort,
  formatLoad,
  formatMetrics,
  formatWhen,
  hundredths,
  parseCount,
  parseLoad,
  plotValue,
} from "./format";

describe("format", () => {
  it("scales a chart point from Rust's hundredths, in one place", () => {
    expect(plotValue(10_250)).toBe(102.5);
    expect(plotValue(29_283)).toBe(292.83);
    expect(plotValue(0)).toBe(0);
  });

  it("reads loads exactly, without floats", () => {
    expect(parseLoad("102.5", "kg")).toEqual({ hundredths: 10_250, unit: "kg" });
    expect(parseLoad(" 102,25 ", "lb")).toEqual({ hundredths: 10_225, unit: "lb" });
    expect(parseLoad("0.05", "kg")).toEqual({ hundredths: 5, unit: "kg" });
    expect(parseLoad("0.1", "kg")).toEqual({ hundredths: 10, unit: "kg" });
    for (const bad of ["", "abc", "1.234", "-5", "1e3", "1.", ".5", "12345678"]) {
      expect(parseLoad(bad, "kg")).toBeNull();
    }
    expect(parseCount("8")).toBe(8);
    expect(parseCount("8.5")).toBeNull();
  });

  it("shows entered values exactly", () => {
    expect(hundredths(10_000)).toBe("100");
    expect(hundredths(10_250)).toBe("102.5");
    expect(hundredths(10_225)).toBe("102.25");
    expect(hundredths(5)).toBe("0.05");
    expect(formatLoad({ hundredths: 22_046, unit: "lb" })).toBe("220.46 lb");
    expect(formatEffort({ scale: "rpe", halfPoints: 17 })).toBe("RPE 8.5");
    expect(formatEffort({ scale: "rpe", halfPoints: 20 })).toBe("RPE 10");
    expect(formatEffort({ scale: "rir", reps: 2 })).toBe("RIR 2");
    expect(
      formatMetrics({ mode: "distanceLoad", millimetres: 40_500, load: { hundredths: 3_200, unit: "kg" }, seconds: null }),
    ).toBe("40.5 m with 32 kg");
  });

  it("shows a time on the clock the user had then", () => {
    /* Monday 2026-11-23 23:30 in UTC−6 is already Tuesday in UTC. */
    const monday = formatWhen({ utcMs: Date.UTC(2026, 10, 24, 5, 30), offsetMin: -360 });
    expect(monday).toMatch(/Mon/);
    expect(monday).toMatch(/23/);
  });
});
