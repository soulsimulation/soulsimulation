// Stage 4 (#4178): the old owner box on a world the new engine runs. The old box reads and writes
// `/v1/edge/owner/:id/inbox`, which no v2 service serves; on a v2 world its words travel the gateway mailbox instead
// (R13/W10: the directory's `/v1/mailbox/*`, reached from a page only through the gateway's view socket). The
// box's text frames, the view-token exchange and the box-only socket are read here. This file turns the box's messages into the old box's `AgentInbox`, so the old card draws them
// unchanged. Nothing here makes a Soul act, and the token stays in memory only.
import { useEffect, useState } from 'react';
import type { AgentInbox } from '../souls/AgentMessageBox.tsx';
import { session as pageSession, useSession } from '../account/auth-session.ts';
import { v2Stream } from './use-v2-souls.ts';
import { edited } from './early-edit.ts';
import { BASE } from '../start/base-path.ts';
import { worldKeyFrom } from '../start/snapshot-prefetch.ts';
import { local as localStore, session as tabStore } from '../start/browser-storage.ts';
import { notifyAccountChanged, watchAccountChanges } from '../account/account-refresh.ts';
import { loadAlone } from '../start/quietly.ts';
export { OWNED_CHANGED_EVENT } from '../account/account-refresh.ts';

/** One message, as the box keeps it. */
export type BoxMessage = {
  words: string;
  id: string | null;
  state: 'sending' | 'waiting' | 'thinking' | 'doing' | 'done' | 'failed' | 'refused';
  act: { verb: string; phase: string; outcome: string | null } | null;
  outcome: string | null;
  reply?: string | null;
  notes?: string[];
  /** When the agent's client said the agent read it (first-day 27 Nov), by this page's clock. */
  readAt?: number;
  /** #2753: when it ends by itself, by this page's clock: it was given to a client that lets one go after 15 minutes. */
  endsAt?: number;
  /** #9885: the connection broke while it was open. The gateway tells a read, a note or an answer only to the
   *  connections open then, so what came of it is not known until the gateway speaks of it again; one that keeps the
   *  last state of the messages says it as the page signs in, then `{"kept": [ids]}`: nothing more was missed. */
  missed?: true;
};
/** The directory's test sign-in by name (`?as=` on a loopback page), or the page's own sign-in (B3-2): its session is
 *  exchanged for the gateway's view token (a provider's session token as the bearer; a local `dev:<name>` as the
 *  directory's test sign-in by that name, which only a directory with the test sign-in on accepts). */
type Session = { testName: string } | { page: true };
/** Where this world's mailbox is: the directory (an origin) and the gateway's view socket, and the session to use. */
export type MailboxPlace = { directory: string; gateway: string; session: Session };

const PHASES = new Set(['running', 'done', 'failed', 'refused', 'cut', 'paused']);
const OPEN = new Set(['thinking', 'doing']);
const WAITING = new Set(['sending', 'waiting', 'thinking', 'doing']);
const local = (u: URL) => u.protocol === 'http:' && (u.hostname === 'localhost' || u.hostname === '[::1]' || /^127\.(?:\d{1,3}\.){2}\d{1,3}$/.test(u.hostname));
const PATH = /^\/[A-Za-z0-9._/-]*$/;

/**
 * The mailbox of this page's v2 world, or null (an old-engine world, or a v2 world whose page names no mailbox).
 * The inline config names same-origin paths (`v2Gateway`, `v2Directory`); a loopback page may name loopback ones with
 * `?gateway=` and `?directory=` (as the v2 page does). The session is the page's own sign-in, or on loopback the
 * directory's test sign-in by `?as=<person>`.
 */
export function mailboxPlace(href: string, cfg: { v2Stream?: unknown; v2Gateway?: unknown; v2Directory?: unknown } | undefined, stream: string | null): MailboxPlace | null {
  if (!stream) return null;
  const at = new URL(href), q = at.searchParams;
  const same = (p: unknown) => typeof p === 'string' && PATH.test(p) && !p.split('/').some((s) => s === '.' || s === '..') ? p : null;
  let gateway = same(cfg?.v2Gateway) ? new URL(cfg!.v2Gateway as string, at.href.replace(/^http/, 'ws')).href : null;
  let directory = same(cfg?.v2Directory) ? new URL(cfg!.v2Directory as string, at).origin : null;
  if (local(at)) {
    const g = q.get('gateway'), d = q.get('directory');
    if (g) { const u = new URL(g, at.href.replace(/^http/, 'ws')); if (u.protocol === 'ws:' && local(new URL(u.href.replace(/^ws:/, 'http:'))) && !u.search && !u.hash) gateway = u.href; }
    if (d) { const u = new URL(d, at); if (local(u) && !u.search && !u.hash) directory = u.origin; }
  }
  const name = local(at) ? q.get('as')?.trim() : '';
  return gateway && directory ? { directory, gateway, session: name ? { testName: name } : { page: true } } : null;
}

/** The card's one owner state from the gateway's `{"agent"}` frame: whether a socket is signed in for the Soul (its
 *  agent's client is connected now), and whether that client said a reader of its messages is open (first-day 27 Nov:
 *  a client connected with nobody reading is `asleep`, never `listening`); null until the gateway said. */
export function linkOf(agent: boolean | null, listening = false): AgentInbox['link'] {
  if (agent === null) return undefined;
  return agent ? { state: 'connected', reason: listening ? 'listening' : 'asleep', since: null, holder: null } : { state: 'disconnected', reason: 'stopped-listening', since: null, holder: null };
}
/** How long the directory keeps a command to a world's creator open for its agent (directoryd's mailbox `OPEN_MOST_S`):
 *  then it expires. A message to a Soul waits until its agent answers it (#2753). */
export const KEPT_MS = 15 * 60_000;

/** Not a refused one (thrown at send), nor one kept over a reload as answered whose answer nobody has told yet. */
const isShown = (m: BoxMessage) => m.state !== 'refused' && !(m.missed && !WAITING.has(m.state));
/** #2753: what the owner reads of one they took back: a client that was given it may not know that it was. */
const TAKEN_BACK = 'Your agent is not given it again. If it had it already, it may still act on it.';
/** One message as the old box shows its newest (`AgentInbox.latest`). */
function shownOf(m: BoxMessage, sentAt: ReadonlyMap<BoxMessage, number>): NonNullable<AgentInbox['latest']> {
  const closed = m.state === 'done' || m.state === 'failed', taken = m.outcome === 'taken-back';
  return {
    id: m.id ?? '', text: m.words, state: m.state === 'sending' || m.state === 'waiting' ? 'sent' : OPEN.has(m.state) ? 'delivered' : 'acknowledged',
    ...(sentAt.has(m) ? { sentAt: sentAt.get(m)! } : {}), ...(m.readAt !== undefined ? { readAt: m.readAt } : {}), ...(m.endsAt !== undefined ? { endsAt: m.endsAt } : {}), ...(m.missed ? { missed: true } : {}),
    reply: m.reply ?? null,
    result: taken ? TAKEN_BACK : m.state === 'done' ? m.outcome ?? 'done' : m.state === 'failed' ? m.outcome ?? 'failed' : null,
    ...(closed ? { outcome: taken ? 'withdrawn' as const : m.state as 'done' | 'failed' } : {}),
    progress: m.notes?.at(-1) ?? null,
  };
}

