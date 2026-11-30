import { ANC_MODES, api } from "../api";
import { AncIcon } from "./icons";

export function AncControl({ anc, disabled, onError }: { anc: number | null; disabled: boolean; onError: (e: unknown) => void }) {
  return (
    <div className="seg" role="group" aria-label="Noise control">
      {ANC_MODES.map((m) => (
        <button
          key={m.value}
          className="seg-btn"
          aria-pressed={anc === m.value}
          disabled={disabled}
          title={m.label}
          onClick={() => api.setAnc(m.value).catch(onError)}
        >
          <AncIcon mode={m.value} size={18} />
          <span>{m.label}</span>
        </button>
      ))}
    </div>
  );
}
