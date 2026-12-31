// Lane PUX (Gene 2026-10-20: "it would be nice if the approval request comes up in your existing window"): the signed-in
// page asks the world, every few seconds while it is visible, which Soul requests are waiting for this account (requests
// an agent addressed with this person's window code). GodPanel shows the newest one the person has not closed in this tab.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { local as safeLocal, session as safeSession } from '../start/browser-storage.ts';
import { worldKey } from '../start/world-path.ts';
import * as J from './join-api.ts';
import type { WaitingPair } from './V2PairDialog.tsx';

export const WINDOW_POLL_MS = 2000; // PAIR: worst case 2 s + one request, under the 3 s bar (was 4500: the modal took 0-4.5 s, walked 4.3 s)
const KEY = `sim.approvalsClosed:${worldKey}`;

/** The request to show: the newest waiting one this tab has not closed. Soul approvals and account requests (#2245) come
 *  together, newest first by `createdAt`; the server lists each newest first, and that order stands where times tie. */
export type WindowItem = { id: string; status: string; createdAt?: number };
export function pickWindowApproval(waiting: readonly WindowItem[], closed: ReadonlySet<string>): string | null {
  const newest = [...waiting].sort((a, b) => (b.createdAt ?? 0) - (a.createdAt ?? 0));
  return newest.find((a) => a.status === 'pending' && !closed.has(a.id))?.id ?? null;
}
export function closedApprovals(storage: Pick<Storage, 'getItem'> | null = safeSession()): Set<string> {
  try { const v = JSON.parse(storage?.getItem(KEY) ?? '[]'); return new Set(Array.isArray(v) ? v.filter((x) => typeof x === 'string') : []); } catch { return new Set(); }
}
export function closeApproval(id: string, storage: Pick<Storage, 'getItem' | 'setItem'> | null = safeSession()): Set<string> {
  const next = closedApprovals(storage); next.delete(id); next.add(id);
  try { storage?.setItem(KEY, JSON.stringify([...next].slice(-20))); } catch { /* private mode: this tab only */ }
  return next;
}
/** #11909: New Soul was opened in this tab, so its person expects an agent's request; kept over a reload, until a Soul
 *  came of it ([`newSoulCame`]) or for [`ASKED_MS`]. */
export const ASKED_MS = 60 * 60_000;
const askedKey = (world: string) => `sim.newSoulAsked:${world}`;
/** `world`: the home page names the world its New Soul is for; this tab's page of that world then waits. */
export function newSoulAsked(storage: Pick<Storage, 'getItem' | 'setItem'> | null = safeSession(), now = Date.now(), world: string = worldKey): void {
  if (newSoulAwaited(storage, now, world) !== null) return;   // opened again while still waiting: since the first time
  try { storage?.setItem(askedKey(world), String(now)); } catch { /* private mode: the small line only */ }
}
export function newSoulCame(storage: Pick<Storage, 'removeItem'> | null = safeSession()): void {
  try { storage?.removeItem(askedKey(worldKey)); } catch { /* as above */ }
}
/** Since when this tab's person waits for their agent's request, or null. */
export function newSoulAwaited(storage: Pick<Storage, 'getItem'> | null = safeSession(), now = Date.now(), world: string = worldKey): number | null {
  try { const at = Number(storage?.getItem(askedKey(world)) || NaN); return now - at >= 0 && now - at < ASKED_MS ? at : null; } catch { return null; }
}
/** #11909: a request closed here as not this person's stays closed in every tab of this browser (`safeLocal`). */
export { safeLocal, safeSession };

