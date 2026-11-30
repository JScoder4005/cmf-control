import { useCallback, useEffect, useState } from "react";
import { AncControl } from "./components/AncControl";
import { BassControl } from "./components/BassControl";
import { BatteryGraph } from "./components/BatteryGraph";
import { BatteryRow } from "./components/BatteryRow";
import { Card } from "./components/Card";
import { CustomEq } from "./components/CustomEq";
import { EQ_CUSTOM, EqPicker } from "./components/EqPicker";
import { Header } from "./components/Header";
import { NowPlaying } from "./components/NowPlaying";
import { Settings } from "./components/Settings";
import { SleepTimer } from "./components/SleepTimer";
import { TouchControls } from "./components/TouchControls";
import { useBatteryHistory, useDevice, useNow } from "./useDevice";

const ERROR_MS = 4000;

export default function App() {
  const state = useDevice();
  const now = useNow();
  const history = useBatteryHistory(state?.battery?.left ?? null);
  const [error, setError] = useState<string | null>(null);
  const onError = useCallback((e: unknown) => setError(String(e)), []);

  useEffect(() => {
    if (!error) return;
    const id = setTimeout(() => setError(null), ERROR_MS);
    return () => clearTimeout(id);
  }, [error]);

  if (!state) return null;
  const disabled = state.connection !== "connected";

  return (
    <main className="app">
      <Header state={state} />
      {error && (
        <div className="error" role="alert">
          {error}
        </div>
      )}
      <Card title="Battery">
        <BatteryRow battery={disabled ? null : state.battery} />
      </Card>
      <Card title="Now playing">
        <NowPlaying np={state.nowPlaying} onError={onError} />
      </Card>
      <Card title="Noise control">
        <AncControl anc={disabled ? null : state.anc} disabled={disabled} onError={onError} />
      </Card>
      <Card title="Sound profile">
        <EqPicker eq={disabled ? null : state.eq} disabled={disabled} onError={onError} />
        {!disabled && state.eq === EQ_CUSTOM && <CustomEq value={state.customEq} disabled={disabled} onError={onError} />}
      </Card>
      <Card title="Settings">
        <Settings state={state} disabled={disabled} onError={onError} />
      </Card>
      <Card title="Bass enhance">
        <BassControl bass={disabled ? null : state.bass} disabled={disabled} onError={onError} />
      </Card>
      <Card title="Sleep timer">
        <SleepTimer endsAt={state.sleepTimerEndsAt} minutes={state.sleepTimerMinutes} now={now} onError={onError} />
      </Card>
      <Card title="Last 24h">
        <BatteryGraph points={history} now={now} />
      </Card>
      <Card title="Touch controls">
        <TouchControls gestures={state.gestures} disabled={disabled} onError={onError} />
      </Card>
    </main>
  );
}
