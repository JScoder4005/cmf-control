// Phase 3 debug panel: exercises every command against the live state.
// Phase 4 replaces this with the real UI on the same `api`.
import { useEffect, useState } from "react";
import { ANC_MODES, EQ_PRESETS, api, onState, type DeviceState } from "./api";

export default function App() {
  const [state, setState] = useState<DeviceState | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.getState().then(setState).catch((e) => setError(String(e)));
    const unlisten = onState(setState);
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  const run = (p: Promise<unknown>) => {
    setError(null);
    p.catch((e) => setError(String(e)));
  };

  if (!state) return <main style={styles.main}>Loading…</main>;
  const b = state.battery;
  const connected = state.connection === "connected";

  return (
    <main style={styles.main}>
      <h1 style={styles.h1}>CMF Control · debug</h1>
      <p>
        <b>{state.connection}</b> · {state.address} · fw {state.firmware ?? "—"} · rssi {state.rssi ?? "—"}
      </p>
      {b && (
        <p>
          L {b.left}%{b.left_charging ? "⚡" : ""} · R {b.right}%{b.right_charging ? "⚡" : ""} · Case {b.case}%
          {b.case_charging ? "⚡" : ""}
        </p>
      )}
      {error && <p style={{ color: "#f55" }}>{error}</p>}

      <section>
        <h2 style={styles.h2}>ANC</h2>
        {ANC_MODES.map((m) => (
          <button key={m.value} disabled={!connected} style={btn(state.anc === m.value)} onClick={() => run(api.setAnc(m.value))}>
            {m.label}
          </button>
        ))}
      </section>

      <section>
        <h2 style={styles.h2}>EQ</h2>
        {EQ_PRESETS.map((p) => (
          <button key={p.value} disabled={!connected} style={btn(state.eq === p.value)} onClick={() => run(api.setEq(p.value))}>
            {p.label}
          </button>
        ))}
      </section>

      <section>
        <h2 style={styles.h2}>Toggles</h2>
        <button disabled={!connected} style={btn(!!state.spatial)} onClick={() => run(api.setSpatial(!state.spatial))}>
          Spatial
        </button>
        <button disabled={!connected} style={btn(!!state.gameMode)} onClick={() => run(api.setGameMode(!state.gameMode))}>
          Game mode
        </button>
        <button disabled={!connected} style={btn(!!state.inEar)} onClick={() => run(api.setInEar(!state.inEar))}>
          In-ear
        </button>
      </section>

      <section>
        <h2 style={styles.h2}>Sleep timer</h2>
        <button style={btn(false)} onClick={() => run(api.startSleepTimer(1))}>1 min</button>
        <button style={btn(false)} onClick={() => run(api.cancelSleepTimer())}>Cancel</button>
        {state.sleepTimerEndsAt && <span> ends {new Date(state.sleepTimerEndsAt * 1000).toLocaleTimeString()}</span>}
      </section>

      <section>
        <h2 style={styles.h2}>Connection</h2>
        <button style={btn(false)} onClick={() => run(api.refresh())}>Refresh</button>
        <button style={btn(false)} onClick={() => run(api.disconnect())}>Disconnect</button>
        <button style={btn(false)} onClick={() => run(api.connect(state.address))}>Connect</button>
      </section>

      <pre style={styles.pre}>{JSON.stringify(state, null, 2)}</pre>
    </main>
  );
}

const btn = (active: boolean): React.CSSProperties => ({
  margin: "0 6px 6px 0",
  padding: "6px 10px",
  borderRadius: 6,
  border: "1px solid #444",
  background: active ? "#d71921" : "#1b1b1b",
  color: "#eee",
  cursor: "pointer",
});

const styles: Record<string, React.CSSProperties> = {
  main: { fontFamily: "ui-monospace, Menlo, monospace", fontSize: 13, color: "#ddd", background: "#0c0c0c", minHeight: "100vh", margin: 0, padding: 16, boxSizing: "border-box" },
  h1: { fontSize: 16, margin: "0 0 8px" },
  h2: { fontSize: 12, textTransform: "uppercase", color: "#888", margin: "14px 0 6px" },
  pre: { background: "#141414", padding: 10, borderRadius: 6, overflow: "auto", fontSize: 11 },
};