/** The Soul's picture only from this site or https (the server builds it; never a script URL). */
export const safePhoto = (url: string | null | undefined) => typeof url === 'string' && (/^https:\/\//.test(url) || /^\/(?!\/)/.test(url)) ? url : null;
/** Gene 2026-10-20c: after Approve the card says only that the Soul is being prepared, with a spinner, until its body is
 *  in the world; then the card closes and the camera follows the Soul. */
export function preparingLine(a: Pick<J.Approval, 'name' | 'mode'>): string {
  return a.mode === 'repair' ? `${a.name} is being reconnected by your agent. Please wait…` : `${a.name} is being prepared by your agent. Please wait…`;
}
/** One short line per refusal reason (the server's own message is written for the agent and runs long). */
const REFUSED: Record<string, string> = { 'arrival-unavailable': 'No clear ground at the arrival point. Nothing was created.' };
/** What the card says under the name, per status (short on purpose: Gene, "avoid verbosity"). `creating` is the spinner
 *  line and `ready` closes the card, so neither has a line here. */
export function approvalLine(a: J.Approval | null, refusedHere: boolean): string | null {
  if (!a) return null;
  switch (a.status) {
    case 'cancelled': return refusedHere ? 'Refused' : 'Withdrawn by the agent';
    case 'expired': return 'Timed out';
    case 'refused': return REFUSED[a.reason?.code ?? ''] ?? 'The body could not be made. Nothing was created.';
    default: return null;
  }
}

/** #2258: an account request stays open until it is answered. What its card says once it has ended elsewhere (a card that
 *  approved or refused it closes instead). */
export function requestLine(q: Pick<J.AccountRequest, 'status' | 'ended'> | null): string | null {
  if (!q) return null;
  if (q.status === 'expired') return 'Timed out';   // only an older world's request
  if (q.status !== 'cancelled') return null;
  return q.ended === 'refused' ? 'Refused' : q.ended === 'replaced' ? 'Replaced by a newer request from the same agent' : 'Withdrawn by the agent';
}
export const STALE_REQUEST_MS = 24 * 60 * 60_000;
/** A request open for more than a day says so above its buttons: the matching code is what guards a late approve. */
export function staleRequestNote(q: Pick<J.AccountRequest, 'status' | 'createdAt' | 'confirm'>, now = Date.now()): string | null {
  if (q.status !== 'pending' || !(now - q.createdAt > STALE_REQUEST_MS)) return null;
  return `This request is more than a day old. Answer it only if your agent is still asking and shows ${q.confirm}.`;
}

/** Requests waiting for the signed-in account; polls only while `enabled` and the tab is visible; stops for good when the
 *  world has no such list (an older server). With `requests` (#2245, the new worlds' god panel) the account requests
 *  (login, retire) come too. */
export function useWindowApprovals(enabled: boolean, requests = false): (J.Approval | J.AccountRequest)[] {
  const [waiting, setWaiting] = useState<(J.Approval | J.AccountRequest)[]>([]);
  useEffect(() => {
    if (!enabled) { setWaiting([]); return; }
    let live = true, timer: ReturnType<typeof setTimeout> | undefined, stopped = false, asking = false;
    const tick = async () => {
      clearTimeout(timer);
      if (!live || stopped || asking) return;
      if (typeof document !== 'undefined' && document.hidden) return;   // resumes on visibilitychange
      asking = true;
      const answer = await J.waitingApprovals().finally(() => { asking = false; });
      if (!live) return;
      if (answer === null) { stopped = true; setWaiting([]); return; }
      const list = requests ? [...answer.approvals, ...answer.requests] : answer.approvals;
      setWaiting((prev) => (prev.length === list.length && prev.every((a, i) => a.id === list[i]!.id && a.status === list[i]!.status) ? prev : list));
      timer = setTimeout(() => void tick(), WINDOW_POLL_MS);
    };
    const onVisible = () => { if (!document.hidden) void tick(); };
    document.addEventListener('visibilitychange', onVisible);
    void tick();
    return () => { live = false; clearTimeout(timer); document.removeEventListener('visibilitychange', onVisible); };
  }, [enabled, requests]);
  return waiting;
}

/** The codes closed here: this tab's cards, and those said not to be this person's in any tab (#11909). */
export const closedHere = () => new Set([...closedApprovals(), ...closedApprovals(safeLocal())]);

/** #7772, #11909: what this world's waiting list has told the page (V2PairDialog.tsx says it, GodPanel.tsx reads it before
 *  God Mode opens by itself). `known`: it has answered. `waited`: a request waited here at some time of this visit. `line`:
 *  one is a line on the page now, which a modal would lie over. */
let here = { known: false, waited: false, line: false };
const readers = new Set<() => void>();
const tell = (said: Partial<typeof here>) => {
  const next = { ...here, ...said };
  if (next.known === here.known && next.waited === here.waited && next.line === here.line) return;
  here = next; for (const f of [...readers]) f();
};
/** The list answered: the codes waiting now. */
export function listSaid(codes: Iterable<string>): void { const closed = closedHere(); tell({ known: true, waited: here.waited || [...codes].some((c) => !closed.has(c)) }); }
/** Whether a request is a line on the page now; the answer ends it. */
export function lineHere(line: boolean): () => void { tell({ line }); return () => tell({ line: false }); }
export const useRequestsHere = () => useSyncExternalStore((f) => { readers.add(f); return () => { readers.delete(f); }; }, () => here, () => here);

/** First run (#5764): a card still asking whose request has left the waiting list was answered somewhere else, most
 *  often on the agent's pairing link. The Soul it made is the one Soul of the person's on this world (`now`) that was
 *  not theirs when the card opened (`before`); null while there is not exactly one. */
export function approvedElsewhere(before: ReadonlySet<string> | null, now: readonly { id: string }[]): string | null {
  if (!before) return null;
  const fresh = now.filter((s) => !before.has(s.id));
  return fresh.length === 1 ? fresh[0].id : null;
}

/** #6304 A3: the card shown (`active`) was replaced: it left the directory's list (`listed`, its last answer) and a
 *  newer request for the same seat (the same grant) is waiting (`next`). That one is shown in its place; the old card
 *  goes. A new Soul's request has no grant to match, and keeps its own card. */
export function replacedBy(active: WaitingPair | null, next: WaitingPair | null, listed: ReadonlySet<string> | null): WaitingPair | null {
  return active && next && listed && next.code !== active.code && !listed.has(active.code) && !!active.soul && next.soul === active.soul ? next : null;
}
