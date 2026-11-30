export function Toggle({ on, disabled, label, onChange }: { on: boolean; disabled: boolean; label: string; onChange: (on: boolean) => void }) {
  return <button className="toggle" role="switch" aria-checked={on} aria-label={label} disabled={disabled} onClick={() => onChange(!on)} />;
}
