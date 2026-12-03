# Rust Rewrite Phase 4: React UI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the Phase 3 debug panel with the real UI, matching the Qt app's look (`docs/screenshots/main_connected.png`, `main_disconnected.png`) card for card, plus the reconnect popup.

**Architecture:** React 19 function components over the typed `src/api.ts`. One `useDevice()` hook holds the live `DeviceState` (initial `getState()` + `device-state` events). Pure helpers (`src/lib/format.ts`, `src/lib/graph.ts`) carry the logic and are unit-tested with Vitest; components get interaction tests with Testing Library and a mocked `api`. Outside Tauri (plain browser) `api` falls back to a demo backend so the UI can be previewed and screenshotted headless. The reconnect popup is a second Tauri window (`popup`, frameless, always on top) rendering `?view=popup`.

**Tech Stack:** React 19, TypeScript, Vite 6, plain CSS (tokens on `:root`), `@fontsource/space-mono`, Vitest 3 + jsdom + @testing-library/react.

**Spec:** `docs/superpowers/specs/2026-11-28-rust-rewrite-design.md`

## Global Constraints (copied from the Qt app)

- Window background `#000` with a 16 px dot grid (`#0f0f0f`, 2 px dots); cards `#141414`, border `#1f1f1f`, radius 12, padding 14/18/16, gap 14, outer margin 20.
- Card titles: `#FF1744`, 9 px, letter-spacing 4 px, uppercase. Font Space Mono everywhere except the big battery numbers (system sans, 28 px, weight 600, letter-spacing −1 px).
- Colours: red `#FF1744`, green `#2ECC71`, case blue `#4A90E2`; low battery ≤ 20 % red, charging green with ⚡, 0 % shows "—".
- Selected button: white fill, black text. Inactive buttons: transparent, `#555`, border `#1c1c1c`.
- Toggle 44×24: on = white track, black knob; off = `#1e1e1e` track, `#333` border, `#555` knob; 150 ms slide.
- Custom EQ: three dot faders (−6…+6, 13 dots, pitch 12, dot 6, handle 10), drag/click/wheel/arrows/Home, double-click resets, writes debounced 250 ms, "RESET TO FLAT", "Saved on the buds". Shown only while preset = Custom (6).
- Bass: toggle + slider 0–5 (shown only when on). Sleep timer: 10/20/30/45/60 m + CANCEL (red) + `MM:SS` countdown. Graph: 0/50/100 % grid, L red / R green / CASE blue, gaps at 0, "-24h / -12h / NOW", empty text "NO HISTORY YET — DATA COLLECTS DURING USE".
- Header: buds photo 92 px radius 10 (`cmf_control/assets/buds_badge.png`), "NOTHING TECHNOLOGY", status dot + text (connected green; connecting pulses grey), "FW x · bars rssi dBm".
- Disconnected: every control disabled and dimmed, battery shows "—".
- Popup: 320×120, black 92 % opacity, red top line, "CMF BUDS PRO 2" + red dot, battery row; slides down from top, holds 3.5 s, slides up. Shown on re-connect only, not first connect.

## Review Focus

1. **Custom EQ drag floods the buds** → one write per 250 ms quiet period. → Task 2 `custom_eq_debounces_writes`.
2. **State event arrives mid-drag** and snaps the fader back → local value wins while the user is interacting; device value applies after. → Task 2 `custom_eq_keeps_local_value_while_dragging`.
3. **Disconnected** → every control disabled, nothing calls the API. → Task 2 `disabled_when_disconnected`.
4. **Gesture action the UI doesn't know** (e.g. 0x17 from the buds) → shown as `0x17`, not silently "None". → Task 1 `action_label_unknown`.
5. **Sleep timer ends while the window is hidden** → countdown derived from `sleepTimerEndsAt`, not a local tick counter. → Task 1 `countdown_from_deadline`.

---

### Task 1: Foundations — styles, fonts, helpers, demo backend, state hook

- `src/styles.css`, `src/lib/format.ts` (`batteryTone`, `formatPct`, `formatGain`, `rssiBars`, `countdown(endsAt, now)`, `actionLabel`), `src/lib/graph.ts` (`seriesPaths(points, now, w, h)`), `src/lib/demo.ts`, `src/useDevice.ts`, `src/api.ts` (demo fallback, `sleepTimerMinutes`).
- Backend: `SleepTimer` keeps `minutes`; `DeviceState.sleep_timer_minutes`.
- Vitest config + tests for every helper.

### Task 2: Cards

`Card`, `Header`, `BatteryRow`, `NowPlaying`, `AncControl` (+ SVG icons ported from `anc_toggle.py`), `EqPicker`, `CustomEq`, `Settings`, `Toggle`, `BassControl`, `SleepTimer`, `BatteryGraph`, `TouchControls`; `App` composes them. Interaction tests for ANC, EQ, custom EQ debounce/drag, toggles, sleep timer, disabled state.

### Task 3: Popup window + visual check

- `tauri.conf.json` second window `popup` (hidden, 320×120, no decorations, transparent, always on top, skip taskbar, not focused); `AppSink` shows it top-centre on a disconnected→connected transition after the first connect, emits `popup-show`, hides after 4 s.
- `?view=popup` renders `Popup`.
- Headless Chrome screenshots of demo mode (connected / disconnected) compared against the Qt screenshots; launch the real `.app` with buds.

### Task 4: CI

- `pnpm test` in `rust.yml` before `pnpm build`.
