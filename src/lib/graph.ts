// SVG paths for the 24 h battery graph (battery_graph.py). A 0 reading means
// "not reporting" and breaks the line instead of dropping it to the axis.
import type { HistoryPoint } from "../api";

export const WINDOW_SECS = 24 * 3600;

export interface Plot {
  left: number;
  top: number;
  width: number;
  height: number;
}

export function xPos(t: number, now: number, plot: Plot): number {
  const start = now - WINDOW_SECS;
  return plot.left + ((t - start) / WINDOW_SECS) * plot.width;
}

export function yPos(pct: number, plot: Plot): number {
  return plot.top + plot.height - (pct / 100) * plot.height;
}

export function seriesPath(points: HistoryPoint[], key: "l" | "r" | "c", now: number, plot: Plot): string {
  let d = "";
  let pen = false;
  for (const p of points) {
    if (p[key] === 0) {
      pen = false;
      continue;
    }
    const x = xPos(p.t, now, plot).toFixed(1);
    const y = yPos(p[key], plot).toFixed(1);
    d += `${pen ? "L" : "M"}${x} ${y} `;
    pen = true;
  }
  return d.trim();
}
