// #10946: Broadcast's scenes as channels: a line under the camera button (on a phone, beside the menu button) and the list it
// opens. Left and right, a sideways swipe or its arrows go to another scene and stay there; the button beside it, or
// Broadcast in the camera menu, lets Broadcast choose again. What goes on comes from scene-channels.ts; nothing here moves
// the camera or takes room from the picture.
import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent } from 'react';
import { channels, type SceneList, type SceneRow } from './scene-channels.ts';
import { onSceneKeys, onSceneSwipe } from './scene-press.ts';
import './scene-line.css';
import { local } from '../start/browser-storage.ts';
import { onAir } from '../start/on-air.ts';
import { buildTakesClicks } from '../v2-engine/creator-build.ts';

/** The list is shown this long after the last press; a press is told to a screen reader once it has settled. */
const SHOWN_MS = 3_000, TOLD_MS = 500;
/** The newcomer's hint: after a quiet moment, for a while, once in a browser. */
const HINT_AFTER_MS = 2_000, HINT_MS = 9_000, HINT_KEY = 'souls:scenes-hint', SHOWS = 7;
/** Not in a live stream, where nobody watching has a key to press; and not without a store, rather than at each visit. */
export const hintDue = (store: Pick<Storage, 'getItem'> | null | undefined, search: string): boolean => !!store && !store.getItem(HINT_KEY) && !onAir(search);

const Arrow = ({ back }: { back?: boolean }) => <svg viewBox="0 0 16 16" aria-hidden="true"><path d={back ? 'M10 3 5 8l5 5' : 'm6 3 5 5-5 5'} fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" /></svg>;
const Again = () => <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.2 6.2A5.2 5.2 0 1 1 2.9 9.4M3 2.8v3.6h3.6" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" /></svg>;

/** What a screen reader is told after a press. */
export function sceneMessage(s: SceneList): string {
  if (s.nobody) return 'Nobody is here right now';
  if (s.gone) return `${s.gone} has ended`;
  if (!s.on) return s.presses ? 'Broadcast chooses the scenes again' : '';
  if (s.ended !== null) return `${s.on.name} has ended. Back to automatic in ${BACK_S} seconds.`;
  const more = s.on.detail ? ` ${s.on.detail.replace(/ · /g, '. ')}.` : '';
  return `${s.on.name}, ${s.count > 1 ? `scene ${s.at} of ${s.count}` : 'the only scene'}.${more}${s.on.mine ? ' With your Soul.' : ''}`;
}
const BACK_S = 8;
/** The scene an arrow goes to, for its label. */
export function beside(s: SceneList, dir: 1 | -1): SceneRow | null {
  const n = s.rows.length, from = s.rows.findIndex((r) => r.id === s.lit), i = from >= 0 ? from : dir > 0 ? -1 : 0;
  for (let k = 1; k <= n; k++) { const r = s.rows[(((i + dir * k) % n) + n) % n]!; if (!r.ended) return r.id === s.lit ? null : r; }
  return null;
}

