// Typed bridge to the Rust side (src-tauri/src/commands.rs). Field names mirror
// cmf_app::state::DeviceState (serde camelCase); cmf-core structs keep snake_case.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { disable as autostartDisable, enable as autostartEnable, isEnabled as autostartIsEnabled } from "@tauri-apps/plugin-autostart";
import { createDemoBackend } from "./lib/demo";

export type Connection = "connecting" | "connected" | "disconnected";

export interface BatteryStatus {
  left: number;
  right: number;
  case: number;
  left_charging: boolean;
  right_charging: boolean;
  case_charging: boolean;
}

export interface CustomEq {
  bass: number;
  mid: number;
  treble: number;
}

export interface Bass {
  enabled: boolean;
  level: number;
}

export interface GestureSlot {
  device: number;
  button_id: number;
  gesture_type: number;
  action: number;
}

export interface NowPlaying {
  player: string;
  status: "Playing" | "Paused" | "Stopped" | string;
  title: string;
  artist: string;
  album: string;
  artUrl: string;
}

export interface DeviceState {
  connection: Connection;
  address: string;
  battery: BatteryStatus | null;
  anc: number | null;
  eq: number | null;
  customEq: CustomEq | null;
  bass: Bass | null;
  gameMode: boolean | null;
  inEar: boolean | null;
  spatial: boolean | null;
  gestures: GestureSlot[];
  firmware: string | null;
  rssi: number | null;
  nowPlaying: NowPlaying | null;
  sleepTimerEndsAt: number | null;
  sleepTimerMinutes: number | null;
}

export interface BtDevice {
  address: string;
  name: string;
}

export interface HistoryPoint {
  t: number;
  l: number;
  r: number;
  c: number;
}

export type MediaAction = "play_pause" | "next" | "previous";

// Wire values from cmf_core::features::anc::AncMode and eq::EQ_PRESETS.
export const ANC_MODES = [
  { value: 0x05, label: "Off" },
  { value: 0x07, label: "Transparency" },
  { value: 0x03, label: "Light ANC" },
  { value: 0x02, label: "Medium ANC" },
  { value: 0x01, label: "Max ANC" },
] as const;

export const EQ_PRESETS = [
  { value: 0, label: "Balanced" },
  { value: 1, label: "Rock" },
  { value: 2, label: "Electronic" },
  { value: 3, label: "Pop" },
  { value: 4, label: "Enhance Vocals" },
  { value: 5, label: "Classical" },
  { value: 6, label: "Custom" },
] as const;

export type Api = typeof tauriApi;

const tauriApi = {
  getState: () => invoke<DeviceState>("get_state"),
  scan: () => invoke<BtDevice[]>("scan"),
  connect: (address: string) => invoke<boolean>("connect", { address }),
  disconnect: () => invoke<void>("disconnect"),
  refresh: () => invoke<void>("refresh"),
  setAnc: (mode: number) => invoke<void>("set_anc", { mode }),
  setEq: (preset: number) => invoke<void>("set_eq", { preset }),
  setCustomEq: (bass: number, mid: number, treble: number) => invoke<void>("set_custom_eq", { bass, mid, treble }),
  setBass: (enabled: boolean, level: number) => invoke<void>("set_bass", { enabled, level }),
  setGameMode: (on: boolean) => invoke<void>("set_game_mode", { on }),
  setInEar: (on: boolean) => invoke<void>("set_in_ear", { on }),
  setSpatial: (on: boolean) => invoke<void>("set_spatial", { on }),
  setGesture: (slot: GestureSlot) => invoke<void>("set_gesture", { slot }),
  startSleepTimer: (minutes: number) => invoke<void>("start_sleep_timer", { minutes }),
  cancelSleepTimer: () => invoke<void>("cancel_sleep_timer"),
  batteryHistory: () => invoke<HistoryPoint[]>("battery_history"),
  mediaControl: (action: MediaAction) => invoke<void>("media_control", { action }),
  getLaunchAtLogin: () => autostartIsEnabled(),
  setLaunchAtLogin: (on: boolean) => (on ? autostartEnable() : autostartDisable()),
};

export const DEVICE_STATE_EVENT = "device-state";

function tauriOnState(cb: (s: DeviceState) => void): Promise<UnlistenFn> {
  return listen<DeviceState>(DEVICE_STATE_EVENT, (e) => cb(e.payload));
}

/** True inside the Tauri webview; false in a plain browser (demo mode). */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

// Outside Tauri the UI talks to an in-memory demo so it can be previewed and
// screenshotted in a browser. `?demo=disconnected` starts disconnected.
const demo = inTauri ? null : createDemoBackend();

export const api: Api = demo ? demo.api : tauriApi;
export const onState: (cb: (s: DeviceState) => void) => Promise<UnlistenFn> = demo ? demo.onState : tauriOnState;
