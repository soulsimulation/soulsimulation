import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent, type PointerEvent, type RefObject } from 'react';
import type { WorldViewerHandle, WorldViewerState } from '../world/WorldViewer.ts';
import { momentAgo, momentClock, momentDay, zoneName } from '../world/moment-clock.ts';
import { barsOf, comeTo, marksOf, pressed, rangesFor, spanAt, stepped, upToNow, type Range, type Span } from './time-line.ts';
import { HistoryActivity, SLOT_US, type Busy } from '../v2-engine/history-activity.ts';
import { DAY_US } from '../v2-engine/history-keys.ts';
import { playSpeed, setPlaySpeed, v2History, v2HistoryBase } from '../v2-engine/history.ts';
import { TICK_US } from '../v2-engine/takes.ts';
import { momentLink } from '../v2-engine/moment-link.ts';
import { NOT_YET_SAID, awaitedMoment } from '../v2-engine/not-yet.ts';
import { ruleLine, subscribeWeatherRule, weatherRule } from '../v2-engine/weather-rule.ts';
import { MomentLinkButton } from '../places/MomentLinkButton.tsx';

const MIN = 60_000_000;
/** Steps pressed quickly add up and are read as one, this long after the last, ms. */
const STEPS_MS = 250;
/** A moment the handle rests on, or steps have come to, this long is read ahead, ms: a minute is about 1.8 MB, and a slow
 *  finger rests often. */
const REST_MS = 150;
const Icon = ({ d }: { d: string }) => <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d={d} fill="currentColor" /></svg>;
const PLAY = 'M4 2.5v11l9-5.5z', PAUSE = 'M4 2.5h3v11H4zM9 2.5h3v11H9z', LAST = 'M3 3h2v10H3zM13 3v10L6 8z', NEXT = 'M11 3h2v10h-2zM3 3v10l7-5z';

/** #10682: every time control, opened from the time pill. One clock: the moment shown, or the one the viewer has chosen
 *  while it is read. The timeline shows when something happened (history-activity.ts) over a span that ends now, or that
 *  lies around the moment (time-line.ts). Everything keeps its place, live or not. */
