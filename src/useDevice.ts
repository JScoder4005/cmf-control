import { useEffect, useState } from "react";
import { api, onState, type DeviceState, type HistoryPoint } from "./api";

const HISTORY_REFRESH_MS = 5 * 60_000;

/** Live device state: initial fetch, then every `device-state` event. */
export function useDevice(): DeviceState | null {
  const [state, setState] = useState<DeviceState | null>(null);
  useEffect(() => {
    let alive = true;
    api.getState().then((s) => alive && setState(s));
    const unlisten = onState((s) => alive && setState(s));
    return () => {
      alive = false;
      unlisten.then((f) => f());
    };
  }, []);
  return state;
}

/** 24 h battery history, refreshed every 5 min and whenever `trigger` changes. */
export function useBatteryHistory(trigger: unknown): HistoryPoint[] {
  const [points, setPoints] = useState<HistoryPoint[]>([]);
  useEffect(() => {
    let alive = true;
    const load = () => api.batteryHistory().then((p) => alive && setPoints(p));
    load();
    const id = setInterval(load, HISTORY_REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, [trigger]);
  return points;
}

/** Unix seconds, ticking once a second (sleep timer countdown). */
export function useNow(): number {
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    const id = setInterval(() => setNow(Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(id);
  }, []);
  return now;
}
