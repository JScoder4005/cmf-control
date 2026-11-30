// Stroke icons ported from anc_toggle.py (24×24 viewBox, 1.8 px round strokes)
// and filled transport icons from now_playing.py.

const stroke = { fill: "none", stroke: "currentColor", strokeWidth: 1.8, strokeLinecap: "round", strokeLinejoin: "round" } as const;

function Bars({ h }: { h: [number, number][] }) {
  const xs = [3, 7, 11, 15, 19];
  return (
    <>
      {xs.map((x, i) => (
        <line key={x} x1={x} y1={h[i][0]} x2={x} y2={h[i][1]} />
      ))}
    </>
  );
}

export function AncIcon({ mode, size = 22 }: { mode: number; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" {...stroke}>
      {mode === 0x05 && (
        <>
          <circle cx={12} cy={12} r={9} />
          <line x1={5.6} y1={5.6} x2={18.4} y2={18.4} />
        </>
      )}
      {mode === 0x07 && (
        <>
          <ellipse cx={12} cy={11} rx={6} ry={7} />
          <circle cx={12} cy={11} r={2.5} />
          <line x1={9} y1={20} x2={13} y2={20} />
        </>
      )}
      {mode === 0x03 && <Bars h={[[11, 13], [9, 15], [10, 14], [8, 16], [6, 18]]} />}
      {mode === 0x02 && <Bars h={[[10, 14], [7, 17], [4, 20], [7, 17], [10, 14]]} />}
      {mode === 0x01 && (
        <>
          <polygon points="12,2 4,5 4,12 12,22 20,12 20,5" />
          <polyline points="9,12 11,14 15,10" />
        </>
      )}
    </svg>
  );
}

export function TransportIcon({ kind }: { kind: "play" | "pause" | "next" | "prev" }) {
  const s = 28;
  const c = s / 2;
  const r = s / 5;
  let shapes;
  if (kind === "play") {
    const q = s / 4;
    shapes = <polygon points={`${c - q * 0.6},${c - q} ${c - q * 0.6},${c + q} ${c + q},${c}`} />;
  } else if (kind === "pause") {
    const w = s / 10;
    const h = s / 3;
    shapes = (
      <>
        <rect x={c - 1.8 * w} y={c - h / 2} width={1.2 * w} height={h} />
        <rect x={c + 0.6 * w} y={c - h / 2} width={1.2 * w} height={h} />
      </>
    );
  } else {
    const d = kind === "next" ? 1 : -1;
    shapes = (
      <>
        <polygon points={`${c - d * r * 1.3},${c - r} ${c - d * r * 1.3},${c + r} ${c},${c}`} />
        <polygon points={`${c},${c - r} ${c},${c + r} ${c + d * r * 1.3},${c}`} />
      </>
    );
  }
  return (
    <svg width={s} height={s} viewBox={`0 0 ${s} ${s}`} aria-hidden="true" fill="currentColor">
      {shapes}
    </svg>
  );
}
