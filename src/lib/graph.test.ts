import { describe, expect, it } from "vitest";
import { seriesPath, WINDOW_SECS, xPos, yPos } from "./graph";

const plot = { left: 36, top: 8, width: 240, height: 100 };
const now = 100_000;

describe("graph", () => {
  it("maps the 24 h window and 0–100 %", () => {
    expect(xPos(now - WINDOW_SECS, now, plot)).toBe(36);
    expect(xPos(now, now, plot)).toBe(276);
    expect(yPos(100, plot)).toBe(8);
    expect(yPos(0, plot)).toBe(108);
  });

  it("breaks the line at zero readings", () => {
    const pts = [
      { t: now - 3600, l: 80, r: 1, c: 1 },
      { t: now - 1800, l: 0, r: 1, c: 1 },
      { t: now - 900, l: 70, r: 1, c: 1 },
      { t: now, l: 60, r: 1, c: 1 },
    ];
    const d = seriesPath(pts, "l", now, plot);
    expect(d.match(/M/g)?.length).toBe(2);
    expect(d.match(/L/g)?.length).toBe(1);
  });

  it("empty history gives an empty path", () => {
    expect(seriesPath([], "c", now, plot)).toBe("");
  });
});
