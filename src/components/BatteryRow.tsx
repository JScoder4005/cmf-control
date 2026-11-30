import type { BatteryStatus } from "../api";
import { batteryTone, formatPct } from "../lib/format";

const COLS = [
  { label: "L", level: "left", charging: "left_charging" },
  { label: "R", level: "right", charging: "right_charging" },
  { label: "CASE", level: "case", charging: "case_charging" },
] as const;

/** L / R / CASE columns; also used by the reconnect popup. */
export function BatteryRow({ battery }: { battery: BatteryStatus | null }) {
  return (
    <div className="battery">
      {COLS.map((c) => {
        const level = battery?.[c.level] ?? 0;
        const charging = battery?.[c.charging] ?? false;
        const tone = batteryTone(level, charging);
        return (
          <div key={c.label} className={`battery-col tone-${tone}`} aria-label={`${c.label} battery`}>
            <div className="battery-label">{c.label}</div>
            <div className="battery-bar">
              <div className="battery-fill" style={{ width: `${level}%` }} />
            </div>
            <div className="battery-pct">
              {formatPct(level)}
              {tone === "charging" && " ⚡"}
            </div>
          </div>
        );
      })}
    </div>
  );
}
