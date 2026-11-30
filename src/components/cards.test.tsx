import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api } from "../api";
import { AncControl } from "./AncControl";
import { BatteryRow } from "./BatteryRow";
import { CustomEq, SEND_DEBOUNCE_MS } from "./CustomEq";
import { EqPicker } from "./EqPicker";
import { Settings } from "./Settings";
import { SleepTimer } from "./SleepTimer";
import { TouchControls } from "./TouchControls";
import { initialDemoState } from "../lib/demo";

const noop = () => {};

beforeEach(() => {
  for (const k of Object.keys(api) as (keyof typeof api)[]) {
    vi.spyOn(api, k).mockResolvedValue(undefined as never);
  }
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("AncControl", () => {
  it("sends the mode and marks the active one", () => {
    render(<AncControl anc={0x07} disabled={false} onError={noop} />);
    expect(screen.getByRole("button", { name: /transparency/i })).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByRole("button", { name: /max anc/i }));
    expect(api.setAnc).toHaveBeenCalledWith(0x01);
  });

  it("disabled_when_disconnected", () => {
    render(<AncControl anc={null} disabled onError={noop} />);
    const max = screen.getByRole("button", { name: /max anc/i });
    expect(max).toBeDisabled();
    fireEvent.click(max);
    expect(api.setAnc).not.toHaveBeenCalled();
  });
});

describe("EqPicker", () => {
  it("sends the preset", () => {
    render(<EqPicker eq={0} disabled={false} onError={noop} />);
    fireEvent.click(screen.getByRole("button", { name: "Pop" }));
    expect(api.setEq).toHaveBeenCalledWith(3);
  });
});

describe("CustomEq", () => {
  it("custom_eq_debounces_writes", () => {
    vi.useFakeTimers();
    render(<CustomEq value={{ bass: 0, mid: 0, treble: 0 }} disabled={false} onError={noop} />);
    const bass = screen.getByRole("slider", { name: "bass gain" });
    fireEvent.keyDown(bass, { key: "ArrowUp" });
    fireEvent.keyDown(bass, { key: "ArrowUp" });
    fireEvent.keyDown(bass, { key: "ArrowUp" });
    expect(api.setCustomEq).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(SEND_DEBOUNCE_MS));
    expect(api.setCustomEq).toHaveBeenCalledTimes(1);
    expect(api.setCustomEq).toHaveBeenCalledWith(3, 0, 0);
    expect(bass).toHaveAttribute("aria-valuenow", "3");
  });

  it("custom_eq_keeps_local_value_while_dragging", () => {
    vi.useFakeTimers();
    const { rerender } = render(<CustomEq value={{ bass: 0, mid: 0, treble: 0 }} disabled={false} onError={noop} />);
    const mid = screen.getByRole("slider", { name: "mid gain" });
    fireEvent.keyDown(mid, { key: "ArrowDown" });
    rerender(<CustomEq value={{ bass: 0, mid: 5, treble: 0 }} disabled={false} onError={noop} />);
    expect(mid).toHaveAttribute("aria-valuenow", "-1");
    act(() => vi.advanceTimersByTime(SEND_DEBOUNCE_MS));
    rerender(<CustomEq value={{ bass: 0, mid: 4, treble: 0 }} disabled={false} onError={noop} />);
    expect(mid).toHaveAttribute("aria-valuenow", "4");
  });

  it("clamps, resets, and shows a true minus", () => {
    vi.useFakeTimers();
    render(<CustomEq value={{ bass: 0, mid: 0, treble: -6 }} disabled={false} onError={noop} />);
    const treble = screen.getByRole("slider", { name: "treble gain" });
    fireEvent.keyDown(treble, { key: "ArrowDown" });
    expect(treble).toHaveAttribute("aria-valuenow", "-6");
    expect(screen.getByText("−6", { selector: ".ceq-readout" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "RESET TO FLAT" }));
    act(() => vi.advanceTimersByTime(SEND_DEBOUNCE_MS));
    expect(api.setCustomEq).toHaveBeenLastCalledWith(0, 0, 0);
  });

  it("ignores input when disabled", () => {
    vi.useFakeTimers();
    render(<CustomEq value={null} disabled onError={noop} />);
    fireEvent.keyDown(screen.getByRole("slider", { name: "bass gain" }), { key: "ArrowUp" });
    act(() => vi.advanceTimersByTime(SEND_DEBOUNCE_MS));
    expect(api.setCustomEq).not.toHaveBeenCalled();
  });
});

