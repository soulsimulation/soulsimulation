// A Soul pairing request on a world the new engine runs, shown on the world page itself (Gene, 24 Nov: "the approval card
// used to come up on the world page I was signed in to"). The old page's window approvals (window-approvals.ts) ask the
// world's own /v1/account/approvals, which on a moved world is the old launcher's and never holds the new client's
// request: `node eden.mjs pair <world>` asks the directory (/v1/pair/request). So on such a world the page asks the
// directory instead, every 2 s while it is visible and someone is signed in: `/v1/pair/waiting` lists this world's
// requests asked from the same network as this page in the last ten minutes (a new Soul, or one of the person's own).
// The card shows the request's code to compare with the code the person's own terminal shows (RFC 8628 §5.4, as the
// linked /pair card does); Approve is one click (#6304: no box to tick). Decline answers it (`/v1/pair/decline`): the
// agent's `start` ends at once, saying so; × and Escape only hide it in this tab, and its link still answers it.
// #11909: New Soul's text carries a mark of the signed-in person's page (join-api.ts `windowCode`), and the directory
// offers the request that brings it to that person alone (`yours`): its card comes up by itself. A request without one
// (an older client, an agent that starts by itself) is anybody's on this network as far as the directory knows, and only
// the code says whose. On a page whose person opened New Soul and waits, it comes up large, to compare the code; two or
// more come up together, each with its code. On any other page it is one small line (PairLines) that covers nothing, and
// its × closes it for good. Such a request has no Decline here: "Not mine" only closes it, so nobody ends another's.
// The card is over everything but blocks nothing: New Soul can always be pressed.
// #5006: the request of this world's creator's agent (`souls-god.mjs pair <world> --creator <grant>`) comes up the same
// way, for the world's owner alone: the directory lists it only to the account holding the grant, and this page only
// when the grant is its own world's.
import { useEffect, useRef, useState } from 'react';
import { userAuthHeaders } from '../auth-session.ts';
import { worldKey, worldPath } from '../world-path.ts';
import { requestFollowSoul, soulPresent } from '../follow-soul-request.ts';
import { closeApproval, closedApprovals, newSoulAwaited, newSoulCame, safeLocal, WINDOW_POLL_MS } from './window-approvals.ts';
import { countPairing } from '../visitor-counts.ts';
import { accountSoulsOf, v2Approved, v2WorldName } from '../v2-engine/owner-mailbox.ts';
import { v2Creator } from './god-api.ts';
import { approvePair, keepNewName, nameAgainLine, newSoulName } from './pair-name.ts';
import { alreadyLine, answeredLine, GOD_APPROVED, godHeading, refusedLine, type Answered } from '../pairing/words.ts';
import { worldTitle } from '../world-title.ts';

/** This page's world name, as its title says it (the launcher's config), for a creator's card (#6304 G1). */
const pageWorldName = () => worldTitle((typeof window === 'undefined' ? undefined : (window as unknown as { __simConfig?: { worldName?: unknown } }).__simConfig)?.worldName, worldKey);
import './approval-card.css';

/** `name`: the name a new Soul's agent asked for (`souls.mjs pair --name`), when it asked for one. */
export type WaitingPair = { code: string; device: string; label: string; soul: string | null; age: number; former: string | null; name?: string | null;
  /** #11909: known to be this person's own (an older directory does not say: then only the code tells). */
  yours?: boolean;
  /** Asked from the same network as this page. */
  near?: boolean;
  /** When it was asked, by this page's clock. */
  at?: number };
type Directory = { directory: string };

/** The request for `path` at the directory, signed in as the view-token exchange signs in: a provider session as the
 *  bearer, a local `dev:<name>` as the directory's test person (join-api.ts `directoryAccount`). */
