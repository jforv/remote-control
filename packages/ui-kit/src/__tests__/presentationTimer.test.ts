import { describe, expect, it } from "vitest";
import { evaluateTimerStatus, formatDuration } from "../utils/presentationTimer.js";

describe("formatDuration", () => {
  it("formats minutes/seconds and hours/minutes/seconds", () => {
    expect(formatDuration(-5)).toBe("00:00");
    expect(formatDuration(65)).toBe("01:05");
    expect(formatDuration(3661)).toBe("01:01:01");
  });
});

describe("evaluateTimerStatus", () => {
  it("detects normal, warning (>= 80%), and overtime states", () => {
    const normal = evaluateTimerStatus(300, 1000);
    expect(normal.severity).toBe("normal");
    expect(normal.elapsedLabel).toBe("05:00");
    expect(normal.remainingLabel).toBe("-11:40");
    expect(normal.progressRatio).toBeCloseTo(0.3);

    const warning = evaluateTimerStatus(850, 1000);
    expect(warning.severity).toBe("warning");
    expect(warning.remainingLabel).toBe("-02:30");

    const overtime = evaluateTimerStatus(1045, 1000);
    expect(overtime.severity).toBe("overtime");
    expect(overtime.remainingLabel).toBe("+00:45");
    expect(overtime.progressRatio).toBe(1);
  });
});