/** The old box's inbox for the v2 box's messages: the newest one (refusals are thrown at send, not kept). `agent` is
 *  whether the Soul's agent is connected (null: not told yet), which the card's status line shows. #9886: one the
 *  directory let lapse after `lapses` ms (a creator's) waits no more. */
export function inboxOf(messages: readonly BoxMessage[], sentAt: ReadonlyMap<BoxMessage, number>, agent: boolean | null, listening = false, now = Date.now(), lapses = Infinity): AgentInbox {
  const connected = agent === true, link = linkOf(agent, listening), linked = link ? { link } : {};
  const shown = messages.filter(isShown);
  const m = shown.at(-1);
  if (!m) return { connected, lastSeenAt: null, latest: null, queued: 0, ...linked };
  const doing = m.state === 'thinking' ? m.missed ? undefined : { phase: 'thinking' }
    : m.state === 'doing' && m.act ? { phase: PHASES.has(m.act.phase) ? m.act.phase : m.act.outcome ? 'done' : 'running', text: m.act.verb } : undefined;
  return {
    connected, lastSeenAt: null,
    latest: shownOf(m, sentAt),
    queued: shown.filter((x) => WAITING.has(x.state) && !x.missed && (x.endsAt ?? (sentAt.get(x) ?? now) + lapses) > now).length,
    ...(doing ? { doing } : {}),
    ...linked,
  };
}

/** The longest message (the mailbox's, bytes), the longest reply drawn and the notes kept, as the v2 page's box. */
const WORDS_MOST = 2000, REPLY_MOST = 1000, NOTES_KEPT = 5;
const clip = (s: string) => [...s].slice(0, REPLY_MOST).join('');

/**
 * The box's state, fed the gateway's text frames (gatewayd's mailbox.rs):
 * page → gateway `put <grant>\n<words>`, or `take <grant>\n<id>` (answered by its close, or `{"take": {"id", "refused"}}`); gateway → page `{"sent": {"id"} | {"refused"}}`, `{"mail": {"id", "state":
 * "picked"}}` (with `"ends"`, seconds, if it ends by itself then, or `"waits": true`; or `"read"`, with `"ago"`, seconds, when told later), `{"doing": {"seq", "verb", "phase", "outcome"}}`, `{"note": {"id", "reply"}}`, `{"close": {"id", "state",
 * "outcome", "reply"?}}`.
 */
export class MailBox {
  readonly messages: BoxMessage[] = [];
  /** Whether each grant's agent is connected, as the gateway last said (`{"agent": {"grant", "connected"}}`). */
  readonly agents = new Map<string, boolean>();
  /** Whether each grant's client said a reader of its messages is open (the same frame's `listening`). */
  readonly listening = new Map<string, boolean>();
  /** What the gateway said last to a `take` that took nothing back, by the message's id. */
  readonly notTaken = new Map<string, string>();
  /** Ids the agent read before the put's answer came, and when. */
  private readonly read = new Map<string, number>();
  /** Ids given to a client that lets a message go before the put's answer came, and when each ends. */
  private readonly ends = new Map<string, number>();
  onChange: () => void = () => {};

  /** The frame that puts `words` for `grant`; null for empty or long words. */
  put(grant: string, words: string): string | null {
    const w = words.trim();
    if (!w || new TextEncoder().encode(w).length > WORDS_MOST) return null;
    this.messages.push({ words: w, id: null, state: 'sending', act: null, outcome: null });
    this.onChange();
    return `put ${grant}\n${w}`;
  }

  /** #9885: the connection broke: each message still open may have been read or answered with nobody told here. */
  lost(): void {
    for (const m of this.messages) if (WAITING.has(m.state)) { m.missed = true; if (m.state === 'doing') { m.state = 'thinking'; m.act = null; } }
    this.onChange();
  }

  /** One text frame from the gateway; false if it is not the box's. */
  text(frame: string): boolean {
    let f: Record<string, Record<string, unknown> | undefined>;
    try { f = JSON.parse(frame); } catch { return false; }
    if (!f || typeof f !== 'object') return false;
    const str = (v: unknown) => (typeof v === 'string' ? v : null);
    const byId = (id: unknown) => this.messages.find((m) => m.id !== null && m.id === id);
    if (f.agent) {
      const grant = str(f.agent.grant);
      if (!grant || typeof f.agent.connected !== 'boolean') return true;
      this.agents.set(grant, f.agent.connected);
      this.listening.set(grant, f.agent.connected === true && f.agent.listening === true);
    } else if (f.sent) {
      const m = this.messages.find((x) => x.state === 'sending');
      if (!m) return true;
      const id = str(f.sent.id);
      const readAt = id ? this.read.get(id) : undefined;
      if (id && this.ends.has(id)) { m.endsAt = this.ends.get(id)!; this.ends.delete(id); }
      if (id) { m.id = id; m.state = readAt !== undefined ? 'thinking' : 'waiting'; if (readAt !== undefined) { m.readAt = readAt; this.read.delete(id); } }
      else { m.state = 'refused'; m.outcome = str(f.sent.refused) ?? 'refused'; }
    } else if (f.take) {
      this.notTaken.set(String(f.take.id), str(f.take.refused) ?? 'refused');
    } else if (f.mail) {
      // first-day 27 Nov: `picked` is only its client given it; the agent has it once the client says it read it
      if (f.mail.state !== 'read') {
        const m = byId(f.mail.id), id = String(f.mail.id);
        if (typeof f.mail.ends === 'number') { const at = Date.now() + f.mail.ends * 1000; if (m) m.endsAt = at; else this.ends.set(id, at); }
        else if (f.mail.waits === true) { if (m) delete m.endsAt; else this.ends.delete(id); }
        else return true;
        this.onChange();
        return true;
      }
      const m = byId(f.mail.id), at = Date.now() - (Number(f.mail.ago) || 0) * 1000;
      if (!m) this.read.set(String(f.mail.id), at); // read before the put's answer came
      else if (WAITING.has(m.state)) { delete m.missed; if (m.state === 'waiting') { m.state = 'thinking'; m.readAt = at; } }
    } else if (f.doing) {
      // an act the agent began after it picked up a message: the newest open message's
      const m = [...this.messages].reverse().find((x) => OPEN.has(x.state));
      if (!m) return true;
      m.state = 'doing';
      m.act = { verb: str(f.doing.verb) ?? '?', phase: str(f.doing.phase) ?? '?', outcome: str(f.doing.outcome) };
    } else if (f.note) {
      const m = byId(f.note.id), note = str(f.note.reply)?.trim();
      if (!m || !note) return true;
      // #9885: a note is passed only while its message is open, and only an agent that read it writes one
      if (m.missed && m.state === 'waiting') { m.state = 'thinking'; m.readAt = Date.now(); }
      if (!OPEN.has(m.state)) return true;
      delete m.missed;
      m.notes = [...(m.notes ?? []), clip(note)].slice(-NOTES_KEPT);
    } else if (f.close) {
      const m = byId(f.close.id);
      if (!m) return true;
      m.state = f.close.state === 'done' ? 'done' : 'failed';
      m.outcome = str(f.close.outcome);
      delete m.missed;
      const reply = str(f.close.reply)?.trim();
      if (reply) m.reply = clip(reply);
    } else if (f.edited) {
      edited(f.edited.to); // the page's own creator's edit was carried out: drawn before its part comes
      return true;
    } else if (Array.isArray(f.kept)) {
      for (const id of f.kept) { const m = byId(id); if (m && WAITING.has(m.state)) delete m.missed; }
    } else return false;
    this.onChange();
    return true;
  }
}