async function directoryPost(place: Directory, path: string, body: Record<string, unknown>): Promise<Response | null> {
  const headers = await userAuthHeaders(); if (!headers.authorization) return null;
  const token = headers.authorization.replace(/^Bearer\s+/i, ''), dev = token.startsWith('dev:') ? token.slice(4) : null;
  return fetch(`${place.directory}${path}`, { method: 'POST', headers: { 'content-type': 'application/json', ...(dev ? {} : { authorization: `Bearer ${token}` }) },
    body: JSON.stringify(dev ? { ...body, test_person: dev } : body), cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer' });
}

const CODE = /^[B-DF-HJ-NP-TV-XZ]{4}-[B-DF-HJ-NP-TV-XZ]{4}$/;
/** The directory's list, only well-formed entries (every text in it is the agent's, shown as such). */
export function waitingOf(body: unknown): WaitingPair[] {
  const list = (body as { waiting?: unknown } | null)?.waiting;
  if (!Array.isArray(list)) return [];
  return list.filter((w): w is WaitingPair => !!w && typeof w === 'object' && typeof w.code === 'string' && CODE.test(w.code)
    && typeof w.device === 'string' && typeof w.label === 'string' && typeof w.age === 'number' && Number.isFinite(w.age)
    && (w.soul === null || typeof w.soul === 'string') && (w.former === null || w.former === undefined || typeof w.former === 'string')
    && (w.name === null || w.name === undefined || typeof w.name === 'string')
    && (w.yours === undefined || typeof w.yours === 'boolean') && (w.near === undefined || typeof w.near === 'boolean'));
}

/** A request of a world's creator's agent: its grant is a creator grant (directoryd `is_creator_grant`). */
export const isCreatorRequest = (w: WaitingPair) => !!w.soul && /^creator-[0-9a-f]{32}-\d+$/.test(w.soul);
/** The requests to show, newest first, without those closed here; a creator's only when its grant is this world's creator
 *  grant (`creator`, the signed-in owner's; null for anyone else). `mine`: the newest known to be this person's own (a
 *  creator's is), whose card comes up by itself. `asking`: those only the code tells whose they are. */
export function nextWaiting(list: readonly WaitingPair[], closed: ReadonlySet<string>, creator: string | null): { mine: WaitingPair | null; asking: WaitingPair[] } {
  const open = list.filter((w) => !closed.has(w.code) && (!isCreatorRequest(w) || (!!creator && w.soul === creator)));
  const own = (w: WaitingPair) => w.yours === true || isCreatorRequest(w);
  return { mine: open.find(own) ?? null, asking: open.filter((w) => !own(w)) };
}
/** The codes closed here: this tab's cards, and those said not to be this person's in any tab (#11909). */
const closedHere = () => new Set([...closedApprovals(), ...closedApprovals(safeLocal())]);

/** The codes the directory's list held at its last answer, and when (a card still asking reads it: approvedElsewhere). */
let lastWaiting: { codes: ReadonlySet<string>; at: number } | null = null;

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

type Shown = ReturnType<typeof nextWaiting>;
const NONE: Shown = { mine: null, asking: [] };
/** The waiting requests to show here, polled while `enabled` and the page is visible; `again` reads the closed ones anew. */
export function useV2WaitingPair(place: Directory | null, enabled: boolean, creator: string | null = null): Shown & { again(): void } {
  const [shown, setShown] = useState<Shown>(NONE);
  const again = () => setShown((prev) => nextWaiting([...(prev.mine ? [prev.mine] : []), ...prev.asking], closedHere(), creator));
  useEffect(() => {
    if (!place || !enabled) { setShown(NONE); return; }
    let live = true, timer: ReturnType<typeof setTimeout> | undefined, asking = false;
    const tick = async () => {
      clearTimeout(timer);
      if (!live || asking || document.hidden) return;
      asking = true;
      try {
        const r = await directoryPost(place, '/v1/pair/waiting', { world: v2WorldName() ?? worldKey });
        if (!live) return;
        if (r && r.status === 404) return;   // a directory without the list: stop asking
        // a poll the directory failed says nothing of the requests: what is shown stays until it answers
        if (!r || r.ok || r.status < 500) {
          const list = (r?.ok ? waitingOf(await r.json().catch(() => null)) : []).map((w) => ({ ...w, at: Date.now() - w.age * 1000 }));
          if (r?.ok) lastWaiting = { codes: new Set(list.map((w) => w.code)), at: Date.now() };
          const next = nextWaiting(list, closedHere(), creator), codes = (s: Shown) => [s.mine?.code, ...s.asking.map((w) => w.code)].join();
          setShown((prev) => (codes(prev) === codes(next) ? prev : next));
        }
      } catch { /* the directory is unreachable now: ask again */ } finally { asking = false; }
      if (live) timer = setTimeout(() => void tick(), WINDOW_POLL_MS);
    };
    const onVisible = () => { if (!document.hidden) void tick(); };
    document.addEventListener('visibilitychange', onVisible);
    void tick();
    return () => { live = false; clearTimeout(timer); document.removeEventListener('visibilitychange', onVisible); };
  }, [place?.directory, enabled, creator]); // eslint-disable-line react-hooks/exhaustive-deps
  return { ...shown, again };
}

const clip = (s: string, fallback: string) => s.trim().slice(0, 60) || fallback;
/** The agent as its client names itself ("Claude Code on this computer"); an older client's script name ("souls.mjs",
 *  "agent") reads as "An agent". The device's name is never shown: it is the computer's host name (first day, 25 Nov). */
export const agentWords = (label: string) => (/^(agent|[\w.-]+\.m?js)$/i.test(label.trim()) ? 'An agent' : clip(label, 'An agent'));
const ago = (s: number) => (s < 90 ? `${Math.max(0, Math.round(s))} s ago` : `${Math.round(s / 60)} min ago`);
/** #6304 G1: "5 minutes ago", as Gene's card says it (and the /pair page). */
const askedWords = (s: number) => { const n = s < 90 ? Math.max(0, Math.round(s)) : Math.round(s / 60); return `${n} ${s < 90 ? 'second' : 'minute'}${n === 1 ? '' : 's'} ago`; };

/** A Soul's page id from its grant (v2-engine/bridge.ts `soulIdOf`, not imported: that module is the viewer's). */
const soulIdOf = (grant: string) => `s_${grant.replace(/^soul-/, '').replace(/[^0-9a-z_-]/gi, '_')}`;
/** How long the card says the Soul is arriving before it says why it may take longer. */
export const ARRIVING_MS = 90_000;

/** The card, in the browser's top layer as the old page's approval card (ApprovalDialog.tsx) is. Approved, it says the
 *  Soul is arriving until its body is in this page's picture, then closes and the camera follows it (Gene, 25 Nov: the
 *  card was a dead end, and the 20-30 s before the Soul came showed nothing). A new Soul may be named here. */
export function V2PairDialog({ place, request, onDone, onHold }: { place: Directory; request: WaitingPair; onDone: () => void;
  /** Whether the person is answering, or has: the card then stays whatever else asks. */
  onHold?: (held: boolean) => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false), [said, setSaid] = useState<string | null>(null);
  // trial of 0.137: the Name field starts with the name the agent asked for
  const asked = request.soul || request.former ? '' : (request.name ?? '').trim().slice(0, 40);
  const [name, setName] = useState(asked), [soul, setSoul] = useState<string | null>(null), [late, setLate] = useState(false);
  const creator = isCreatorRequest(request), [built, setBuilt] = useState(false);
  // #11909: known to be this person's own, or only the code tells
  const own = creator || request.yours === true, chat = request.label === 'chat app';
  // #5914: answered already (on its link, or another tab): what the directory says it was, in place of a refusal
  const [over, setOver] = useState<string | null>(null);
  useEffect(() => {
    const node = ref.current;
    if (!node || typeof node.showModal !== 'function') return;
    // #11909: on top of the page, which stays usable around it (a popover blocks nothing). #7772: it stays on top and
    // clickable whatever opens after it: over a modal (God Mode, Explore) only another modal is, so while one is open the
    // card is one too, shown again above it, and it is a popover again when that one closes.
    const modal = () => [...document.querySelectorAll('dialog')].some((d) => d !== node && d.matches(':modal'));
    const hide = () => { if (node.open) node.close(); if (node.matches(':popover-open')) node.hidePopover(); };
    const raise = () => {
      try {
        hide();
        if (modal() || typeof node.showPopover !== 'function') { node.removeAttribute('popover'); node.showModal(); }
        else { node.setAttribute('popover', 'manual'); node.showPopover(); }
      } catch { /* left the document */ }
    };
    raise(); node.focus({ preventScroll: true });
    const raised = new MutationObserver((changes) => { if (changes.some((c) => c.target !== node && c.target instanceof HTMLDialogElement)) raise(); });
    raised.observe(document.body, { subtree: true, attributes: true, attributeFilter: ['open'] });
    return () => { raised.disconnect(); try { hide(); } catch { /* gone */ } };
  }, [request.code]);
  // #11909: one closed as not this person's stays closed in every tab; Escape puts it aside in this one
  const close = () => { closeApproval(request.code, own || soul ? undefined : safeLocal()); onDone(); };
  const aside = () => { closeApproval(request.code); onDone(); };
  const held = busy || !!soul || built;
  useEffect(() => { onHold?.(held); }, [held]); // eslint-disable-line react-hooks/exhaustive-deps
  // approved: wait for the Soul's body in this page's picture, then close and follow it
  useEffect(() => {
    if (!soul) return;
    if (!request.soul) newSoulCame();   // #11909: approved here, or on its link: this page waits for no other
    const started = Date.now();
    const t = setInterval(() => {
      if (soulPresent(soul)) { clearInterval(t); requestFollowSoul(soul, window, true); closeApproval(request.code); onDone(); }
      else if (Date.now() - started > ARRIVING_MS) setLate(true);
    }, 500);
    return () => clearInterval(t);
  }, [soul]); // eslint-disable-line react-hooks/exhaustive-deps
  // first run (#5764): approved on the agent's link (or another tab) while this card still asks. It takes the Soul that
  // approval made, so the wait above closes it and the camera follows that Soul as if Approve were pressed here; a
  // request declined or run out elsewhere closes the card after about 10 s.
  const answering = useRef(false);
  useEffect(() => {
    if (soul || built || creator) return;
    let live = true, before: ReadonlySet<string> | null = null, misses = 0;
    const opened = Date.now();
    const mine = async () => {
      const r = await directoryPost(place, '/v1/account/souls', {});
      const body = r?.ok ? await r.json().catch(() => null) : null;
      return body ? accountSoulsOf(body, v2WorldName() ?? worldKey, soulIdOf) : null;
    };
    void mine().then((l) => { if (live && l) before = new Set(l.map((s) => s.id)); }, () => {});
    const t = setInterval(() => {
      const seen = lastWaiting;
      if (!before || answering.current || !seen || seen.at <= opened || seen.codes.has(request.code)) return;
      void mine().then((l) => {
        if (!live || answering.current || !l) return;
        const id = approvedElsewhere(before, l);
        if (id) { clearInterval(t); setSoul(id); v2Approved(id); }
        else if (++misses >= 5) { clearInterval(t); close(); }
      }, () => {});
    }, WINDOW_POLL_MS);
    return () => { live = false; clearInterval(t); };
  }, [soul, built]); // eslint-disable-line react-hooks/exhaustive-deps
  // #6304: a creator's card whose request left the directory's list (answered on its link, replaced by a newer one, or
  // refused) says how it was answered, as the /pair page does, instead of staying up offering Approve
  useEffect(() => {
    if (!creator || built || over) return;
    let live = true;
    const opened = Date.now();
    const t = setInterval(() => {
      const seen = lastWaiting;
      if (answering.current || !seen || seen.at <= opened || seen.codes.has(request.code)) return;
      clearInterval(t);
      void directoryPost(place, '/v1/pair/show', { code: request.code }).then(async (r) => {
        const body = await r?.json().catch(() => null) as { answered?: Answered } | null | undefined;
        if (!live) return;
        if (r?.status === 410 && body?.answered) setOver(answeredLine(body.answered, { device: false }));
        else close();
      }, () => { if (live) close(); });
    }, WINDOW_POLL_MS);
    return () => { live = false; clearInterval(t); };
  }, [built, over]); // eslint-disable-line react-hooks/exhaustive-deps
  const approve = async () => {
    if (busy) return;
    answering.current = true;
    setBusy(true); setSaid(null);
    try {
      const post = (path: string, body: Record<string, unknown>) => directoryPost(place, path, body);
      // #10314: a new Soul's name goes with the approval; a refused one leaves the card open for another
      const { ok, status, body } = await approvePair(post, request, name);
      if (ok && body.approved === true && creator) setBuilt(true);   // no Soul to wait for: the agent builds
      else if (ok && body.approved === true && typeof body.soul === 'string') {
        countPairing('pair:' + request.code);
        setSoul(soulIdOf(body.soul));
        v2Approved(soulIdOf(body.soul));   // the navbar lists it as arriving at once; its card's box starts now
        void keepNewName(post, request, body.soul, name).then((line) => { if (line) setSaid(line); });
      } else if (alreadyLine(body.refused)) setOver(alreadyLine(body.refused));
      // #6304 A2: in plain words, with what fixes it; the device's name is never shown here (first day, 25 Nov)
      else setSaid(!status ? 'Sign in first.' : nameAgainLine(body.refused, newSoulName(request, name)) ?? refusedLine(body.refused ?? status));
    } catch { setSaid('The directory could not be reached. Try again.'); } finally { setBusy(false); answering.current = false; }
  };
  // first day (28 Nov): Decline tells the directory, so the agent's `start` ends now instead of waiting out its 90 s
  const decline = async () => {
    if (busy) return;
    answering.current = true;
    setBusy(true); setSaid(null);
    let declined = false, already: string | null = null;
    try {
      const r = await directoryPost(place, '/v1/pair/decline', { code: request.code });
      declined = r?.status === 200;
      if (r && !declined) already = alreadyLine((await r.json().catch(() => null) as { refused?: string } | null)?.refused);
    } catch { /* said below */ }
    setBusy(false);
    answering.current = false;
    if (declined) close(); else if (already) setOver(already); else setSaid('Could not decline. Try again.');
  };
  const fresh = !request.soul && !request.former;
  const what = request.soul ?'reconnect your Soul and control it' : request.former ? 'bring over your Soul from the old client and control it' : 'make a new Soul and control it';
  return <dialog ref={ref} className="ap-dialog" data-pair-dialog={request.code} aria-label="Approve your agent" tabIndex={-1}
    onCancel={(e) => { e.preventDefault(); aside(); }} onKeyDown={(e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); aside(); } }}>
    <div className="ap-card" data-pair-request={request.code} data-pair-scope={creator ? 'creator' : 'soul'} data-pair-state={over ? 'answered' : built ? 'approved' : soul ? 'arriving' : 'pending'}>
      <button type="button" className="ap-close" aria-label="Close" onClick={close}>×</button>
      {creator ? <div className="ap-head"><div className="ap-who"><b className="ap-name ap-name-whole" data-pair-heading="1">{godHeading(pageWorldName())}</b></div></div>
        : <div className="ap-head"><div className="ap-who">
        <span className="ap-kicker">{request.soul ? 'Connect your Soul' : 'New Soul'}</span>
        <b className="ap-name">{(soul || asked) && name.trim() ? clip(name, 'Your Soul') : agentWords(request.label)}</b>
      </div></div>}
      {over ? <>
        <p className="ap-line" role="status" data-pair-answered={request.code}>{over}</p>
        <div className="ap-actions"><button type="button" className="ap-btn ap-primary" onClick={close}>Close</button></div>
      </> : built ? <>
        <p className="ap-line" role="status" data-pair-approved="creator">{GOD_APPROVED}</p>
        <div className="ap-actions"><button type="button" className="ap-btn ap-primary" onClick={close}>Close</button></div>
      </> : creator ? <>
        {/* #6304 G1 (Gene, 6 Dec): Code, Device, Asked, then Approve this device and Decline, and nothing more */}
        <dl className="ap-rows">
          <dt>Code</dt><dd className="ap-code" data-pair-code={request.code}><b>{request.code}</b></dd>
          <dt>Device</dt><dd>{clip(request.device, 'a computer')}</dd>
          <dt>Asked</dt><dd>{askedWords(request.age)}</dd>
        </dl>
        <div className="ap-actions">
          <button type="button" className="ap-btn ap-primary" data-pair-approve={request.code} disabled={busy} onClick={() => void approve()}>Approve this device</button>
          <button type="button" className="ap-btn" data-pair-decline={request.code} disabled={busy} onClick={() => void decline()}>Decline</button>
        </div>
      </> : soul ? <>
        <p className="ap-line ap-wait" role="status" data-pair-arriving={soul}><span className="ap-spinner" aria-hidden="true" />Approved. Your Soul is arriving…</p>
        {late && <p className="ap-ask">It appears once its agent joins it to the world; that can take a little longer.</p>}
        <div className="ap-actions">
          <a className="ap-btn ap-primary" data-pair-open={soul} href={`${worldPath}/?follow=1#soul/${soul}`}>Go to your Soul</a>
          <button type="button" className="ap-btn" onClick={close}>Close</button>
        </div>
      </> : <>
        <p className="ap-state"><span className="ap-pairing"><i aria-hidden="true" />Pairing</span><span className="ap-dim">asked {ago(request.age)}</span></p>
        {own ? <p className="ap-ask ap-code" data-pair-code={request.code}>Code <b>{request.code}</b>: check it matches the one {chat ? 'your chat app' : 'your agent'} shows you.</p>
          : <p className="ap-ask ap-code" data-pair-code={request.code}>Does {chat ? 'your chat app' : 'your agent'} show you this code? <b>{request.code}</b></p>}
        <p className="ap-ask"><b>{agentWords(request.label)}</b>{request.near === false ? ', on another network than this page,' : ''} asks to {what}.</p>
        {own ? <p className="ap-warn">{fresh ? 'Approve only if you gave your agent the text from New Soul yourself. If you passed the text on, that person needs one from New Soul on their own page.'
          : 'Approve only if you started it yourself, just now.'}</p>
          : <p className="ap-warn">Compare the code. Somebody else on your network may be asking too: approve only if your own agent shows you this very code.</p>}
        {fresh && <label className="ap-ask">Name (optional) <input type="text" data-pair-name="1" maxLength={40} disabled={busy} value={name} onChange={(e) => setName(e.target.value)} placeholder="its agent can name it later" /></label>}
        <div className="ap-actions">
          <button type="button" className="ap-btn ap-primary" data-pair-approve={request.code} disabled={busy} onClick={() => void approve()}>Approve</button>
          {own ? <button type="button" className="ap-btn" data-pair-decline={request.code} disabled={busy} onClick={() => void decline()}>Decline</button>
            : <button type="button" className="ap-btn" data-pair-not-mine={request.code} disabled={busy} onClick={close}>Not mine</button>}
        </div>
      </>}
      {said && <p className="ap-line ap-bad" role="alert">{said}</p>}
    </div>
  </dialog>;
}