export function SceneLine({ phone }: { phone: boolean }) {
  const s = useSyncExternalStore(channels.subscribe, channels.read, channels.read);
  const [open, setOpen] = useState<'press' | 'held' | null>(null), [told, setTold] = useState(''), [hint, setHint] = useState(false);
  const box = useRef<HTMLDivElement>(null), name = useRef<HTMLButtonElement>(null), list = useRef<HTMLDivElement>(null), over = useRef(false);
  const step = useRef((_: 1 | -1) => {});
  step.current = (dir) => { setHint(false); channels.step(dir); };
  useEffect(() => { const a = onSceneKeys((d) => step.current(d), buildTakesClicks), b = onSceneSwipe((d) => step.current(d)); return () => { a(); b(); }; }, []);

  // a press opens the list for a moment (on a phone it would cover the scene just swiped to); the pointer or the focus on it
  // keeps it open
  const pressed = useRef(s.presses);
  useEffect(() => {
    if (s.presses === pressed.current) return;
    pressed.current = s.presses;
    if (!phone && s.count > 1) setOpen((o) => o ?? 'press');
  }, [s.presses, phone, s.count]);
  useEffect(() => {
    if (open !== 'press') return;
    const id = setInterval(() => { if (over.current || list.current?.contains(document.activeElement)) { at = performance.now(); return; } if (performance.now() - at >= SHOWN_MS) setOpen(null); }, 100);
    let at = performance.now();
    return () => clearInterval(id);
  }, [open, s.presses]);
  // (while it is looked at, the order stays)
  useEffect(() => { if (!open) { over.current = false; return; } channels.hold(); const id = setInterval(() => channels.hold(), 5_000); return () => clearInterval(id); }, [open]);
  useEffect(() => {
    if (open !== 'held') return;
    const away = (e: PointerEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(null); };
    document.addEventListener('pointerdown', away, true); return () => document.removeEventListener('pointerdown', away, true);
  }, [open]);
  // the lit scene is in sight
  useLayoutEffect(() => { if (open) list.current?.querySelector('[aria-current=true]')?.scrollIntoView({ block: 'nearest' }); }, [open, s.lit]);

  const ended = s.ended !== null, tell = `${s.presses}|${ended}|${s.nobody}|${!!s.on}`;
  useEffect(() => { if (!s.presses && !s.nobody) return; const id = setTimeout(() => setTold(sceneMessage(channels.read())), TOLD_MS); return () => clearTimeout(id); }, [tell]); // eslint-disable-line react-hooks/exhaustive-deps -- once a press, once an end, once back to automatic: not at each second of the count
  const none = s.nobody || !!s.gone, [word, setWord] = useState(false);
  useEffect(() => { if (!none) { setWord(false); return; } setWord(true); const id = setTimeout(() => setWord(false), SHOWN_MS); return () => clearTimeout(id); }, [none, s.presses]);

  const shown = !!s.on || s.count > 1;
  useEffect(() => {
    if (!shown || s.on) return;
    const store = local();
    if (!hintDue(store, location.search)) return;
    // (one thing is said at a time in this place)
    const id = setInterval(() => { if (document.querySelector('.viewer-follow-hint')) return; clearInterval(id); setHint(true); try { store?.setItem(HINT_KEY, '1'); } catch { /* a full store: the hint comes once more */ } }, HINT_AFTER_MS);
    return () => clearInterval(id);
  }, [shown, !!s.on]);
  useEffect(() => { if (!hint) return; const id = setTimeout(() => setHint(false), HINT_MS); return () => clearTimeout(id); }, [hint]);

  // under the camera button, wherever a wrapped bar puts it
  const [left, setLeft] = useState<number | null>(null);
  useLayoutEffect(() => {
    const place = () => {
      const chip = document.querySelector('.camera-split')?.getBoundingClientRect(), frame = box.current?.offsetParent?.getBoundingClientRect(), line = box.current?.querySelector('.scene-row')?.getBoundingClientRect();
      if (chip?.width && frame) setLeft(Math.max(16, Math.min(chip.left - frame.left, frame.width - (line?.width ?? 300) - 16)));
    };
    place(); const seen = new ResizeObserver(place), hud = document.querySelector('.world-hud'), slot = document.querySelector('.hud-camera-slot');
    for (const e of [hud, slot, box.current?.querySelector('.scene-row')]) if (e) seen.observe(e);
    addEventListener('resize', place); return () => { seen.disconnect(); removeEventListener('resize', place); };
  }, [phone, shown]);

  if (!shown) return <div ref={box}><span className="scene-told" role="status">{told}</span>{word && <div className="scene-nobody viewer-follow-hint" aria-hidden="true">{sceneMessage(s)}</div>}</div>;
  const on = s.on, next = beside(s, 1), back = beside(s, -1), only = !next && !back;
  const label = on ? on.name : `${s.count} scenes`, count = !on ? '' : ended ? 'has ended' : only ? 'the only scene' : `${s.at} of ${s.count}`;
  const arrow = (dir: 1 | -1, to: SceneRow | null) => <button type="button" className="scene-arrow" disabled={!to} aria-label={`${dir > 0 ? 'Next' : 'Previous'} scene${to?.name ? `: ${to.name}` : ''}`} title={to?.name || undefined} onClick={() => step.current(dir)}><Arrow back={dir < 0} /></button>;
  const toggle = () => { setHint(false); if (open === 'held') { setOpen(null); return; } setOpen('held'); requestAnimationFrame(() => (list.current?.querySelector<HTMLElement>('[aria-current=true]') ?? list.current?.querySelector<HTMLElement>('button:not(:disabled)'))?.focus()); };
  const close = () => { setOpen(null); name.current?.focus(); };
  const keys = (e: KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); return; }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault(); e.stopPropagation();
    const items = [...(list.current?.querySelectorAll<HTMLElement>('button:not(:disabled)') ?? [])], i = items.indexOf(document.activeElement as HTMLElement);
    items[(i + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length]?.focus();
  };
  const choose = (r: SceneRow, byKey: boolean) => { channels.go(r.id); if (phone || byKey) { pressed.current = channels.read().presses; close(); } else setOpen('press'); };
  return <div ref={box} className={`scene-line${on ? ' staying' : ''}${phone ? ' phone' : ''}`} style={left === null ? undefined : { '--scene-left': `${left}px` } as CSSProperties} role="group" aria-label="Scenes">
    <div className="scene-row">
      <div className="scene-pill">
        {arrow(-1, back)}
        <button ref={name} type="button" className="scene-name" aria-expanded={!!open} aria-haspopup="true" aria-label={`${label}${count ? `, ${count}` : ''}: list of scenes`} onClick={toggle}>
          <span className="scene-label" key={label}>{label}</span>{count && <span className="scene-count">{count}</span>}
        </button>
        {arrow(1, next)}
      </div>
      {on && <button type="button" className={`scene-auto${ended ? ' ending' : ''}`} onClick={() => { channels.automatic(); setOpen(null); }} aria-label="Back to automatic">{!ended && <Again />}{phone ? 'Automatic' : 'Back to automatic'}{ended && ` in ${s.ended} s`}</button>}
    </div>
    {open && <div ref={list} className="scene-list" onKeyDown={keys} onPointerEnter={() => { over.current = true; }} onPointerLeave={() => { over.current = false; }}>
      <ul className={s.rows.length > SHOWS ? 'more' : undefined}>{s.rows.map((r, i) => <li key={r.id} className={r.idle && !s.rows[i - 1]?.idle && i > 0 ? 'scene-quiet' : undefined}>
        <button type="button" disabled={r.ended} aria-current={r.id === s.lit ? 'true' : undefined} onClick={(e) => choose(r, e.detail === 0)}>
          <span className="scene-text"><span className="scene-what">{r.name}</span><span className="scene-who">{r.ended ? 'Has ended' : r.detail}</span></span>{r.mine && <span className="scene-yours">Yours</span>}
        </button></li>)}</ul>
      {s.rows.length > SHOWS && <p className="scene-more">Scroll for the rest</p>}
    </div>}
    {word && <div className="viewer-follow-hint scene-hint" aria-hidden="true">{sceneMessage(s)}</div>}
    {hint && !word && <div className="viewer-follow-hint scene-hint" role="status">{phone ? 'Swipe sideways to choose a scene yourself' : <>Broadcast chooses what to show · press <kbd>←</kbd> <kbd>→</kbd> to choose a scene yourself</>}</div>}
    <span className="scene-told" role="status">{told}</span>
  </div>;
}
