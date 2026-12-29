// G5 (Gene 2026-10-20b): prayers are like notifications. Above the God Mode log, the prayers still waiting for an answer,
// each with Answer; nothing at all when none are waiting. The same calls the god's agent makes (`prayers`, `answer`).
// #5006 row 15: on a world the new engine runs they come from the creator's own socket (`source`, V2Creator's
// `prayers` and `answerPrayer`), the directory's list for this creator's worlds only, as `souls-god prayers` reads it.
// #9895: a page at a time from the newest, with how many wait in all; one can be put aside without an answer; and a
// list that could not be read says so.
import { useCallback, useEffect, useRef, useState } from 'react';
import * as V from './governance-api.ts';
import { ago } from './GodModal.tsx';
import type { V2Prayer, V2Prayers } from '../v2-engine/creator-socket.ts';

/** Where the panel's prayers come from on a world the new engine runs: a page of the waiting ones (from a place an
 *  earlier page gave), an answer to one, and one put aside or back. */
export type PrayerSource = {
  waiting: (after: string | null) => Promise<V2Prayers>;
  answer: (id: string, text: string) => Promise<unknown>;
  setAside: (id: string, aside: boolean) => Promise<unknown>;
  nameOf?: (grant: string) => string | null;
};
/** What the panel shows: `total` is null where the world does not say how many wait. */
type Page = { prayers: V.Prayer[]; total: number | null; more: string | null };
/** The most rows a directory that does not say how many wait gives: at that many there may be more. */
const FULL = 100;
/** How long "Put aside", with its Undo, stays. */
const UNDO_MS = 60_000;

/** A Soul's page id from its grant (v2-engine/bridge.ts `soulIdOf`, not imported: that module is the viewer's). */
export const soulIdOf = (grant: string) => `s_${grant.replace(/^soul-/, '').replace(/[^0-9a-z_-]/gi, '_')}`;

/** The directory's prayer as the panel shows one: the Soul's name where the page knows it, its time in ms. */
export const shownPrayer = (p: V2Prayer, nameOf?: (grant: string) => string | null): V.Prayer =>
  ({ id: p.id, soul_name: nameOf?.(p.soul) || 'A Soul', text: p.text, at: p.at * 1000, answer: p.answer, answered_at: p.answered_at === null ? null : p.answered_at * 1000 });

/** "3 prayers", or "100 or more prayers" from a world that does not say how many wait. */
export const howMany = (shown: number, total: number | null) => {
  const n = total ?? shown;
  return n === 1 ? '1 prayer' : `${n}${total === null && shown >= FULL ? ' or more' : ''} prayers`;
};