describe("Settings", () => {
  it("toggles send the flipped value", () => {
    render(<Settings state={initialDemoState(true)} disabled={false} onError={noop} />);
    const spatial = screen.getByRole("switch", { name: "Spatial audio" });
    expect(spatial).toHaveAttribute("aria-checked", "true");
    fireEvent.click(spatial);
    expect(api.setSpatial).toHaveBeenCalledWith(false);
    fireEvent.click(screen.getByRole("switch", { name: "Game mode" }));
    expect(api.setGameMode).toHaveBeenCalledWith(true);
  });
});

describe("Launch at login", () => {
  it("reads and sets the login item, even while disconnected", async () => {
    vi.mocked(api.getLaunchAtLogin).mockResolvedValue(false);
    render(<Settings state={initialDemoState(false)} disabled onError={noop} />);
    const sw = await screen.findByRole("switch", { name: "Launch at login" });
    await vi.waitFor(() => expect(sw).toBeEnabled());
    fireEvent.click(sw);
    expect(api.setLaunchAtLogin).toHaveBeenCalledWith(true);
    expect(screen.getByRole("switch", { name: "Game mode" })).toBeDisabled();
  });
});

describe("SleepTimer", () => {
  it("starts, shows countdown, cancels", () => {
    const { rerender } = render(<SleepTimer endsAt={null} minutes={null} now={1000} onError={noop} />);
    expect(screen.getByRole("button", { name: "CANCEL" })).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: "20m" }));
    expect(api.startSleepTimer).toHaveBeenCalledWith(20);
    rerender(<SleepTimer endsAt={1000 + 1200} minutes={20} now={1000 + 5} onError={noop} />);
    expect(screen.getByRole("button", { name: "20m" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("19:55")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "CANCEL" }));
    expect(api.cancelSleepTimer).toHaveBeenCalled();
  });
});

describe("TouchControls", () => {
  it("sends the chosen action for the slot", () => {
    render(<TouchControls gestures={initialDemoState(true).gestures} disabled={false} onError={noop} />);
    fireEvent.change(screen.getByRole("combobox", { name: "Right Hold" }), { target: { value: String(0x13) } });
    expect(api.setGesture).toHaveBeenCalledWith({ device: 3, button_id: 1, gesture_type: 7, action: 0x13 });
  });

  it("shows unknown actions as hex instead of None", () => {
    render(<TouchControls gestures={[{ device: 2, button_id: 1, gesture_type: 2, action: 0x17 }]} disabled={false} onError={noop} />);
    expect(screen.getByRole("combobox", { name: "Left Double" })).toHaveDisplayValue("0x17");
  });
});

describe("Case dial", () => {
  it("shows dial slots and sets up the dial wheel", async () => {
    render(<TouchControls gestures={initialDemoState(true).gestures} disabled={false} onError={noop} />);
    expect(screen.getByRole("combobox", { name: "Dial Double" })).toHaveDisplayValue("Next Track");
    expect(screen.getByText(/btn 9/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "SET UP DIAL WHEEL" }));
    await vi.waitFor(() => expect(api.setGesture).toHaveBeenCalledTimes(2));
    expect(api.setGesture).toHaveBeenCalledWith({ device: 4, button_id: 1, gesture_type: 2, action: 0x09 });
    expect(api.setGesture).toHaveBeenCalledWith({ device: 4, button_id: 1, gesture_type: 3, action: 0x08 });
  });

  it("reports ready when the buds already match", () => {
    const g = [
      { device: 4, button_id: 1, gesture_type: 2, action: 0x09 },
      { device: 4, button_id: 1, gesture_type: 3, action: 0x08 },
    ];
    render(<TouchControls gestures={g} disabled={false} onError={noop} />);
    expect(screen.getByRole("button", { name: "DIAL READY" })).toBeDisabled();
  });
});

describe("BatteryRow", () => {
  it("tones and placeholders", () => {
    render(<BatteryRow battery={{ left: 15, right: 0, case: 72, left_charging: false, right_charging: false, case_charging: true }} />);
    expect(screen.getByLabelText("L battery")).toHaveClass("tone-low");
    expect(screen.getByLabelText("R battery")).toHaveTextContent("—");
    expect(screen.getByLabelText("CASE battery")).toHaveClass("tone-charging");
    expect(screen.getByLabelText("CASE battery")).toHaveTextContent("72% ⚡");
  });
});
