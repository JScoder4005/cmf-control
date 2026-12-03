import { useEffect, useRef, useState } from "react";
import type { HistoryPoint } from "../api";
import { seriesPath, yPos, type Plot } from "../lib/graph";

const HEIGHT = 130;
const SERIES = [
  { key: "l", label: "L", color: "var(--red)" },
  { key: "r", label: "R", color: "var(--green)" },
  { key: "c", label: "CASE", color: "var(--blue)" },
] as const;

export function BatteryGraph({ points, now }: { points: HistoryPoint[]; now: number }) {
  const ref = useRef<SVGSVGElement>(null);
  const [width, setWidth] = useState(400);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(([e]) => setWidth(e.contentRect.width));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const plot: Plot = { left: 36, top: 8, width: width - 36 - 10, height: HEIGHT - 8 - 30 };
  return (
    <svg ref={ref} className="graph" height={HEIGHT} role="img" aria-label="Battery over the last 24 hours">
      {[0, 50, 100].map((pct) => {
        const y = yPos(pct, plot);
        return (
          <g key={pct}>
            <line x1={plot.left} x2={plot.left + plot.width} y1={y} y2={y} stroke="var(--card-border)" />
            <text x={plot.left - 4} y={y + 3} textAnchor="end">
              {pct}%
            </text>
          </g>
        );
      })}
      {points.length === 0 ? (
        <text x={width / 2} y={plot.top + plot.height / 2 + 3} textAnchor="middle">
          NO HISTORY YET — DATA COLLECTS DURING USE
        </text>
      ) : (
        SERIES.map((s) => (
          <path key={s.key} d={seriesPath(points, s.key, now, plot)} fill="none" stroke={s.color} strokeWidth={1.5} strokeLinejoin="round" />
        ))
      )}
      {SERIES.map((s, i) => (
        <text key={s.key} x={plot.left + i * 50} y={HEIGHT - 14} style={{ fill: s.color }}>
          — {s.label}
        </text>
      ))}
      <text x={plot.left} y={HEIGHT - 2}>-24h</text>
      <text x={plot.left + plot.width / 2} y={HEIGHT - 2} textAnchor="middle">-12h</text>
      <text x={plot.left + plot.width} y={HEIGHT - 2} textAnchor="end">NOW</text>
    </svg>
  );
}
