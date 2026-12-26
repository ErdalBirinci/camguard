import { describe, expect, it } from "vitest";
import {
  formatConfidence,
  formatDuration,
  formatMs,
  formatPercent,
  formatRelative,
  formatUptime,
  truncate,
} from "./format";

describe("format helpers", () => {
  it("formats missing values as a dash", () => {
    expect(formatMs(null)).toBe("—");
    expect(formatMs(undefined)).toBe("—");
    expect(formatPercent(null)).toBe("—");
    expect(formatConfidence(undefined)).toBe("—");
  });

  it("formats milliseconds and percentages", () => {
    expect(formatMs(42.44)).toBe("42 ms");
    expect(formatMs(12.345, 1)).toBe("12.3 ms");
    expect(formatPercent(3.456)).toBe("3.5%");
    expect(formatConfidence(0.856)).toBe("86%");
  });

  it("formats durations", () => {
    expect(formatDuration(450)).toBe("450 ms");
    expect(formatDuration(1200)).toBe("1.2 s");
    expect(formatDuration(65_000)).toBe("1 min 5 s");
    expect(formatDuration(null)).toBe("—");
  });

  it("formats relative times", () => {
    const now = new Date("2026-12-25T12:00:00Z");
    expect(formatRelative("2026-12-25T11:59:30Z", now)).toBe("30 s ago");
    expect(formatRelative("2026-12-25T11:30:00Z", now)).toBe("30 min ago");
    expect(formatRelative("2026-12-24T12:00:00Z", now)).toBe("1 d ago");
    expect(formatRelative(null, now)).toBe("—");
  });

  it("formats uptime and truncates text", () => {
    const now = new Date("2026-12-25T12:10:00Z");
    expect(formatUptime("2026-12-25T12:00:00Z", now)).toBe("10 min 0 s");
    expect(truncate("CamGuard monitoring", 10)).toBe("CamGuard …");
    expect(truncate("short", 10)).toBe("short");
  });
});
