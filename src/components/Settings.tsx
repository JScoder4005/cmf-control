import { api, type DeviceState } from "../api";
import { Toggle } from "./Toggle";

export function Settings({ state, disabled, onError }: { state: DeviceState; disabled: boolean; onError: (e: unknown) => void }) {
  const rows = [
    { label: "Game mode", on: !!state.gameMode, set: api.setGameMode },
    { label: "Spatial audio", on: !!state.spatial, set: api.setSpatial },
    { label: "In-ear detection", on: !!state.inEar, set: api.setInEar },
  ];
  return (
    <div className="rows">
      {rows.map((r) => (
        <div key={r.label} className="row">
          <span className="row-label">{r.label}</span>
          <Toggle on={r.on} disabled={disabled} label={r.label} onChange={(on) => r.set(on).catch(onError)} />
        </div>
      ))}
    </div>
  );
}
