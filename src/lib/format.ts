// Display rules ported from the Qt widgets (cmf_control/ui/widgets/*).

export const LOW_BATTERY = 20;

export type BatteryTone = "empty" | "charging" | "low" | "normal";

/** battery_bar.py: 0 = not reporting, charging wins over low. */
export function batteryTone(level: number, charging: boolean): BatteryTone {
  if (level === 0) return "empty";
  if (charging) return "charging";
  if (level <= LOW_BATTERY) return "low";
  return "normal";
}

export function formatPct(level: number): string {
  return level === 0 ? "—" : `${level}%`;
}

/** custom_eq.py _fmt: "+3", "0", "−3" (true minus sign). */
export function formatGain(v: number): string {
  if (v > 0) return `+${v}`;
  if (v === 0) return "0";
  return `−${-v}`;
}

/** Lit bars out of 5, same thresholds as rssi.py rssi_to_bars. */
export function rssiBars(rssi: number | null): number {
  if (rssi === null) return 0;
  if (rssi >= -50) return 5;
  if (rssi >= -60) return 4;
  if (rssi >= -70) return 3;
  if (rssi >= -80) return 2;
  return 1;
}

/** "MM:SS" left until `endsAt` (unix seconds), or null when not running. */
export function countdown(endsAt: number | null, nowSec: number): string | null {
  if (endsAt === null) return null;
  const left = Math.max(0, endsAt - nowSec);
  const m = Math.floor(left / 60);
  const s = left % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

// cmf_core::features::gestures::ACTIONS / SLOTS
export const ACTIONS: ReadonlyArray<readonly [number, string]> = [
  [0x01, "None"],
  [0x02, "Play/Pause"],
  [0x08, "Prev Track"],
  [0x09, "Next Track"],
  [0x0b, "Voice Assistant"],
  [0x12, "Volume Up"],
  [0x13, "Volume Down"],
  [0x0a, "Noise Control"],
];

export const GESTURE_SLOTS: ReadonlyArray<{ label: string; device: number; buttonId: number; gestureType: number }> = [
  { label: "Left Double", device: 0x02, buttonId: 0x01, gestureType: 0x02 },
  { label: "Left Triple", device: 0x02, buttonId: 0x01, gestureType: 0x03 },
  { label: "Left Hold", device: 0x02, buttonId: 0x01, gestureType: 0x07 },
  { label: "Right Double", device: 0x03, buttonId: 0x01, gestureType: 0x02 },
  { label: "Right Triple", device: 0x03, buttonId: 0x01, gestureType: 0x03 },
  { label: "Right Hold", device: 0x03, buttonId: 0x01, gestureType: 0x07 },
];

/** Case dial (gesture device 4, read from real buds 2026-11-28). */
export const DIAL_DEVICE = 0x04;
export const DIAL_SLOTS: ReadonlyArray<{ label: string; device: number; buttonId: number; gestureType: number }> = [
  { label: "Dial Press", device: DIAL_DEVICE, buttonId: 0x01, gestureType: 0x01 },
  { label: "Dial Double", device: DIAL_DEVICE, buttonId: 0x01, gestureType: 0x02 },
  { label: "Dial Triple", device: DIAL_DEVICE, buttonId: 0x01, gestureType: 0x03 },
  { label: "Dial Hold", device: DIAL_DEVICE, buttonId: 0x01, gestureType: 0x07 },
];

export const NEXT_TRACK = 0x09;
export const PREV_TRACK = 0x08;

/** What the dial wheel needs (dial-control): double = Next opens it, triple = Previous. */
export const DIAL_WHEEL_SETUP = [
  { device: DIAL_DEVICE, button_id: 0x01, gesture_type: 0x02, action: NEXT_TRACK },
  { device: DIAL_DEVICE, button_id: 0x01, gesture_type: 0x03, action: PREV_TRACK },
] as const;

/** Known action name, else the raw byte (buds report actions we haven't mapped). */
export function actionLabel(action: number): string {
  const known = ACTIONS.find(([v]) => v === action);
  return known ? known[1] : `0x${action.toString(16).padStart(2, "0")}`;
}
