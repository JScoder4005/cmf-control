import { api, type GestureSlot } from "../api";
import { ACTIONS, DIAL_DEVICE, DIAL_SLOTS, DIAL_WHEEL_SETUP, GESTURE_SLOTS, actionLabel } from "../lib/format";

type Slot = { label: string; device: number; buttonId: number; gestureType: number };

function SlotRow({ slot, gestures, disabled, onError }: { slot: Slot; gestures: GestureSlot[]; disabled: boolean; onError: (e: unknown) => void }) {
  const current = gestures.find((g) => g.device === slot.device && g.button_id === slot.buttonId && g.gesture_type === slot.gestureType);
  const action = current?.action ?? 0x01;
  const known = ACTIONS.some(([v]) => v === action);
  return (
    <div className="row">
      <span className="gesture-label">{slot.label}</span>
      <select
        className="select"
        aria-label={slot.label}
        disabled={disabled}
        value={action}
        onChange={(e) =>
          api.setGesture({ device: slot.device, button_id: slot.buttonId, gesture_type: slot.gestureType, action: Number(e.target.value) }).catch(onError)
        }
      >
        {!known && <option value={action}>{actionLabel(action)}</option>}
        {ACTIONS.map(([v, name]) => (
          <option key={v} value={v}>
            {name}
          </option>
        ))}
      </select>
    </div>
  );
}

/** True when the buds already send what the dial wheel listens for. */
export function dialWheelReady(gestures: GestureSlot[]): boolean {
  return DIAL_WHEEL_SETUP.every((w) =>
    gestures.some((g) => g.device === w.device && g.button_id === w.button_id && g.gesture_type === w.gesture_type && g.action === w.action),
  );
}

export function TouchControls({ gestures, disabled, onError }: { gestures: GestureSlot[]; disabled: boolean; onError: (e: unknown) => void }) {
  const ready = dialWheelReady(gestures);
  // Dial slots the buds report that we don't model yet (e.g. button 9), shown read-only.
  const known = new Set(DIAL_SLOTS.map((d) => `${d.buttonId}:${d.gestureType}`));
  const other = gestures.filter((g) => g.device === DIAL_DEVICE && !known.has(`${g.button_id}:${g.gesture_type}`));
  const setUp = async () => {
    try {
      for (const slot of DIAL_WHEEL_SETUP) await api.setGesture({ ...slot });
    } catch (e) {
      onError(e);
    }
  };
  return (
    <div className="rows gestures">
      {GESTURE_SLOTS.map((s) => (
        <SlotRow key={s.label} slot={s} gestures={gestures} disabled={disabled} onError={onError} />
      ))}
      <div className="subhead">CASE DIAL</div>
      {DIAL_SLOTS.map((s) => (
        <SlotRow key={s.label} slot={s} gestures={gestures} disabled={disabled} onError={onError} />
      ))}
      {other.length > 0 && (
        <div className="dial-other">
          Other dial slots: {other.map((g) => `btn ${g.button_id} · type ${g.gesture_type} → ${actionLabel(g.action)}`).join("  ·  ")}
        </div>
      )}
      <div className="dial-setup">
        <span className="ceq-hint">
          {ready ? "Dial wheel ready: double press opens it, triple = previous track" : "Dial wheel needs double = Next, triple = Previous"}
        </span>
        <button className="ghost-btn" disabled={disabled || ready} onClick={setUp}>
          {ready ? "DIAL READY" : "SET UP DIAL WHEEL"}
        </button>
      </div>
    </div>
  );
}
