// Reconnect toast (connect_popup.py): rendered in the `popup` window, which the
// Rust side shows top-centre on a reconnect and hides again.
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { inTauri } from "./api";
import { BatteryRow } from "./components/BatteryRow";
import { useDevice } from "./useDevice";

export const POPUP_SHOW_EVENT = "popup-show";
export const POPUP_HOLD_MS = 3500;

export function Popup() {
  const state = useDevice();
  const [shown, setShown] = useState(0);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    if (!inTauri) return;
    const un = listen(POPUP_SHOW_EVENT, () => {
      setLeaving(false);
      setShown((n) => n + 1);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const id = setTimeout(() => setLeaving(true), POPUP_HOLD_MS);
    return () => clearTimeout(id);
  }, [shown]);

  return (
    <div key={shown} className={`popup${leaving ? " leaving" : ""}`}>
      <div className="popup-head">
        <span>CMF BUDS PRO 2</span>
        <i />
      </div>
      <BatteryRow battery={state?.battery ?? null} />
    </div>
  );
}