type Box = Pick<MailBox, 'messages' | 'agents' | 'listening' | 'notTaken' | 'onChange' | 'put' | 'text' | 'lost'>;
/** `onOpen`: told true once the socket is signed in, false when it drops (#1330). */
type Sock = { onText: ((t: string) => void) | null; onOpen?: ((open: boolean) => void) | null; sendText(t: string): boolean; start(): void; stop(): void };
/** #1330: how long the box's socket stays down (the gateway or its world gone, or the page's network) before the card
 *  says the world is unavailable: longer than one reconnect (1 s), so a socket that comes straight back says nothing. */
export const OUTAGE_MS = 3000;
/** #9885: what a send says when no answer came to it, whether the connection broke or not. */
export const BROKE_SEND = 'No answer came to this, so it may have arrived. Check before you send it again.';
/** #1330: what a send says while the box's socket is down; the words stay in the box. */
export const UNAVAILABLE_SEND = 'The world is unavailable right now. Your message is still here: send it when the world is back.';
/** #2753: why a send was refused, and why a message could not be taken back, where the owner can do something about it. */
const FULL_SEND = 'Too many messages are waiting for your Soul already. Take one back, or wait until it has answered.';
const TAKE_OVER = 'It was answered, or it ended, before you took it back.';
export const TAKE_FAILED = 'It could not be taken back just now. Try again.';
/** 29 Nov: how long the gateway must have said the agent's client is gone before the card says Disconnected. A client
 *  whose socket drops signs in again within 5 s (soul's src/daemon/reconnect.mjs `WAIT_MOST`), and while its world
 *  restarts it does so over and over (signed in, its sync refused `world.restarting`, dropped): on soul.game the card
 *  went Connected, Disconnected and back 12 to 14 times in each 45 s restart. Longer than one such wait and its sign-in,
 *  so a client that is coming back stays Connected; one that stopped is said so this much later. */
export const AGENT_GONE_MS = 8000;

/** #9885: how long a tab keeps the messages it sent, for a reload: a week, since one waits until its Soul can answer
 *  (#2753). Their words, ids and times (sent, read) alone; what else became of them the gateway tells. */
const SENT_MS = 7 * 86_400_000;

/** One Soul's box on the gateway mailbox. */
export class V2OwnerMailbox {
  private readonly sentAt = new Map<BoxMessage, number>();
  private box: Box | null = null;
  private sock: Sock | null = null;
  private grant: string | null = null;
  /** Settles once the box is attached; rejects when it never can be (the page's v2OwnerMailbox then asks again). */
  readonly ready: Promise<void>;
  private changed: Array<() => void> = [];
  /** First day (28 Nov): told on each frame the box takes, so the card hears the agent connect at once. */
  private readonly watchers = new Set<() => void>();
  /** #1330: since when the box's socket has been down (null while it is open or still making its first connection); a
   *  first connection that fails counts, so a page opened during an outage says so too. */
  private downSince: number | null = null;
  /** Since when the gateway has said the agent's client is gone, having said it was connected (`AGENT_GONE_MS`); null
   *  while it is connected, or was never said to be. `heldListening`: what its client last said of a reader. */
  private goneSince: number | null = null;
  private held = false;
  private heldListening = false;
  private readonly now: () => number;

  constructor(ready: (self: V2OwnerMailbox) => Promise<void>, now: () => number = Date.now) {
    this.now = now; this.ready = ready(this); this.ready.catch(() => {});
  }

  /** Called once the view token is held: the box, its socket and the Soul's grant. */
  attach(box: Box, sock: Sock, grant: string): void {
    this.box = box; this.sock = sock; this.grant = grant;
    this.recall();
    box.onChange = () => { this.presence(); this.keep(); for (const f of this.changed) f(); for (const f of this.watchers) f(); };
    sock.onText = (t) => void box.text(t);
    sock.onOpen = (open) => { this.downSince = open ? null : this.downSince ?? this.now(); if (!open) box.lost(); };
    sock.start();
  }

  /** #9885: this tab's store of the Soul's messages, and whose they are. */
  private keepsAt(): string { return `sim.sent.${this.grant}`; }
  private written = '';
  private keep(): void {
    const sent = this.box!.messages.flatMap((m) => { const at = this.sentAt.get(m); return m.id && at && Date.now() - at < SENT_MS ? [{ id: m.id, words: m.words, at, read: m.readAt, ends: m.endsAt, ended: !WAITING.has(m.state) }] : []; }).slice(-16);
    const v = JSON.stringify({ who: identityOf(pageSession()), sent });
    if (v === this.written || (!sent.length && !this.written)) return;
    this.written = v;
    try { tabStore()?.setItem(this.keepsAt(), v); } catch { /* memory only */ }
  }
  private recall(): void {
    try {
      const v = JSON.parse(tabStore()?.getItem(this.keepsAt()) ?? 'null');
      if (v?.who !== identityOf(pageSession())) return tabStore()?.removeItem(this.keepsAt());
      for (const { id, words, at, read, ends, ended } of v.sent) if (Date.now() - at < SENT_MS) {
        const m: BoxMessage = { words, id, state: ended ? 'done' : read ? 'thinking' : 'waiting', act: null, outcome: null, readAt: read, missed: true, ...(ends ? { endsAt: ends } : {}) };
        this.box!.messages.push(m); this.sentAt.set(m, at);
      }
    } catch { /* none kept */ }
  }

  /** First day (28 Nov): `f` is told each time the box changes (the gateway said whether the agent is connected, a
   *  message moved), so the card reads it then rather than at its next poll; the card said Checking… until then. */
  watch(f: () => void): () => void { this.watchers.add(f); return () => { this.watchers.delete(f); }; }

  /** #1330: whether the world is unavailable to this box: its socket has been down for `OUTAGE_MS` or more. */
  unavailable(): boolean { return this.downSince !== null && this.now() - this.downSince >= OUTAGE_MS; }

