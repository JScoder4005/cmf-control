import { EQ_PRESETS, api } from "../api";

export const EQ_CUSTOM = 6;

export function EqPicker({ eq, disabled, onError }: { eq: number | null; disabled: boolean; onError: (e: unknown) => void }) {
  return (
    <div className="eq-grid" role="group" aria-label="Sound profile">
      {EQ_PRESETS.map((p) => (
        <button
          key={p.value}
          className={`seg-btn${p.value === EQ_CUSTOM ? " span" : ""}`}
          aria-pressed={eq === p.value}
          disabled={disabled}
          onClick={() => api.setEq(p.value).catch(onError)}
        >
          <span>{p.label}</span>
        </button>
      ))}
    </div>
  );
}