export function PrayersWaiting({ source }: { source?: PrayerSource } = {}) {
  const [page, setPage] = useState<Page | null>(null), [unread, setUnread] = useState('');
  const [place, setPlace] = useState<string | null>(null); // where the page shown starts: null, the newest
  const [answering, setAnswering] = useState<string | null>(null);
  const [text, setText] = useState(''), [busy, setBusy] = useState(false);
  const [error, setError] = useState<{ id: string; text: string } | null>(null); // what a press on one prayer came to, said at that prayer
  const [aside, setAside] = useState<{ prayer: V.Prayer; at: number } | null>(null); // the last one put aside, to take back where it was
  const top = useRef<HTMLElement>(null);
  const fresh = useRef(false); // a press failed since the last good read: its words stay for that read, and go at the next
  const read = useRef(0); // only the latest read counts: one asked before an answer or another page may come late
  const asked = useRef(0); // the read not answered yet, 0 for none: the clock asks no second one, which would drop the first's failure
  const load = useCallback(async () => {
    const mine = asked.current = ++read.current;
    try {
      const p = source ? await source.waiting(place) : null;
      const next: Page = p ? { prayers: p.prayers.map((x) => shownPrayer(x, source!.nameOf)), total: p.waiting, more: p.more }
        : { prayers: (await V.prayers()).filter((x) => x.answer === null), total: null, more: null };
      if (mine !== read.current) return;
      setPage(next); setUnread('');
      if (fresh.current) fresh.current = false; else setError(null);
    } catch (e) { if (mine === read.current) setUnread((e as Error).message || 'The world did not answer.'); }
    finally { if (asked.current === mine) asked.current = 0; }
  }, [source, place]);
  useEffect(() => { void load(); const t = setInterval(() => { if (!asked.current) void load(); }, 10_000); return () => { read.current++; clearInterval(t); }; }, [load]);
  useEffect(() => { if (!aside) return; const t = setTimeout(() => setAside(null), UNDO_MS); return () => clearTimeout(t); }, [aside]);
  const waiting = page?.prayers ?? [];
  if (!waiting.length && !unread && !place && !aside && !error) return null;
  /** One press on a prayer: what it does, then the list again. */
  const press = async (id: string, what: () => Promise<unknown>, failed: string) => {
    if (busy) return;
    setBusy(true); setError(null);
    try { await what(); await load(); }
    catch (e) { setError({ id, text: (e as Error).message || failed }); fresh.current = true; }
    finally { setBusy(false); }
  };
  const send = (p: V.Prayer) => text.trim() && press(p.id, async () => {
    await (source ? source.answer(p.id, text.trim()) : V.answer(p.id, text.trim()));
    setAnswering(null); setText(''); setAside(null);
  }, 'The answer did not reach the world. Try again.');
  const putAside = (p: V.Prayer, to: boolean) => press(p.id, async () => {
    await source!.setAside(p.id, to);
    setAside(to ? { prayer: p, at: waiting.indexOf(p) } : null);
  }, 'That did not reach the world. Try again.');
  const go = (to: string | null) => { setPlace(to); setAnswering(null); setText(''); setError(null); setAside(null); top.current?.scrollIntoView?.({ block: 'start' }); };
  const mayPutAside = !!source && page !== null && page.total !== null;
  const said = (id: string) => error?.id === id && <p className="gm-error" role="alert">{error.text}</p>;
  const undo = aside && <li key="put-aside" data-put-aside-note="1">
    <p className="gm-pray-meta" role="status">Put aside without an answer. {aside.prayer.soul_name} gets no message. <button type="button" className="gm-textbtn" data-put-back={aside.prayer.id} disabled={busy} onClick={() => void putAside(aside.prayer, false)}>Undo</button></p>
    {said(aside.prayer.id)}
  </li>;
  const rows = waiting.map((p) => <li key={p.id} data-prayer={p.id}>
    <p className="gm-pray-text"><b>{p.soul_name}</b> {p.text}</p>
    {answering === p.id
      ? <form className="gm-answer" onSubmit={(e) => { e.preventDefault(); void send(p); }}>
        <input autoFocus value={text} maxLength={2000} placeholder={`Your answer to ${p.soul_name}`} aria-label={`Your answer to ${p.soul_name}`} data-answer-text={p.id} onChange={(e) => setText(e.target.value)} />
        <button type="submit" className="gm-small gm-small-primary" disabled={!text.trim() || busy} data-answer-send={p.id}>{busy ? 'Sending…' : 'Answer'}</button>
        <button type="button" className="gm-textbtn" onClick={() => { setAnswering(null); setText(''); }}>Cancel</button>
      </form>
      : <div className="gm-pray-meta"><span>{ago(p.at)}</span>
        <button type="button" className="gm-textbtn" data-answer={p.id} onClick={() => { setAnswering(p.id); setText(''); setError(null); }}>Answer</button>
        {mayPutAside && <button type="button" className="gm-textbtn" data-put-aside={p.id} disabled={busy} aria-label={`Put the prayer from ${p.soul_name} aside`} onClick={() => void putAside(p, true)}>Put aside</button>}
      </div>}
    {said(p.id)}
  </li>);
  if (undo) rows.splice(aside.at, 0, undo);
  const elsewhere = error && error.id !== aside?.prayer.id && !waiting.some((p) => p.id === error.id); // its prayer is no longer shown
  return <section ref={top} className="gm-prayers" data-prayers={page?.total ?? waiting.length} aria-label="Prayers waiting for an answer">
    <h3 className="gm-h">{page ? `${howMany(waiting.length, page.total)} waiting` : 'Prayers'}</h3>
    {unread && <p className="gm-error" role="alert" data-prayers-unread="1">{page ? 'The prayers could not be read again, so this list may be out of date.' : 'The prayers could not be read, so some may be waiting.'} {unread.replace(/ Try again\.$/, '')} The page keeps trying.</p>}
    {elsewhere && <p className="gm-error" role="alert">{error.text}</p>}
    {rows.length > 0 && <ul>{rows}</ul>}
    {(page?.more || place) && <p className="gm-pray-meta">
      {place && <button type="button" className="gm-textbtn" data-prayers-newest="1" onClick={() => go(null)}>Newest prayers</button>}
      {page?.more && <button type="button" className="gm-textbtn" data-prayers-more="1" onClick={() => go(page.more)}>More prayers</button>}
    </p>}
  </section>;
}
