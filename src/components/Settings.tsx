import { useEffect, useState } from "react";
import { api, type DeviceState } from "../api";
import { Toggle } from "./Toggle";

/** App setting, not a buds setting: works while disconnected. */
function LaunchAtLogin({ onError }: { onError: (e: unknown) => void }) {
  const [on, setOn] = useState<boolean | null>(null);
  useEffect(() => {
    api.getLaunchAtLogin().then(setOn).catch(onError);
  }, [onError]);
  const toggle = (next: boolean) =>
    api
      .setLaunchAtLogin(next)
      .then(() => setOn(next))
      .catch(onError);
  return (
    <div className="row">
      <span className="row-label">Launch at login</span>
      <Toggle on={!!on} disabled={on === null} label="Launch at login" onChange={toggle} />
    </div>
  );
}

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
      <LaunchAtLogin onError={onError} />
    </div>
  );
}