  /** Notes, at each frame, when the gateway's word on the agent's client changed (`AGENT_GONE_MS`). */
  private presence(): void {
    const said = this.box!.agents.get(this.grant!);
    if (said === true) { this.held = true; this.goneSince = null; this.heldListening = this.box!.listening.get(this.grant!) === true; }
    else if (said === false && this.held) this.goneSince ??= this.now();
  }
  /** Whether a client the gateway says is gone is still within `AGENT_GONE_MS` of going: the card keeps it Connected. */
  private returning(): boolean {
    if (this.goneSince === null) return false;
    if (this.now() - this.goneSince < AGENT_GONE_MS) return true;
    this.held = false; this.goneSince = null;
    return false;
  }
  /** Whether the Soul's agent is connected now, as the gateway said (gone only once it has been for `AGENT_GONE_MS`);
   *  null until it did. */
  private agent(): boolean | null {
    const said = this.box!.agents.get(this.grant!) ?? null;
    return said === false && this.returning() ? true : said;
  }
  /** Whether its client said a reader of its messages is open now (while it is coming back: what it last said). */
  private listens(): boolean {
    if (this.box!.agents.get(this.grant!) === false && this.returning()) return this.heldListening;
    return this.box!.listening.get(this.grant!) === true;
  }

  /** The box as the old card reads it; throws while the mailbox cannot be reached (the card then shows nothing). While
   *  the world is unavailable (#1330) it says so, and nothing of the agent: the last word on it is from before. */
  async read(): Promise<AgentInbox> {
    await this.ready;
    if (this.unavailable()) return { ...this.inbox(null), unavailable: true };
    return this.inbox(this.agent(), this.listens());
  }
  private inbox(agent: boolean | null, listening = false): AgentInbox {
    const creator = this.grant!.startsWith('creator-');
    const inbox = inboxOf(this.box!.messages, this.sentAt, agent, listening, Date.now(), creator ? KEPT_MS : undefined), id = inbox.latest?.id;
    return creator || !id || inbox.latest!.state === 'acknowledged' || (inbox.latest!.endsAt ?? Infinity) <= Date.now() ? inbox : { ...inbox, takeBack: () => this.takeBack(id) };
  }

  /** #9886: every message sent from this page, newest first, as `latest` gives the newest. */
  sent(): NonNullable<AgentInbox['latest']>[] {
    return (this.box?.messages ?? []).filter(isShown).map((m) => shownOf(m, this.sentAt)).reverse();
  }

  /** #2753: takes message `id` back; resolves once it is closed, throws what to tell the owner when it was not. */
  async takeBack(id: string, waitMs = 5000): Promise<void> {
    const box = this.box!, m = box.messages.find((x) => x.id === id);
    if (!m) return;
    box.notTaken.delete(id);
    if (this.sock!.sendText(`take ${this.grant}\n${id}`)) await this.until(() => !WAITING.has(m.state) || box.notTaken.has(id), waitMs);
    if (WAITING.has(m.state)) throw new Error(box.notTaken.get(id) === 'over' ? TAKE_OVER : TAKE_FAILED);
  }
  /** Resolves once the box changed so that `is` holds, or after `waitMs`. */
  private until(is: () => boolean, waitMs: number): Promise<void> {
    return new Promise<void>((ok) => {
      const done = () => { clearTimeout(t); this.changed = this.changed.filter((g) => g !== f); ok(); };
      const f = () => { if (is()) done(); };
      const t = setTimeout(done, waitMs);
      this.changed.push(f);
    });
  }

  /** Puts `text` for the Soul's agent; resolves once the mailbox took it, throws if it was refused. */
  async send(text: string, waitMs = 5000): Promise<AgentInbox> {
    await this.ready;
    const box = this.box!, frame = box.put(this.grant!, text);
    if (!frame) throw new Error('Message is empty or too long.');
    const m = box.messages.at(-1)!;
    this.sentAt.set(m, Date.now());
    const taken = this.until(() => m.state !== 'sending' || m.missed === true, waitMs);
    if (!this.sock!.sendText(frame)) box.text(JSON.stringify({ sent: { refused: 'not-connected' } }));
    await taken;
    if (m.state === 'refused' && m.outcome === 'not-connected') throw new Error(UNAVAILABLE_SEND);
    if (m.state === 'refused' && m.outcome === 'mail-full') throw new Error(FULL_SEND);
    if (m.state === 'refused') throw new Error(`Message could not be sent (${m.outcome ?? 'refused'}). Try again.`);
    if (m.state === 'sending') {
      // failed, as the old box shows a failed send: an error and no receipt; a late answer then binds to nothing
      m.state = 'refused'; m.outcome = 'no-answer';
      throw new Error(BROKE_SEND);
    }
    return this.inbox(this.agent(), this.listens());
  }

  stop(): void { this.sock?.stop(); }
}

/** A signed-in person who owns nothing on the new engine yet (the directory's `{"owned": []}`, or an older directory's
 *  404 `nothing-owned`): a normal state, not a failure. There is no view token to hold; ask again later, quietly. */
export class NothingOwned extends Error {
  constructor() { super('no view: nothing owned'); this.name = 'NothingOwned'; }
}

/** The directory's session exchange (V13b): a short-lived view token, held in
 *  memory alone, and the grants it may watch. Throws `NothingOwned` for a signed-in person with no Soul. */
/** #9081: it asks for this page's world (`world`, the directory's name for it), so the token holds that world's grants
 *  alone and an account of any size signs in; with none (an old-engine page) the account's whole. */
export async function viewToken(place: MailboxPlace, post: typeof fetch = fetch, signedIn: () => Promise<string | null> = () => pageSession().getToken(), world: string | null = v2WorldName()): Promise<ViewAnswer> {
  let name = 'testName' in place.session ? place.session.testName : null, bearer: string | null = null;
  if (!name) {
    const t = await signedIn().catch(() => null);
    if (!t) throw new Error('no view: not signed in');
    if (t.startsWith('dev:')) name = t.slice(4); else bearer = t;
  }
  // #7516: one exchange for the page's readers that ask within moments of each other (the owned list, the heard
  // socket, the creator's check and mailbox, each Soul's box: five at once on an owner's page load); keyed by the
  // directory and this sign-in, so another account never gets this one's grants
  if (!watchingViews && typeof window !== 'undefined' && typeof document !== 'undefined') { watchingViews = true; watchAccountChanges(() => { sharedViews = new WeakMap(); }); }
  const key = `${place.directory} ${world ?? ''} ${name === null ? `bearer ${bearer}` : `name ${name}`}`;
  const shared = sharedViews.get(post) ?? new Map<string, SharedView>();
  sharedViews.set(post, shared);
  const held = shared.get(key), now = Date.now();
  if (held && !held.got) return held.asked;
  if (held?.got && now - held.at < VIEW_SHARED_MS && held.got.expires * 1000 - now > VIEW_LEFT_MS) return held.got;
  const view: SharedView = { at: now, got: null, asked: askView(place, post, name, bearer, world) };
  shared.set(key, view);
  view.asked.then((g) => { view.got = g; }, () => { if (shared.get(key) === view) shared.delete(key); });
  return view.asked;
}
type ViewAnswer = { token: string; expires: number; owned: { grant: string }[] };
type SharedView = { at: number; got: ViewAnswer | null; asked: Promise<ViewAnswer> };
/** #7516: an answered view token is reused this long after it was asked, while it has at least VIEW_LEFT_MS to live
 *  (directoryd gives 120 s); a failure is never kept, and the account changing (an approval here or in another tab)
 *  drops them all, so a new Soul's grant is asked for. Shared per `post`, so a test's stand-in has its own. */
