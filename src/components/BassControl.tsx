import { api, type Bass } from "../api";
import { Toggle } from "./Toggle";

const MAX_LEVEL = 5;

export function BassControl({ bass, disabled, onError }: { bass: Bass | null; disabled: boolean; onError: (e: unknown) => void }) {
  const enabled = !!bass?.enabled;
  const level = bass?.level ?? 0;
  const set = (e: boolean, l: number) => api.setBass(e, l).catch(onError);
  return (
    <div className="rows">
      <div className="row">
        <span className="bass-label">BASS ENHANCE</span>
        <Toggle on={enabled} disabled={disabled} label="Bass enhance" onChange={(on) => set(on, level)} />
      </div>
      {enabled && (
        <div className="slider-row">
          <input
            className="slider"
            type="range"
            min={0}
            max={MAX_LEVEL}
            step={1}
            value={level}
            disabled={disabled}
            aria-label="Bass level"
            style={{ ["--fill" as string]: `${(level / MAX_LEVEL) * 100}%` }}
            onChange={(e) => set(true, Number(e.target.value))}
          />
          <span className="slider-value">{level}</span>
        </div>
      )}
    </div>
  );
}
