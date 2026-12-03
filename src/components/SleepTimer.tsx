import { api } from "../api";
import { countdown } from "../lib/format";

export const SLEEP_PRESETS = [10, 20, 30, 45, 60];

export function SleepTimer({ endsAt, minutes, now, onError }: { endsAt: number | null; minutes: number | null; now: number; onError: (e: unknown) => void }) {
  const left = countdown(endsAt, now);
  return (
    <div className="sleep">
      {SLEEP_PRESETS.map((m) => (
        <button key={m} className="chip" aria-pressed={endsAt !== null && minutes === m} onClick={() => api.startSleepTimer(m).catch(onError)}>
          {m}m
        </button>
      ))}
      <button className="chip cancel" disabled={endsAt === null} onClick={() => api.cancelSleepTimer().catch(onError)}>
        CANCEL
      </button>
      {left && <span className="sleep-left">{left}</span>}
    </div>
  );
}