/** #11909: the requests only their code tells whose they are, each with its code. Small, at the page's corner, on a page
 *  whose person asked for nothing; `large`, where the card comes up, on one that waits for its agent. It covers nothing
 *  either way. */
export function PairLines({ asking, large, onOpen, onClose }: { asking: readonly WaitingPair[]; large: boolean; onOpen(w: WaitingPair): void; onClose(w: WaitingPair): void }) {
  return <section className={`ap-lines${large ? ' ap-lines-large' : ''}`} data-pair-lines={large ? 'large' : 'small'} aria-label="New Souls asking on your network">
    <p className="ap-lines-ask" role="status">{large ? 'Which of these codes does your agent show you? Compare the code: others on your network are asking too.'
      : asking.every((w) => w.soul || w.former) ? 'An agent on your network asks to connect a Soul. Is it yours?' : 'An agent on your network asks to make a new Soul. Is it yours?'}</p>
    <ul>{asking.slice(0, 4).map((w) => <li key={w.code} data-pair-line={w.code}>
      <span className="ap-lines-who">{clip(w.name ?? '', w.soul || w.former ? 'A Soul' : 'A new Soul')}</span>
      <span>Does your agent show you <b>{w.code}</b>?</span>
      <button type="button" className="ap-btn" data-pair-mine={w.code} onClick={() => onOpen(w)}>It is mine</button>
      <button type="button" className="ap-lines-close" data-pair-line-close={w.code} aria-label={`Not mine: close ${w.code}`} onClick={() => onClose(w)}>×</button>
    </li>)}</ul>
  </section>;
}

