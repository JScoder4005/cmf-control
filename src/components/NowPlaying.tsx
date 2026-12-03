import { api, type NowPlaying as Np } from "../api";
import { TransportIcon } from "./icons";

/** Only remote/inline art loads in the webview; file:// paths are blocked. */
function artSrc(url: string): string | null {
  return /^(https?:|data:)/.test(url) ? url : null;
}

export function NowPlaying({ np, onError }: { np: Np | null; onError: (e: unknown) => void }) {
  const live = !!np;
  const art = np ? artSrc(np.artUrl) : null;
  const send = (a: "play_pause" | "next" | "previous") => api.mediaControl(a).catch(onError);
  return (
    <div className="np">
      {art ? <img className="np-art" src={art} alt="" /> : <div className="np-art" aria-hidden="true" />}
      <div className="np-text">
        <div className={`np-title${live ? " live" : ""}`}>{np ? np.title || "Unknown title" : "Not playing"}</div>
        {np && <div className="np-artist">{np.artist || np.album}</div>}
      </div>
      <div className="np-buttons">
        <button className="round-btn" disabled={!live} aria-label="Previous track" onClick={() => send("previous")}>
          <TransportIcon kind="prev" />
        </button>
        <button className="round-btn" disabled={!live} aria-label="Play or pause" onClick={() => send("play_pause")}>
          <TransportIcon kind={np?.status === "Playing" ? "pause" : "play"} />
        </button>
        <button className="round-btn" disabled={!live} aria-label="Next track" onClick={() => send("next")}>
          <TransportIcon kind="next" />
        </button>
      </div>
    </div>
  );
}
