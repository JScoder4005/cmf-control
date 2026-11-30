import { api, type GestureSlot } from "../api";
import { ACTIONS, GESTURE_SLOTS, actionLabel } from "../lib/format";

export function TouchControls({ gestures, disabled, onError }: { gestures: GestureSlot[]; disabled: boolean; onError: (e: unknown) => void }) {
  return (
    <div className="rows gestures">
      {GESTURE_SLOTS.map((s) => {
        const current = gestures.find((g) => g.device === s.device && g.button_id === s.buttonId && g.gesture_type === s.gestureType);
        const action = current?.action ?? 0x01;
        const known = ACTIONS.some(([v]) => v === action);
        return (
          <div key={s.label} className="row">
            <span className="gesture-label">{s.label}</span>
            <select
              className="select"
              aria-label={s.label}
              disabled={disabled}
              value={action}
              onChange={(e) =>
                api.setGesture({ device: s.device, button_id: s.buttonId, gesture_type: s.gestureType, action: Number(e.target.value) }).catch(onError)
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
      })}
    </div>
  );
}
