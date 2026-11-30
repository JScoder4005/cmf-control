import { describe, expect, it } from "vitest";
import { actionLabel, batteryTone, countdown, formatGain, formatPct, rssiBars } from "./format";

describe("format", () => {
  it("battery tone", () => {
    expect(batteryTone(0, true)).toBe("empty");
    expect(batteryTone(15, true)).toBe("charging");
    expect(batteryTone(20, false)).toBe("low");
    expect(batteryTone(21, false)).toBe("normal");
  });

  it("percent", () => {
    expect(formatPct(0)).toBe("—");
    expect(formatPct(87)).toBe("87%");
  });

  it("gain uses a true minus", () => {
    expect(formatGain(3)).toBe("+3");
    expect(formatGain(0)).toBe("0");
    expect(formatGain(-4)).toBe("−4");
  });

  it("rssi bars match rssi.py thresholds", () => {
    expect(rssiBars(null)).toBe(0);
    expect(rssiBars(-50)).toBe(5);
    expect(rssiBars(-55)).toBe(4);
    expect(rssiBars(-66)).toBe(3);
    expect(rssiBars(-80)).toBe(2);
    expect(rssiBars(-95)).toBe(1);
  });

  it("countdown_from_deadline", () => {
    expect(countdown(null, 100)).toBeNull();
    expect(countdown(1000, 1000 - 125)).toBe("02:05");
    expect(countdown(1000, 2000)).toBe("00:00");
  });

  it("action_label_unknown", () => {
    expect(actionLabel(0x09)).toBe("Next Track");
    expect(actionLabel(0x17)).toBe("0x17");
  });
});
