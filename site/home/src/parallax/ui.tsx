import type { ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { blink } from "../flicker-load/flicker";
import { EASE_OUT, reduced } from "./fx";

/** The knob slides with two echoes behind it and stretches 12% on the way. */
export function Switch({ on, onChange, children }: { on: boolean; onChange: (v: boolean) => void; children: ComponentChildren }) {
  const [moved, setMoved] = useState(0);
  return (
    <button type="button" role="switch" aria-checked={on} class={`px-switch${on ? " on" : ""}`} onClick={() => { setMoved(moved + 1); onChange(!on); }}>
      <span class={`px-switch-track${moved ? ` m${moved % 2}` : ""}`}><i /><i /><i /></span>
      <span>{children}</span>
    </button>
  );
}

/** Square knob. Follows the pointer exactly while held, stretches as it moves, and rubber-bands past the ends. */
export function Slider({ value, min, max, step = 1, label, unit = "", onChange }: { value: number; min: number; max: number; step?: number; label: string; unit?: string; onChange: (v: number) => void }) {
  const track = useRef<HTMLDivElement>(null);
  const [held, setHeld] = useState(false);
  const [over, setOver] = useState(0);
  const [stretch, setStretch] = useState(false);
  const calm = useRef(0);
  const pct = ((value - min) / (max - min)) * 100;

  const at = (e: PointerEvent) => {
    const b = track.current!.getBoundingClientRect();
    const raw = e.clientX - b.left;
    setOver(raw < 0 ? raw / 4 : raw > b.width ? (raw - b.width) / 4 : 0);
    const v = min + Math.min(1, Math.max(0, raw / b.width)) * (max - min);
    const next = Math.round(v / step) * step;
    if (next !== value) {
      setStretch(true);
      clearTimeout(calm.current);
      calm.current = window.setTimeout(() => setStretch(false), 90);
    }
    onChange(next);
  };
  const key = (e: KeyboardEvent) => {
    const d = e.key === "ArrowRight" || e.key === "ArrowUp" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowDown" ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    onChange(Math.min(max, Math.max(min, value + d * step * (e.shiftKey ? 10 : 1))));
  };
  const left = `calc(${pct}% + ${over}px)`;
  return (
    <div class="px-slider">
      <div class="px-slider-head"><span>{label}</span><span>{value}{unit}</span></div>
      <div ref={track} class={`px-slider-track${held ? " held" : ""}`}
        onPointerDown={(e) => { (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId); setHeld(true); at(e); }}
        onPointerMove={(e) => held && at(e)}
        onPointerUp={() => { setHeld(false); setOver(0); setStretch(false); }}
        onPointerCancel={() => { setHeld(false); setOver(0); setStretch(false); }}>
        <i style={{ left }} /><i style={{ left }} />
        <div class="px-slider-knob" role="slider" tabIndex={0} aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={value}
          onKeyDown={key} style={{ left, scale: stretch ? "1.12 1" : "1 1" }} />
      </div>
    </div>
  );
}

/** A moving bar under the active tab, with two echoes that arrive late. */
export function Tabs({ items, value, onChange }: { items: string[]; value: number; onChange: (i: number) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const place = () => {
    const el = ref.current, b = el?.querySelectorAll<HTMLElement>("button")[value];
    if (!el || !b) return;
    el.style.setProperty("--x", `${b.offsetLeft}px`);
    el.style.setProperty("--w", `${b.offsetWidth}px`);
  };
  useLayoutEffect(place, [value]);
  useEffect(() => {
    const ro = new ResizeObserver(place);
    ro.observe(ref.current!);
    return () => ro.disconnect();
  });
  return (
    <div ref={ref} class="px-tabs" role="tablist">
      {items.map((t, i) => <button type="button" role="tab" aria-selected={i === value} onClick={() => onChange(i)}>{t}</button>)}
      <i /><i /><i />
    </div>
  );
}

/** Opens from the trigger at 0.95 and closes back into it, 20% faster. Rows blink on 30ms apart. */
export function Dropdown<T extends string | number>({ label, value, options, onChange, align }: { label: string; value?: T; options: { value: T; label: string }[]; onChange: (v: T) => void; align?: "right" }) {
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const pop = useRef<HTMLDivElement>(null);
  const current = options.find((o) => o.value === value);

  const close = () => {
    const el = pop.current;
    if (!el) return;
    const a = el.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "scale(.95)" }], { duration: reduced() ? 1 : 160, easing: "ease-in", fill: "forwards" });
    a.finished.catch(() => {}).finally(() => setOpen(false));
  };
  useLayoutEffect(() => {
    if (!open || !pop.current) return;
    pop.current.animate([{ opacity: 0, transform: "scale(.95)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: EASE_OUT });
    pop.current.querySelectorAll("button").forEach((b, i) => blink(b, 40 + i * 30));
    const out = (e: PointerEvent) => { if (!wrap.current?.contains(e.target as Node)) close(); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") close(); };
    document.addEventListener("pointerdown", out);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("pointerdown", out); document.removeEventListener("keydown", esc); };
  }, [open]);

  return (
    <div ref={wrap} class="px-drop">
      <button type="button" class="px-drop-trigger" aria-haspopup="menu" aria-expanded={open} onClick={() => (open ? close() : setOpen(true))}>
        <span>{label}{current ? `: ${current.label}` : ""}</span>
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M1 4l5 5 5-5" fill="none" stroke="currentColor" stroke-width="2" /></svg>
      </button>
      {open && (
        <div ref={pop} class={`px-pop${align ? " right" : ""}`} role="menu">
          {options.map((o) => (
            <button type="button" role="menuitemradio" aria-checked={o.value === value} onClick={() => { onChange(o.value); close(); }}>{o.label}</button>
          ))}
        </div>
      )}
    </div>
  );
}