/** What the page shows of the waiting requests. A card: one that is this person's own, or, on a page whose person opened
 *  New Soul (`since`, or null) and waits, the only one asked since then. Two or more since then: their lines, large. Any
 *  other: small lines. */
export function pairView(shown: { mine: WaitingPair | null; asking: readonly WaitingPair[] }, since: number | null): { card: WaitingPair | null; lines: readonly WaitingPair[]; large: boolean } {
  if (shown.mine) return { card: shown.mine, lines: [], large: false };
  const expected = since === null ? [] : shown.asking.filter((w) => (w.at ?? 0) >= since - 2000);   // the ages are whole seconds
  if (expected.length === 1) return { card: expected[0], lines: [], large: true };
  return expected.length ? { card: null, lines: expected, large: true } : { card: null, lines: shown.asking, large: false };
}

/** The page's part: on a world the new engine runs, with someone signed in, the waiting requests; a card stays while it is
 *  answered (an approved request leaves the waiting list at once). */
export function V2PairApprovals({ place }: { place: Directory }) {
  // `chosen`: the person said this one is theirs; a card that came up by itself gives way to the lines when another asks
  const [active, setActive] = useState<{ request: WaitingPair; chosen: boolean } | null>(null), held = useRef(false);
  // the world's creator grant, when the signed-in person is its creator: its agent's request shows here too (#5006)
  const [creator, setCreator] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void v2Creator()?.then((c) => c.who()).then((w) => { if (live && w.creator) setCreator(w.grant); }).catch(() => {});
    return () => { live = false; };
  }, []);
  const { mine, asking, again } = useV2WaitingPair(place, true, creator);
  const { card, lines, large } = pairView({ mine, asking }, newSoulAwaited());
  useEffect(() => {
    if (!active) { if (card && !closedHere().has(card.code)) setActive({ request: card, chosen: false }); return; }
    if (held.current) return;
    // #6304 A3: a newer request for the same seat replaced the card shown: the old card goes, the newer one shows
    const next = replacedBy(active.request, mine, lastWaiting?.codes ?? null);
    if (next) { closeApproval(active.request.code); setActive({ request: next, chosen: false }); return; }
    // #11909: a card nobody chose, of a request only its code tells apart, gives way to the person's own, or to the lines
    // when another asks too. One that left the list was answered elsewhere: its card stays and takes its Soul (#5764).
    const own = active.request.yours === true || isCreatorRequest(active.request), asks = lastWaiting?.codes.has(active.request.code);
    if (!own && !active.chosen && asks && (mine || lines.length > 1)) setActive(mine ? { request: mine, chosen: false } : null);
  }, [mine, asking, active]); // eslint-disable-line react-hooks/exhaustive-deps
  if (active) return <V2PairDialog key={active.request.code} place={place} request={active.request} onHold={(h) => { held.current = h; }}
    onDone={() => { held.current = false; setActive(null); again(); }} />;
  return lines.length ? <PairLines asking={lines} large={large} onOpen={(w) => setActive({ request: w, chosen: true })}
    onClose={(w) => { closeApproval(w.code, safeLocal()); again(); }} /> : null;
}
