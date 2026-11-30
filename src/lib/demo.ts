// In-memory stand-in for the Rust side, used when the UI runs in a plain
// browser (no Tauri). Values are the ones read from real buds (FINDINGS.md).
import type { Api, DeviceState, HistoryPoint } from "../api";

type Listener = (s: DeviceState) => void;

/** A day of use: buds drain while worn, recharge in the case, case drains slowly. */
function demoHistory(now: number): HistoryPoint[] {
  const pts: HistoryPoint[] = [];
  for (let i = 288; i >= 0; i--) {
    const t = now - i * 300;
    const hoursAgo = (i * 300) / 3600;
    const worn = hoursAgo < 6 || (hoursAgo > 14 && hoursAgo < 18);
    const bud = worn ? Math.round(100 - ((hoursAgo < 6 ? 6 - hoursAgo : 18 - hoursAgo) * 9)) : 100;
    pts.push({ t, l: Math.max(5, bud), r: Math.max(5, bud - 4), c: Math.round(60 + hoursAgo * 1.2) });
  }
  return pts;
}

export function initialDemoState(connected: boolean): DeviceState {
  return {
    connection: connected ? "connected" : "disconnected",
    address: "2C:BE:EE:F0:00:3C",
    battery: connected
      ? { left: 95, right: 90, case: 72, left_charging: false, right_charging: false, case_charging: true }
      : null,
    anc: connected ? 0x07 : null,
    eq: connected ? 0 : null,
    customEq: connected ? { bass: 2, mid: 0, treble: -1 } : null,
    bass: connected ? { enabled: true, level: 3 } : null,
    gameMode: connected ? false : null,
    inEar: connected ? true : null,
    spatial: connected ? true : null,
    gestures: connected
      ? [
          { device: 2, button_id: 1, gesture_type: 2, action: 0x02 },
          { device: 2, button_id: 1, gesture_type: 3, action: 0x0b },
          { device: 2, button_id: 1, gesture_type: 7, action: 0x0a },
          { device: 3, button_id: 1, gesture_type: 2, action: 0x09 },
          { device: 3, button_id: 1, gesture_type: 3, action: 0x08 },
          { device: 3, button_id: 1, gesture_type: 7, action: 0x0a },
          // case dial, as read from real buds (FINDINGS.md)
          { device: 4, button_id: 1, gesture_type: 1, action: 0x02 },
          { device: 4, button_id: 1, gesture_type: 2, action: 0x09 },
          { device: 4, button_id: 1, gesture_type: 3, action: 0x01 },
          { device: 4, button_id: 9, gesture_type: 2, action: 0x19 },
          { device: 4, button_id: 1, gesture_type: 7, action: 0x01 },
        ]
      : [],
    firmware: connected ? "1.0.1" : null,
    rssi: connected ? -48 : null,
    nowPlaying: connected
      ? { player: "spotify", status: "Playing", title: "Time", artist: "Pink Floyd", album: "The Dark Side of the Moon", artUrl: "" }
      : null,
    sleepTimerEndsAt: null,
    sleepTimerMinutes: null,
  };
}

export function createDemoBackend() {
  const params = typeof location !== "undefined" ? new URLSearchParams(location.search) : new URLSearchParams();
  let state = initialDemoState(params.get("demo") !== "disconnected");
  const listeners = new Set<Listener>();
  const now = () => Math.floor(Date.now() / 1000);
  const history = demoHistory(now());
  let launchAtLogin = false;

  const set = (patch: Partial<DeviceState>) => {
    state = { ...state, ...patch };
    listeners.forEach((l) => l(state));
  };
  const ok = async () => undefined;

  const api: Api = {
    getState: async () => state,
    scan: async () => [{ address: state.address, name: "CMF Buds Pro 2" }],
    connect: async () => {
      set(initialDemoState(true));
      return true;
    },
    disconnect: async () => set(initialDemoState(false)),
    refresh: ok,
    setAnc: async (mode) => set({ anc: mode }),
    setEq: async (preset) => set({ eq: preset }),
    setCustomEq: async (bass, mid, treble) => set({ customEq: { bass, mid, treble } }),
    setBass: async (enabled, level) => set({ bass: { enabled, level } }),
    setGameMode: async (on) => set({ gameMode: on }),
    setInEar: async (on) => set({ inEar: on }),
    setSpatial: async (on) => set({ spatial: on }),
    setGesture: async (slot) =>
      set({
        gestures: state.gestures.map((g) =>
          g.device === slot.device && g.button_id === slot.button_id && g.gesture_type === slot.gesture_type ? slot : g,
        ),
      }),
    startSleepTimer: async (minutes) => set({ sleepTimerEndsAt: now() + minutes * 60, sleepTimerMinutes: minutes }),
    cancelSleepTimer: async () => set({ sleepTimerEndsAt: null, sleepTimerMinutes: null }),
    batteryHistory: async () => history,
    getLaunchAtLogin: async () => launchAtLogin,
    setLaunchAtLogin: async (on) => {
      launchAtLogin = on;
    },
    mediaControl: async (action) => {
      if (action === "play_pause" && state.nowPlaying) {
        set({ nowPlaying: { ...state.nowPlaying, status: state.nowPlaying.status === "Playing" ? "Paused" : "Playing" } });
      }
    },
  };

  const onState = async (cb: Listener) => {
    listeners.add(cb);
    return () => {
      listeners.delete(cb);
    };
  };

  return { api, onState };
}
