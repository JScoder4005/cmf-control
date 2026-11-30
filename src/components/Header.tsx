import buds from "../assets/buds_badge.png";
import type { DeviceState } from "../api";
import { rssiBars } from "../lib/format";
import { Card } from "./Card";

const STATUS = { connected: "CONNECTED", connecting: "CONNECTING", disconnected: "DISCONNECTED" } as const;

export function Header({ state }: { state: DeviceState }) {
  const connected = state.connection === "connected";
  const bars = rssiBars(state.rssi);
  return (
    <Card>
      <div className="header">
        <img className="header-photo" src={buds} alt="CMF Buds Pro 2" />
        <div className="header-info">
          <div className="brand">NOTHING TECHNOLOGY</div>
          <div className={`status ${state.connection}`} role="status">
            <span className="status-dot" />
            {STATUS[state.connection]}
          </div>
          {connected && (
            <div className="meta">
              {state.firmware && <span>FW {state.firmware}</span>}
              {state.rssi !== null && (
                <span className="rssi-wrap" title={`${state.rssi} dBm`}>
                  <span className="rssi" aria-hidden="true">
                    {[4, 6, 8, 10, 12].map((h, i) => (
                      <i key={h} className={i < bars ? "on" : ""} style={{ height: h - 2 }} />
                    ))}
                  </span>{" "}
                  {state.rssi} dBm
                </span>
              )}
            </div>
          )}
        </div>
      </div>
    </Card>
  );
}
