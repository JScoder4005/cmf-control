// Three dot faders, −6…+6 dB (custom_eq.py). Drag, click, wheel, arrows,
// PageUp/PageDown, Home/0 resets, double-click resets. Writes are debounced so
// a drag sends one command, and the local value wins until that write is out.
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { api, type CustomEq as CustomEqValue } from "../api";
import { formatGain } from "../lib/format";

export const GAIN_MIN = -6;
export const GAIN_MAX = 6;
export const SEND_DEBOUNCE_MS = 250;
const PITCH = 12;
const HEIGHT = (GAIN_MAX - GAIN_MIN) * PITCH + 20;
const TOP = (HEIGHT - (GAIN_MAX - GAIN_MIN) * PITCH) / 2;
const BANDS = ["bass", "mid", "treble"] as const;
type Band = (typeof BANDS)[number];

const clamp = (v: number) => Math.max(GAIN_MIN, Math.min(GAIN_MAX, Math.round(v)));
const yFor = (v: number) => TOP + (GAIN_MAX - v) * PITCH;

function Fader({ band, value, disabled, scale, onChange }: { band: Band; value: number; disabled: boolean; scale: boolean; onChange: (v: number) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const valueAt = (clientY: number) => {
    const top = ref.current?.getBoundingClientRect().top ?? 0;
    return clamp(GAIN_MAX - (clientY - top - TOP) / PITCH);
  };
  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (disabled) return;
    e.currentTarget.setPointerCapture?.(e.pointerId);
    onChange(valueAt(e.clientY));
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!disabled && e.buttons & 1) onChange(valueAt(e.clientY));
  };
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (disabled) return;
    const next: Record<string, number> = {
      ArrowUp: value + 1, ArrowRight: value + 1, ArrowDown: value - 1, ArrowLeft: value - 1,
      PageUp: GAIN_MAX, End: GAIN_MAX, PageDown: GAIN_MIN, Home: 0, "0": 0,
    };
    if (e.key in next) {
      e.preventDefault();
      onChange(clamp(next[e.key]));
    }
  };
  const [lo, hi] = value < 0 ? [value, 0] : [0, value];
  const dots = [];
  for (let v = GAIN_MIN; v <= GAIN_MAX; v++) {
    const lit = v >= lo && v <= hi && (v !== 0 || value === 0);
    const cls = v === value ? "handle" : lit ? "lit" : v === 0 ? "zero" : "";
    dots.push(<span key={v} className={`fader-dot ${cls}`} style={{ top: yFor(v) }} />);
  }
  return (
    <div
      ref={ref}
      className="fader"
      style={{ height: HEIGHT }}
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label={`${band} gain`}
      aria-valuemin={GAIN_MIN}
      aria-valuemax={GAIN_MAX}
      aria-valuenow={value}
      aria-disabled={disabled}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onDoubleClick={() => !disabled && onChange(0)}
      onWheel={(e) => !disabled && e.deltaY !== 0 && onChange(clamp(value + (e.deltaY < 0 ? 1 : -1)))}
      onKeyDown={onKeyDown}
    >
      {dots}
      {scale &&
        ([[GAIN_MAX, "+6"], [0, "0"], [GAIN_MIN, "−6"]] as const).map(([v, t]) => (
          <span key={t} className="fader-scale" style={{ top: yFor(v) }}>
            {t}
          </span>
        ))}
    </div>
  );
}

export function CustomEq({ value, disabled, onError }: { value: CustomEqValue | null; disabled: boolean; onError: (e: unknown) => void }) {
  const device = value ?? { bass: 0, mid: 0, treble: 0 };
  const [local, setLocal] = useState<CustomEqValue>(device);
  const pending = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Device updates apply only when the user isn't mid-change.
  useEffect(() => {
    if (!pending.current) setLocal(device);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [device.bass, device.mid, device.treble]);

  useEffect(() => () => {
    if (pending.current) clearTimeout(pending.current);
  }, []);

  const change = (next: CustomEqValue) => {
    setLocal(next);
    if (pending.current) clearTimeout(pending.current);
    pending.current = setTimeout(() => {
      pending.current = null;
      api.setCustomEq(next.bass, next.mid, next.treble).catch(onError);
    }, SEND_DEBOUNCE_MS);
  };

  const flat = local.bass === 0 && local.mid === 0 && local.treble === 0;
  return (
    <div className="ceq">
      <div className="ceq-cols">
        <div className="ceq-axis" style={{ top: yFor(0) }} />
        {BANDS.map((b) => (
          <div key={b} className="ceq-col">
            <Fader band={b} value={local[b]} disabled={disabled} scale={b === "treble"} onChange={(v) => change({ ...local, [b]: v })} />
            <div className="ceq-readout">{formatGain(local[b])}</div>
            <div className="ceq-band">{b.toUpperCase()}</div>
          </div>
        ))}
      </div>
      <div className="ceq-footer">
        <span className="ceq-hint">Saved on the buds</span>
        <button className="ghost-btn" disabled={disabled || flat} onClick={() => change({ bass: 0, mid: 0, treble: 0 })}>
          RESET TO FLAT
        </button>
      </div>
    </div>
  );
}