export function TimePanel({ handle, state, zone, dt, worldClock, was, nowUs, style, panel }: {
  handle: WorldViewerHandle | null; state: WorldViewerState | null; zone: string | null; dt: number;
  /** The old engine's clock ("Sat · 6:12 am"): a world without a history of its own has it, and no timeline. */
  worldClock?: string; was: string;
  /** The world's time now, µs. */
  nowUs: () => number; style: CSSProperties; panel: RefObject<HTMLDivElement | null>;
}) {
  const history = v2History(), shownTick = state?.shownTick ?? null, recorded = state?.presentation === 'history', loading = !!state?.loading;
  const now = nowUs(), shown = shownTick === null ? null : history ? shownTick * TICK_US : null;
  // the moment chosen and not yet on screen: the clock and the handle say it at once, and hold it while it is read
  const [wanted, setWanted] = useState<number | null>(null), [drag, setDrag] = useState<{ at: number | null } | null>(null), [hover, setHover] = useState<number | null>(null);
  const [note, setNote] = useState(''), [speed, setSpeed] = useState(playSpeed), [looking, setLooking] = useState(false);
  const [first, setFirst] = useState<number | null>(null), [range, setRange] = useState<Range>('hours');
  const [busy, setBusy] = useState<{ range: Range; from: number; to: number; slot: number; rows: Busy[] } | null>(null);
  const latest = useRef({ state, wanted }); latest.current = { state, wanted };
  const asked = useRef(0), timer = useRef<ReturnType<typeof setTimeout> | null>(null), track = useRef<HTMLDivElement>(null), activity = useRef<HistoryActivity | null>(null), held = useRef<Span | null>(null);
  if (!activity.current && history) activity.current = new HistoryActivity(v2HistoryBase()!);
  useEffect(() => () => { asked.current++; if (timer.current) { clearTimeout(timer.current); const at = latest.current.wanted; if (at !== null) void handle?.seek(Math.round(at / TICK_US)); } }, []);

  // the minute of the moment pointed at is on its way before the handle is let go
  const rest = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const foresee = (at: number | null) => { clearTimeout(rest.current); if (at !== null) rest.current = setTimeout(() => void history?.foresee(at, nowUs()).catch(() => {}), REST_MS); };
  useEffect(() => () => clearTimeout(rest.current), []);
  const choose = useCallback((at: number | null, wait = 0) => {
    if (timer.current) clearTimeout(timer.current); timer.current = null;
    const mine = ++asked.current; setNote('');
    if (at === null) { setWanted(null); handle?.live(); return; }
    setWanted(at); latest.current.wanted = at;
    const go = async () => {
      timer.current = null;
      const before = latest.current.state?.shownTick ?? null, t0 = performance.now(), slack = () => 5 / 0.05 + (performance.now() - t0) / 50 * playSpeed(), tick = Math.round(at / TICK_US);
      await handle?.seek(tick);
      // the page's own state follows the seek by a frame or two
      const come = () => comeTo(tick, latest.current.state?.shownTick ?? null, before, !!latest.current.state?.loading, slack());
      for (let i = 0; i < 20 && mine === asked.current && !come(); i++) await new Promise((ok) => setTimeout(ok, 50));
      if (mine !== asked.current) return;
      if (!come()) { // #12168: one that is not there yet comes by itself, or turns out not to be there
        const coming = awaitedMoment(), gone = 'That moment could not be loaded. Try another one.';
        setNote(coming ? NOT_YET_SAID : gone);
        void coming?.then((shown) => { if (mine === asked.current) setNote(shown === false ? gone : ''); });
      }
      setWanted(null);
    };
    if (wait) timer.current = setTimeout(() => void go(), wait); else void go();
  }, [handle]);

  useEffect(() => {
    if (!history || shownTick === null) return;
    // #3358: what Back 1 min and From the start would read is read ahead
    void history.prepare(shownTick - MIN / TICK_US, Math.round(nowUs() / TICK_US)).catch(() => {});
    void history.first(nowUs()).then((us) => { if (us === null) return; setFirst(us);
      void activity.current?.step(-1, nowUs(), us, nowUs()).catch(() => {}); // what the first press of Scene reads
      return history.prepare(Math.floor(us / TICK_US), Math.round(nowUs() / TICK_US)); }).catch(() => {});
  }, [history]);

  const at = drag ? drag.at ?? now : wanted ?? shown ?? now, live = drag ? drag.at === null : wanted === null && !recorded;
  const start = Math.min(first ?? now - 3 * 60 * MIN, now - MIN), span = drag && held.current ? held.current : spanAt(range, at, start, now, held.current);
  held.current = span;
  // the bars: ten minutes a slot, or a day each once the whole life is longer than the week
  const whole = span.to - span.from > 8 * DAY_US, page = `${range}:${Math.floor(span.from / (whole ? DAY_US : SLOT_US))}:${Math.floor(span.to / SLOT_US)}`;
  useEffect(() => {
    const a = activity.current; if (!a || first === null) return;
    let gone = false; const { from, to } = span;
    void (whole ? a.days(from, now) : a.slots(from, to, now)).then((rows) => { if (!gone) setBusy({ range, from, to, slot: whole ? DAY_US : SLOT_US, rows }); }).catch(() => {});
    return () => { gone = true; };
  }, [page, first]);

  const X = (t: number) => (t - span.from) / (span.to - span.from) * 100;
  const fraction = (e: PointerEvent) => { const r = track.current!.getBoundingClientRect(); return (e.clientX - r.left) / Math.max(1, r.width); };
  const down = (e: PointerEvent<HTMLDivElement>) => { if (e.button) return; e.preventDefault(); e.currentTarget.focus({ preventScroll: true }); e.currentTarget.setPointerCapture(e.pointerId); const p = pressed(fraction(e), span, now); setDrag({ at: p }); foresee(p); };
  const move = (e: PointerEvent<HTMLDivElement>) => { const p = pressed(fraction(e), span, now); if (drag) { setDrag({ at: p }); if (p !== drag.at) foresee(p); } if (e.pointerType === 'mouse') setHover(p ?? now); };
  const up = (e: PointerEvent<HTMLDivElement>) => { if (!drag) return; setDrag(null); clearTimeout(rest.current); choose(pressed(fraction(e), span, now)); };
  const step = (by: number) => {
    if (shownTick === null) return;
    if (!history) { void handle?.seek(Math.max(0, shownTick + by / MIN * 60 / dt)); return; }
    if (by > 0 && live) return;
    const to = stepped(latest.current.wanted ?? at, by, start, nowUs());
    foresee(to); choose(to, STEPS_MS);
  };
  const scene = async (way: -1 | 1) => {
    const a = activity.current; if (!a || looking) return;
    setLooking(true); setNote('');
    try {
      const to = await a.step(way, latest.current.wanted ?? at, start, nowUs());
      if (to !== null) choose(to); else if (way > 0) choose(null); else setNote('Nothing happened before this.');
    } catch { setNote('The history could not be read. Try again.'); } finally { setLooking(false); }
  };
  const keys = (e: KeyboardEvent) => {
    const by = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -10, PageUp: 10 }[e.key];
    if (by !== undefined) step(by * (e.shiftKey ? 10 : 1) * MIN); else if (e.key === 'Home') choose(start); else if (e.key === 'End') choose(null); else return;
    e.preventDefault(); e.stopPropagation(); // not the camera's
  };
  // Pause from live holds the moment shown: a seek to it (the recording plays from there), then paused
  const pause = async () => { if (shownTick == null || !handle) return; if (!recorded) await handle.seek(shownTick); handle.setPlaying(false); };
  const playing = !recorded || state?.playback === 'playing', off = !handle || shownTick === null, clock = history ? momentClock(at / 1000, zone) : worldClock?.split(' · ').slice(-1)[0] ?? '';
  const day = history ? momentDay(at / 1000, zone) : worldClock?.includes(' · ') ? worldClock.split(' · ')[0] : '', ago = live || !history ? '' : momentAgo(at / 1000, now / 1000);
  const rule = ruleLine(useSyncExternalStore(subscribeWeatherRule, weatherRule, weatherRule), live ? null : at);
  const marks = marksOf(span, zone), end = upToNow(span, now), say = (t: number) => (marks.days ? momentDay(t / 1000, zone).replace(/^[^,]*, /, '') : momentClock(t / 1000, zone, undefined, false));
  const bars = busy && busy.range === range && busy.slot === (whole ? DAY_US : SLOT_US) ? barsOf(busy.rows, span, busy.slot) : [];
  return <div ref={panel} className="time-panel" role="dialog" aria-label="Time" data-time-panel={live ? 'live' : 'recorded'} style={style}>
    <div className="time-panel-head">
      <span className="time-panel-clock" data-moment-clock={shownTick ?? ''}>{clock || '—'}{history && ' '}{history && <small>{zoneName(at / 1000, zone)}</small>}</span>
      {live ? <span className="time-panel-tag">Live</span> : <button type="button" className="time-panel-live" onClick={() => choose(null)}>Return to live</button>}
    </div>
    <span className="time-panel-day" role="status">{note || [day, ago, looking ? 'finding it…' : loading || wanted !== null ? 'loading…' : was && `shown ${was}`].filter(Boolean).join(' · ')}</span>
    {rule && <span className="time-panel-day" data-weather-rule="">{rule}</span>}
    {history && <>
      <div ref={track} className="time-line" role="slider" tabIndex={0} aria-label="When: the world's past up to now" aria-valuemin={Math.round(span.from / 1e6)} aria-valuemax={Math.round(span.to / 1e6)} aria-valuenow={Math.round(Math.max(span.from, Math.min(span.to, at)) / 1e6)} aria-valuetext={live ? 'Live' : `${clock}, ${day}`}
        onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={() => { setDrag(null); foresee(null); }} onPointerLeave={() => setHover(null)} onKeyDown={keys}>
        {bars.map((b) => <i key={b.from} className="time-line-bar" style={{ left: `${X(b.from)}%`, width: `calc(${X(b.to) - X(b.from)}% - 1px)`, height: `${Math.max(6, b.h * 78)}%` }} />)}
        {hover !== null && !drag && <span className="time-line-hover" data-side={X(hover) > 60 ? 'left' : 'right'} style={{ left: `${X(hover)}%` }}><b>{hover >= now - MIN / 6 ? 'Live' : `${marks.days || span.to - span.from > DAY_US ? `${momentDay(hover / 1000, zone)}, ` : ''}${momentClock(hover / 1000, zone, undefined, false)}`}</b></span>}
        <span className="time-line-at" data-loading={!live && (loading || wanted !== null) || undefined} style={{ left: `${live ? 100 : Math.max(0, Math.min(100, X(at)))}%` }} />
      </div>
      <div className="time-line-marks" aria-hidden="true">{marks.at.filter((t) => X(t) > 7 && X(t) < (end ? 84 : 93)).map((t) => <span key={t} style={{ left: `${X(t)}%` }}>{say(t)}</span>)}{end && <span className="time-line-now">Now</span>}</div>
      <div className="time-panel-row time-panel-ranges" role="group" aria-label="How much time is shown">{rangesFor(start, now).map((r) => <button key={r.id} type="button" aria-pressed={range === r.id} onClick={() => { held.current = null; setRange(r.id); }}>{r.name}</button>)}</div>
    </>}
    <div className="time-panel-row time-panel-play" role="group" aria-label="Playback">
      {history && <button type="button" disabled={off} aria-label="Last scene" title="Go to the last time something happened" onClick={() => void scene(-1)}><Icon d={LAST} />Scene</button>}
      <button type="button" disabled={off} aria-label="Back 1 min" title="Back 1 minute" onClick={() => step(-MIN)}>−1 min</button>
      <button type="button" disabled={off || (loading && !recorded)} aria-label={playing ? 'Pause' : 'Play'} title={playing ? 'Pause' : 'Play'} onClick={() => (playing ? void pause() : handle?.setPlaying(true))}><Icon d={playing ? PAUSE : PLAY} /></button>
      <button type="button" disabled={off || live} aria-label="Forward 1 min" title="Forward 1 minute" onClick={() => step(MIN)}>+1 min</button>
      {history && <button type="button" disabled={off || live} aria-label="Next scene" title="Go to the next time something happened" onClick={() => void scene(1)}>Scene<Icon d={NEXT} /></button>}
    </div>
    {history && <div className="time-panel-row" role="group" aria-label="Moments">
      <button type="button" disabled={live} title="Playback speed" aria-label={`Speed ×${speed}: play faster`} onClick={() => { const x = speed >= 8 ? 1 : speed * 2; setPlaySpeed(x); setSpeed(x); }}>×{speed}</button>
      <button type="button" disabled={off || first === null} title="Play this world from the first moment it ran" onClick={() => first !== null && choose(first)}>From the start</button>
      <MomentLinkButton link={shownTick == null ? null : () => momentLink(location.href, Math.round((latest.current.wanted ?? shownTick * TICK_US) / TICK_US))} />
    </div>}
  </div>;
}