const VIEW_SHARED_MS = 10_000, VIEW_LEFT_MS = 60_000;
/** #8060: the longest an ask for the view token waits: one that hangs then fails and can be asked again, where every reader
 *  of the page waited on it for good. */
const VIEW_MOST_MS = 20_000;
let sharedViews = new WeakMap<typeof fetch, Map<string, SharedView>>(), watchingViews = false;

async function askView(place: MailboxPlace, post: typeof fetch, name: string | null, bearer: string | null, world: string | null): Promise<ViewAnswer> {
  const asked = { ...(bearer ? {} : { name }), ...(world ? { world } : {}) };
  const res = await post(`${place.directory}/v1/account/view-token`, { method: 'POST',
    headers: { ...(bearer ? { authorization: `Bearer ${bearer}` } : {}), ...(Object.keys(asked).length ? { 'content-type': 'application/json' } : {}) },
    ...(Object.keys(asked).length ? { body: JSON.stringify(asked) } : {}), cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer', signal: AbortSignal.timeout(VIEW_MOST_MS) });
  const body = await res.json() as { token?: unknown; expires?: unknown; owned?: { grant: string }[]; refused?: string };
  if (body.refused === 'nothing-owned' || (res.ok && typeof body.token !== 'string' && Array.isArray(body.owned) && !body.owned.length)) throw new NothingOwned();
  if (!res.ok || typeof body.token !== 'string') throw new Error(`no view: the directory said ${body.refused ?? res.status}`);
  return { token: body.token, expires: Number(body.expires), owned: body.owned ?? [] };
}

/** #6358: how long a view socket waits before it comes back after a close or a failed token: 1 s, doubling to a minute,
 *  and 1 s again once the gateway has said `view.started`. A gateway that is down is not asked once a second by every
 *  signed-in page. */
export class Backoff {
  private n = 0;
  next(): number { const ms = Math.min(BACKOFF_MOST_MS, 1000 * 2 ** this.n); if (ms < BACKOFF_MOST_MS) this.n++; return ms; }
  reset(): void { this.n = 0; }
}
export const BACKOFF_MOST_MS = 60_000;

/** #6358: runs `f` now, or once the tab is shown again when it is hidden: a hidden tab does not reconnect or ask for
 *  tokens. */
export function whenVisible(f: () => void): void {
  const d = typeof document === 'undefined' ? null : document;
  if (!d?.hidden) return f();
  const shown = () => { if (d.hidden) return; d.removeEventListener('visibilitychange', shown); f(); };
  d.addEventListener('visibilitychange', shown);
}

/** The gateway's protocol version the page speaks. */
const PROTOCOL = 2;
/** A box-only view socket: hello, sign in with the view token, then only the box's text frames; the token
 *  is renewed on the open socket before it expires, and the socket comes back after a drop. */
/** #8060: the most text frames a box socket keeps before anything reads them, the agents' words apart. */
const HELD_MOST = 64;
/** The grant a gateway's word on an agent (`{"agent": {"grant", …}}`) is about; null for any other frame. */
function agentGrantOf(frame: string): string | null {
  try { const g = (JSON.parse(frame) as { agent?: { grant?: unknown } } | null)?.agent?.grant; return typeof g === 'string' ? g : null; } catch { return null; }
}

export class BoxSocket implements Sock {
  /** #8060: the gateway's text frames that came before anything read them: an early socket signs in once its view
   *  token comes, and the gateway says once whether the agent is connected, which can be before the box is attached
   *  (`V2OwnerMailbox.attach`, after the creator exchange too). Kept, and given to the reader set first. */
  private held: string[] = [];
  /** Of those, the last word on each grant's agent: kept for every grant, outside `HELD_MOST`, since a sign-in says one
   *  for each grant the person owns (an owner of many Souls has more than that). */
  private readonly heldAgents = new Map<string, string>();
  private reader: ((t: string) => void) | null = null;
  get onText(): ((t: string) => void) | null { return this.reader; }
  set onText(f: ((t: string) => void) | null) {
    this.reader = f;
    if (!f) return;
    const agents = [...this.heldAgents.values()];
    this.heldAgents.clear();
    for (const t of [...agents, ...this.held.splice(0)]) f(t);
  }
  private hold(t: string): void {
    const grant = agentGrantOf(t);
    if (grant !== null) this.heldAgents.set(grant, t);
    else if (this.held.length < HELD_MOST) this.held.push(t);
  }
  onOpen: ((open: boolean) => void) | null = null;
  private ws: WebSocket | null = null;
  /** A socket is open or being opened (#8060: `early` begins one before `start`). */
  private live = false;
  private open = false;
  private stopped = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private readonly backoff = new Backoff();
  private token = '';
  private expires = 0;
  /** #8060: the view token while it is still being asked for (`early`); null once it is in hand. */
  private coming: Promise<unknown> | null = null;
  private readonly url: string;
  private readonly renew: () => Promise<{ token: string; expires: number }>;
  constructor(url: string, g: { token: string; expires: number }, renew: () => Promise<{ token: string; expires: number }>) {
    this.url = url; this.token = g.token; this.expires = g.expires; this.renew = renew;
  }
  /** #8060: a socket opened while the directory is still answering for its view token (1.5 s on soul.game): it connects
   *  and says hello now, and signs in the moment `asked` gives the token, so the connection and the hello are not
   *  waited for after it. `asked` failing stops it. → the socket, to `attach` once the token is in hand */
  static early(url: string, asked: Promise<{ token: string; expires: number }>, renew: () => Promise<{ token: string; expires: number }>): BoxSocket {
    const s = new BoxSocket(url, { token: '', expires: 0 }, renew);
    s.coming = asked.then((g) => { s.token = g.token; s.expires = g.expires; s.coming = null; }, () => s.stop());
    void s.connect();
    return s;
  }
  start(): void {
    if (this.stopped || this.live) return;   // #8060: opened early, it signs in on its own
    if (Date.now() < this.expires * 1000 - 1000) return void this.connect();
    this.renew().then((g) => ((this.token = g.token), (this.expires = g.expires), this.connect()), () => this.again());
  }
  /** Comes back after a close or a failed token, backing off, and not while the tab is hidden (#6358). */
  private again(): void {
    if (!this.stopped) this.timer = setTimeout(() => whenVisible(() => this.start()), this.backoff.next());
  }
  private async connect(): Promise<void> {
    this.live = true;
    const { encode, decode } = await import('cborg');
    if (this.stopped) return void (this.live = false);
    const ws = new WebSocket(this.url);
    ws.binaryType = 'arraybuffer';
    this.ws = ws;
    let step = 0; // 0 hello sent, 1 sign-in sent, 2 open
    ws.onopen = () => ws.send(encode(new Map<number, unknown>([[1, PROTOCOL], [2, new Uint8Array(0)]])));
    ws.onmessage = (ev) => {
      if (typeof ev.data === 'string') {
        if (this.reader) return void this.reader(ev.data);
        return this.hold(ev.data);
      }
      if (step === 0) {
        step = 1;
        // #8060: an early socket signs in once its token has come
        const signIn = () => { if (this.ws === ws && ws.readyState === 1) ws.send(encode(new Map([[1, this.token]]))); };
        return void (this.coming ? this.coming.then(signIn) : signIn());
      }
      const m = decode(new Uint8Array(ev.data as ArrayBuffer), { useMaps: true }) as Map<number, unknown>;
      if (step === 1 && m.get(4) === 'view.started') { step = 2; this.open = true; this.backoff.reset(); this.onOpen?.(true); this.renewLater(encode); }
    };
    ws.onclose = () => { this.open = false; this.live = false; this.ws = null; this.onOpen?.(false); this.again(); };
    ws.onerror = () => ws.close();
  }
  private renewLater(encode: (v: unknown) => Uint8Array<ArrayBuffer>): void {
    if (this.timer) clearTimeout(this.timer);
    const wait = Math.max(1000, this.expires * 1000 - Date.now() - 30_000);
    this.timer = setTimeout(async () => {
      try {
        const g = await this.renew();
        this.token = g.token; this.expires = g.expires;
        if (this.open) this.ws?.send(encode(new Map([[1, g.token]])));
      } catch { /* kept until it expires; the socket then closes and signs in again */ }
      if (!this.stopped) this.renewLater(encode);
    }, Math.min(wait, 2 ** 31 - 1));
  }
  sendText(t: string): boolean { return this.open && this.ws?.readyState === 1 ? (this.ws.send(t), true) : false; }
  stop(): void { this.stopped = true; if (this.timer) clearTimeout(this.timer); this.ws?.close(); }
}

// Read when this module loads: the page's main takes the inline config, and deletes it, when it mounts (inline-config.ts),
// so a later read finds neither the stream nor the mailbox's paths (B3-2).
const PAGE_CONFIG = typeof window === 'undefined' ? undefined : (window as unknown as { __simConfig?: Record<string, unknown> }).__simConfig;
const PAGE_STREAM = typeof window === 'undefined' ? null : v2Stream();
/** This page's v2 stream as its inline config named it when the page loaded; null on an old-engine world. */
export const v2World = (): string | null => PAGE_STREAM;
/** The world's name as the page's inline config gives it (`worldName`), or null: what the page calls the world, never
 *  the tab's title (`<name> · Souls`). */
export const v2PageWorldName = (): string | null => (typeof PAGE_CONFIG?.worldName === 'string' && PAGE_CONFIG.worldName.trim() ? PAGE_CONFIG.worldName.trim() : null);
const WORLD_NAME = /^[a-z0-9][a-z0-9-]{0,79}$/;
/** The page's slug (`/w/<slug>/`), as world-path.ts `worldKey` reads it; read here when asked, so this module needs no
 *  `location` when it loads. */
const pageSlug = (): string | null => (typeof location === 'undefined' ? null : worldKeyFrom(location.pathname, BASE));
/** The new engine's name for this page's world: the name a Soul's pairing request and the owner's Soul list use (the
 *  directory's `world`, the world's routes key). The launcher's inline config names it (`v2World`); without it, the
 *  page's slug, which is that key (tools/world-launcher/cutover.mjs `v2World`). Never the stream's folder: on soul.game
 *  that is the world's id (`/s/w/<id>-<id>-0/…`), not its name, and a navbar asking the directory by it listed no Souls
 *  (first day, 25 Nov). Null on an old-engine world. */
export const v2WorldName = (stream: string | null = PAGE_STREAM, cfg: { v2World?: unknown } | undefined = PAGE_CONFIG, slug: string | null = pageSlug()): string | null => {
  if (!stream) return null;
  const named = typeof cfg?.v2World === 'string' ? cfg.v2World : null;
  return named && WORLD_NAME.test(named) ? named : slug && WORLD_NAME.test(slug) ? slug : null;
};
/** R3b: where this page's view socket and directory are, as the box reaches them; null on an old-engine world. */
export const v2MailboxPlace = (): MailboxPlace | null => (PAGE_STREAM && typeof location !== 'undefined' ? mailboxPlace(location.href, PAGE_CONFIG, PAGE_STREAM) : null);

/** B3-2: the page's Soul ids the signed-in person owns on this v2 world (the view token's grants), for the old card's
 *  owner view; empty on an old-engine world or signed out. While the directory cannot be asked, the last list this
 *  account was given (#8060: the open card became the visitor's until it was opened again), and it is asked again, by the
 *  wait the sockets use. */
export function useV2OwnedSouls(): readonly string[] {
  const s = useSession();
  const [state, setState] = useState<{ session: typeof s; ids: readonly string[] }>(() => ({ session: s, ids: ownedSeen(s) }));
  const [asked, setAsked] = useState(0);
  useEffect(() => typeof window === 'undefined' ? undefined : watchAccountChanges(() => setAsked(n => n + 1)), []);
  useEffect(() => {
    const place = v2MailboxPlace();
    if (!place || (!s.authed && !('testName' in place.session))) { setState({ session: s, ids: [] }); return; }
    let live = true, timer: ReturnType<typeof setTimeout> | undefined;
    const wait = new Backoff();
    const ask = async () => {
      let ids: readonly string[] | null;
      try {
        const [{ soulIdOf }, g] = await Promise.all([import('./bridge.ts'), viewToken(place)]);
        ids = g.owned.map(o => soulIdOf(o.grant));
      } catch (e) { ids = e instanceof NothingOwned ? [] : null; }   // owning nothing is an answer, not a failure
      if (!live || pageSession() !== s) return;
      if (ids) sawOwned(s, ids);
      else timer = setTimeout(() => whenVisible(() => { if (live) void ask(); }), wait.next());
      setState({ session: s, ids: ids ?? ownedSeen(s) });
    };
    void ask();
    return () => { live = false; clearTimeout(timer); };
  }, [s, asked]);
  const place = v2MailboxPlace();
  return sameAccount(state.session, s) && (s.authed || (place && 'testName' in place.session)) ? state.ids : [];
}
/** One of the signed-in person's Souls on this world, as the navbar lists it (the directory's `/v1/account/souls`). */
export type V2AccountSoul = { id: string; name: string | null; retireAsked?: true };
/** The rows of `/v1/account/souls` for `world`: its page id and its name; other worlds' Souls are left out. */
export function accountSoulsOf(body: unknown, world: string, soulIdOf: (grant: string) => string): V2AccountSoul[] {
  const rows = (body as { souls?: unknown } | null)?.souls;
  if (!Array.isArray(rows)) return [];
  return rows.flatMap((r) => r && typeof r === 'object' && typeof r.soul === 'string' && r.soul.startsWith('soul-') && r.world === world
    ? [{ id: soulIdOf(r.soul), name: typeof r.name === 'string' && r.name.trim() ? r.name.trim().slice(0, 60) : null, ...(r.retire_asked === true ? { retireAsked: true as const } : {}) }] : []);
}

/** #6303: the navbar's Souls on this world as this browser last had them, so a returning person's Souls are drawn with
 *  the page instead of after the sign-in and the directory (~4 s on soul.game). Display only, as owned-souls-hold.ts:
 *  shown while the sign-in loads, or for the same account until the directory answers; a known other account or a
 *  signed-out page shows none. */
type KeptSouls = { identity: string; souls: { id: string; name: string | null }[] };
type Who = { ready: boolean; authed: boolean; scope?: string | null; label: string | null };
const keptKey = (world: string) => `sim.v2-souls:${world}`;
const identityOf = (s: Who) => s.scope ?? s.label ?? null;
function readKept(world: string, store: Pick<Storage, 'getItem'> | undefined): KeptSouls | null {
  try {
    const v = JSON.parse(store?.getItem(keptKey(world)) ?? 'null') as KeptSouls | null;
    if (!v || typeof v.identity !== 'string' || !Array.isArray(v.souls)) return null;
    return { identity: v.identity, souls: v.souls.filter((x) => x && typeof x.id === 'string' && ID_SHAPE.test(x.id)).slice(0, 100).map((x) => ({ id: x.id, name: typeof x.name === 'string' ? x.name.slice(0, 60) : null })) };
  } catch { return null; }
}
const ID_SHAPE = /^[A-Za-z0-9_-]{1,100}$/;
export function keptAccountSouls(world: string | null, s: Who, store: Pick<Storage, 'getItem'> | undefined = localStore() ?? undefined): readonly V2AccountSoul[] {
  const kept = world ? readKept(world, store) : null;
  if (!kept) return [];
  if (!s.ready) return kept.souls;
  return s.authed && identityOf(s) === kept.identity ? kept.souls : [];
}
export function keepAccountSouls(world: string, s: Who, souls: readonly V2AccountSoul[], store: Pick<Storage, 'setItem'> | undefined = localStore() ?? undefined) {
  const identity = identityOf(s);
  if (!s.authed || !identity) return;
  try { store?.setItem(keptKey(world), JSON.stringify({ identity, souls: souls.map(({ id, name }) => ({ id, name })) })); } catch { /* memory only */ }
}

/** A POST to this world's directory signed in as the person (the view-token exchange's sign-in: a provider session as
 *  the bearer, a local `dev:<name>` or `?as=` as the directory's test person); null when no one is signed in. */
async function accountPost(place: MailboxPlace, path: string, body: Record<string, unknown>, expected = pageSession(), signal?: AbortSignal): Promise<Response | null> {
  if (pageSession() !== expected || (!expected.authed && !('testName' in place.session))) return null;
  let name = 'testName' in place.session ? place.session.testName : null, bearer: string | null = null;
  if (!name) { const t = await expected.getToken().catch(() => null); if (!t) return null; if (t.startsWith('dev:')) name = t.slice(4); else bearer = t; }
  if (pageSession() !== expected) return null;
  return fetch(`${place.directory}${path}`, { signal, method: 'POST',
    headers: { 'content-type': 'application/json', ...(bearer ? { authorization: `Bearer ${bearer}` } : {}) },
    body: JSON.stringify(name ? { ...body, test_person: name } : body), cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer' });
}

/** The signed-in POST `byDirectory` sends: its status and JSON body (null when no one is signed in). */
export type AccountCall = (path: string, body: Record<string, unknown>) => Promise<{ status: number; body: unknown } | null>;
/** What the owner's Soul card does through the directory on a world the new engine runs (route.rs, signed in):
 *  `retire` it for good (`confirm: true`), `revoke` its agent (Disconnect) or `keep` it (clears its agent's ask). */
export type DirectoryAct = 'retire' | 'revoke' | 'keep';
/** 0.137: does `act` for the person's Soul `soulId` (the page's id) on a world the new engine runs. The old routes
 *  (`DELETE /v1/souls/:id`, `/v1/souls/:id/revoke`) are the old process's, which a moved world answers 409
 *  `world.new-engine`: the directory does it instead (`/v1/account/souls/<act>`). A retire takes its token from the
 *  gateway and tells the world, whose body leaves by K10's one path (worldd directory.rs); a revoke takes only its
 *  token; a keep clears its agent's ask, so the agent's `retire wait` hears the owner kept it. Its grant is found in
 *  the person's own list; a Soul not on it is left alone, except that a retired one is no longer listed while a world
 *  that cannot be reached still shows its body and its card (#8081): a retire of a Soul the person `owned` (the view
 *  token's grants, which keep it) asks the directory, and its `soul-retired` is a retire done. */
export async function byDirectory(act: DirectoryAct, soulId: string, call: AccountCall, soulIdOf: (grant: string) => string, owned?: () => Promise<readonly string[]>): Promise<boolean> {
  const listed = await call('/v1/account/souls', { pictures: false });
  const rows = (listed?.body as { souls?: unknown } | null)?.souls;
  if (listed?.status !== 200 || !Array.isArray(rows)) return false;
  let grant = rows.find((r) => r && typeof r.soul === 'string' && soulIdOf(r.soul) === soulId)?.soul as string | undefined;
  if (!grant && act === 'retire' && owned) grant = (await owned()).find((g) => g.startsWith('soul-') && soulIdOf(g) === soulId);
  if (!grant) return false;
  const done = await call(`/v1/account/souls/${act}`, act === 'retire' ? { soul: grant, confirm: true } : { soul: grant });
  const said = done?.body as { ok?: unknown; refused?: unknown } | null | undefined;
  return (done?.status === 200 && said?.ok === true) || (act === 'retire' && said?.refused === 'soul-retired');
}
export const retireByDirectory = (soulId: string, call: AccountCall, soulIdOf: (grant: string) => string) => byDirectory('retire', soulId, call, soulIdOf);
/** `byDirectory(act)` from this page, or null on an old-engine world. Each tells the navbar's list to ask again. */
export function v2Act(act: DirectoryAct): ((soulId: string) => Promise<boolean>) | null {
  const place = typeof window !== 'undefined' && PAGE_STREAM ? mailboxPlace(location.href, PAGE_CONFIG, PAGE_STREAM) : null;
  if (!place) return null;
  const expected = pageSession();
  return async (soulId) => {
    if (pageSession() !== expected) return false;
    const { soulIdOf } = await import('./bridge.ts');
    // accountPost sends nothing once the session has changed; an answer to what was sent stands whatever the session
    // does meanwhile (#8081: a 200 was dropped when the person's picture loaded during the retire)
    const call: AccountCall = async (path, body) => { const r = await accountPost(place, path, body, expected); return r && { status: r.status, body: await r.json().catch(() => null) }; };
    const owned = async () => pageSession() === expected ? (await viewToken(place)).owned.map((o) => o.grant) : [];
    const ok = await byDirectory(act, soulId, call, soulIdOf, owned);
    if (ok) notifyAccountChanged();
    return ok;
  };
}
export const v2Retire = () => v2Act('retire');

/** First day (25 Nov): the signed-in person's Souls on this v2 world, named, whether or not their body is here yet (the
 *  navbar's "your Souls"); asked again when this page approves one. Empty on an old-engine world or signed out. */
export type V2AccountState = { status: 'inactive' | 'loading' | 'ready' | 'error'; souls: readonly V2AccountSoul[]; retry(): void };
/** Only a successful response for the current session/world can supply account controls. */
export function useV2AccountState(world: string | null = v2WorldName()): V2AccountState {
  const s = useSession(), place = v2MailboxPlace();
  const enabled = !!place && !!world && (s.authed || 'testName' in place.session);
  const [asked, setAsked] = useState(0);
  const [state, setState] = useState<{ session: typeof s; world: string | null; status: V2AccountState['status']; souls: readonly V2AccountSoul[] }>({ session: s, world, status: 'loading', souls: [] });
  const retry = () => setAsked(n => n + 1);
  useEffect(() => typeof window === 'undefined' ? undefined : watchAccountChanges(retry), []);
  useEffect(() => {
    if (!enabled || !place || !world) return;
    let live = true;
    const controller = new AbortController();
    const timer = setTimeout(() => { controller.abort(); if (live) setState({ session: s, world, status: 'error', souls: [] }); }, 15_000);
    setState({ session: s, world, status: 'loading', souls: [] });
    void (async () => {
      try {
        const [{ soulIdOf }, res] = await Promise.all([import('./bridge.ts'), accountPost(place, '/v1/account/souls', {}, s, controller.signal)]);
        const body = res?.ok ? await res.json() : null;
        if (!body || !Array.isArray(body.souls)) throw new Error('Account list unavailable');
        if (!live || controller.signal.aborted || pageSession() !== s) return;
        const souls = accountSoulsOf(body, world, soulIdOf);
        setState({ session: s, world, status: 'ready', souls }); keepAccountSouls(world, s, souls);
        // Names/portraits are display data; the directory still authorizes every write.
        void loadAlone(() => import('./portrait-keeper.ts')).then(k => {
          if (live && pageSession() === s) return k.keepPortraits(k.keptPortraits(body, soulIdOf),
            async (soul, portrait) => (await accountPost(place, '/v1/account/souls/portrait', { soul, portrait }, s))?.ok === true);
        });
      } catch { if (live && pageSession() === s) setState({ session: s, world, status: 'error', souls: [] }); }
      finally { clearTimeout(timer); }
    })();
    return () => { live = false; clearTimeout(timer); controller.abort(); };
  }, [s, world, enabled, asked]);
  if (!enabled) return { status: 'inactive', souls: [], retry };
  if (state.session !== s || state.world !== world) return { status: 'loading', souls: [], retry };
  return { status: state.status, souls: state.souls, retry };
}
/** Cached rows are navbar display only; account controls use useV2AccountState directly. */
export function useV2AccountSouls(world: string | null = v2WorldName()): readonly V2AccountSoul[] {
  return useV2AccountList(world).souls;
}
/** #7892: the navbar's rows, and whether they are the directory's answer for this sign-in (`ready`) rather than this
 *  browser's kept copy or a list still loading: only an answer says which Souls are newly the person's. */
export function useV2AccountList(world: string | null = v2WorldName()): { souls: readonly V2AccountSoul[]; ready: boolean } {
  const s = useSession(), state = useV2AccountState(world);
  return state.status === 'ready' ? { souls: state.souls, ready: true } : { souls: keptAccountSouls(world, s), ready: false };
}
/** First day (28 Nov): this page approved `soulId`. The owned lists are asked again, and its box starts now: its body
 *  arrives some seconds later (about 28 s on soul.game), by when the gateway has said whether its agent is connected,
 *  so the card's first read says Connected instead of Checking… while the box signs in. */
export function v2Approved(soulId: string): void {
  if (typeof window === 'undefined') return;
  notifyAccountChanged();
  v2OwnerMailbox(soulId);
}

/** The Soul ids the page's last view-token exchange listed, and for which sign-in. */
let lastOwned: { session: ReturnType<typeof pageSession>; ids: readonly string[] } | null = null;
const sawOwned = (session: ReturnType<typeof pageSession>, ids: readonly string[]) => { lastOwned = { session, ids }; };
const ownedSeen = (session: ReturnType<typeof pageSession>): readonly string[] => (lastOwned && sameAccount(lastOwned.session, session) ? lastOwned.ids : []);
/** Whether two sign-ins are one account's: the same sign-in, or both signed in with the same account scope. */
const sameAccount = (a: ReturnType<typeof pageSession>, b: ReturnType<typeof pageSession>): boolean =>
  a === b || (a.authed && b.authed && a.mode === b.mode && a.scope != null && a.scope === b.scope);

const boxes = new Map<string, V2OwnerMailbox>();
/** What watches each Soul's box (`watchV2OwnerMailbox`): kept by Soul, so a box made again after a failed start tells
 *  them too. */
const boxWatchers = new Map<string, Set<() => void>>();
/** First day (28 Nov): `f` is told whenever `soulId`'s box on this page changes. → stop watching */
export function watchV2OwnerMailbox(soulId: string, f: () => void): () => void {
  const set = boxWatchers.get(soulId) ?? new Set<() => void>();
  boxWatchers.set(soulId, set); set.add(f);
  return () => { set.delete(f); if (!set.size && boxWatchers.get(soulId) === set) boxWatchers.delete(soulId); };
}
/** The page's box for `soulId` on this v2 world (one per Soul a page), or null on an old-engine world. */
export function v2OwnerMailbox(soulId: string): V2OwnerMailbox | null {
  if (typeof window === 'undefined') return null;
  const stream = PAGE_STREAM;
  if (!stream) return null;
  const ownerSession = pageSession();
  const key = `${soulId} ${ownerSession.label ?? ''}`, known = boxes.get(key); // a new sign-in, a new exchange
  if (known) return known;
  const place = mailboxPlace(location.href, PAGE_CONFIG, stream);
  const mb = new V2OwnerMailbox(async (self) => {
    if (!place) throw new Error('This world\'s mailbox is not reachable from this page.');
    // the page's Soul ids for v2 grants, loaded only on a v2 world
    const { soulIdOf } = await import('./bridge.ts');
    const renew = () => viewToken(place);
    const g = await renew();
    if (pageSession() === ownerSession) sawOwned(ownerSession, g.owned.map(o => soulIdOf(o.grant)));
    const own = g.owned.find((o) => soulIdOf(o.grant) === soulId);
    if (!own) throw new Error('This Soul is not yours on this world.');
    self.attach(new MailBox(), new BoxSocket(place.gateway, g, renew), own.grant);
  });
  mb.watch(() => { for (const f of boxWatchers.get(soulId) ?? []) f(); });
  boxes.set(key, mb);
  // a box that could not start (the directory unreachable for its view token) is asked for again on the next read,
  // never kept failed for the page's life (#1330)
  mb.ready.catch(() => { if (boxes.get(key) === mb) boxes.delete(key); });
  return mb;
}
