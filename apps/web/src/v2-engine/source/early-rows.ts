// What an edit of this page's own creator just changed, drawn before the part that holds it. The world's writer puts it
// beside the pointer (worldd `view_out/early.rs`): the rows the part of this half second will bring, as far as they are
// known, made by the code that makes the part. The gateway tells the page that there is one (`{"edited": {"to": n}}`, to
// this creator's own pages alone); no other page ever asks for it.
//
// The stream stays the only truth. What is drawn early is held here, apart from the replica, and each message of it is
// one the page takes as it takes a part's. The part that holds the edit then takes its place: what that part says is
// drawn, and what it does not say (undone within the same half second) is put back as the parts have it. So is all of it
// when no part has confirmed it within HELD_MS. A part from before the edit does not put the thing back meanwhile.
//
// It is held by the part it waits for. The world cuts a part 0.2 to 0.4 s before a page has it: an edit made meanwhile is
// in the next part's file, which says nothing of the edit before it. That one stays drawn until its own part is there.
import type { NodeRec } from './source.ts';

/** The file, read: the generation and the number of the part that will hold it, the version it leaves the world at, and
 *  each changed node's row by its id (null: gone). */
export type Told = { generation: string; part: number; version: number; rows: [string, Map<number, unknown> | null][] };
/** `settled`: what was drawn early and is the parts' again: where they have it elsewhere, it goes there without a jump. */
export type Change = { nodes: NodeRec[]; removed: string[]; settled?: string[] };

/** The file is asked for again after each of these, ms, while it does not hold the edit yet: the world's answer and the
 *  writer's file race. After them the page waits for the part, as every other page does. */
export const AGAIN = [25, 40, 60, 100, 150] as const;
/** How long what no part has confirmed stays. */
export const HELD_MS = 3000;
/** A page further behind the world than this, in parts, is catching up: it takes the edit from its part. */
const BEHIND = 3;

const num = (v: unknown): number => Number(v as number | bigint);

/** The file's bytes, decoded; null when it is not one this page can read. */
export function readTold(v: unknown, key: (id: [Uint8Array, number]) => string): Told | null {
  if (!(v instanceof Map) || v.get(1) !== 1 || !(v.get(2) instanceof Uint8Array) || !(v.get(4) instanceof Map)) return null;
  const delta = v.get(4) as Map<number, unknown>, rows = (delta.get(2) ?? []) as [[Uint8Array, number], Map<number, unknown>?][];
  if (!Array.isArray(rows)) return null;
  return { generation: Array.from(v.get(2) as Uint8Array, (x) => x.toString(16).padStart(2, '0')).join(''), part: num(v.get(3)), version: num(delta.get(1)), rows: rows.map(([id, row]) => [key(id), row ?? null]) };
}

/** A row of the state (`{1: kind, 2: parent, 3: slot, 4: audience, 5: fields, 6: place, 7: motion}`) as the replica's
 *  query answers it: the same fields one further on, after the node's id. */
export const asQueried = (id: unknown, row: Map<number, unknown>): Map<number, unknown> => new Map<number, unknown>([[1, id], ...[...row].map(([k, v]) => [k + 1, v] as [number, unknown])]);

export type Ports = {
  /** The file beside the pointer; null: none there. */
  read(): Promise<Told | null>;
  /** How far the page's own copy is: its generation, the next part, and the next log entry it has not played. */
  here(): { generation?: string; next: number; version: number };
  /** A row as the page's record; null for what only the part can bring (a body, a ground, a thing on a course). */
  record(id: string, row: Map<number, unknown>): NodeRec | null;
  /** Whether a node is drawn, so that what is in or on it can be. */
  drawn(id: string): boolean;
  /** These nodes as the parts played so far have them; what the page does not draw is among `removed`. */
  stands(ids: string[]): Change;
  post(c: Change): void;
};

/** What one part is to bring: the file's version, its rows, and when they are given up. */
type Held = { version: number; rows: Map<string, NodeRec | null>; late: ReturnType<typeof setTimeout> };

export class EarlyRows {
  private readonly p: Ports;
  /** By the part that will hold it, the older first; all of one generation. */
  private readonly parts = new Map<number, Held>();
  private generation: string | undefined;
  private wanted = -1;
  private reading = false;
  constructor(ports: Ports) { this.p = ports; }

  /** The world has carried out an edit of this page's creator, with its log entries up to `to`. */
  async told(to: number): Promise<void> {
    if (!(to > this.wanted)) return;
    this.wanted = to;
    if (this.reading) return; // the read under way goes on until it has this one too
    this.reading = true;
    try {
      for (let i = 0, last = to; ; i++) {
        const t = await this.p.read().catch(() => null);
        if (t) this.take(t);
        if (this.wanted > last) { last = this.wanted; i = 0; }
        if (this.version() > this.wanted || this.p.here().version > this.wanted || i >= AGAIN.length) return;
        await new Promise((go) => setTimeout(go, AGAIN[i]));
      }
    } finally { this.reading = false; }
  }

  private take(t: Told): void {
    const at = this.p.here();
    if (t.generation !== at.generation || t.part < at.next || t.part > at.next + BEHIND || t.version <= this.version()) return;
    const rows: Held['rows'] = new Map();
    for (const [id, row] of t.rows) {
      const r = row && this.p.record(id, row);
      if (r || !row) rows.set(id, r);
    }
    const other = this.generation !== t.generation, was = new Set(this.ids());
    const before = this.drop((n) => other || n === t.part); // the newer file of a part takes the older one's place
    const late = setTimeout(() => { const c = this.settle(this.drop((n) => n === t.part), () => false); if (c) this.p.post(c); }, HELD_MS);
    (late as unknown as { unref?: () => void }).unref?.();
    this.generation = t.generation; this.parts.set(t.part, { version: t.version, rows, late });
    // a thing whose frame the page does not draw (yet) comes with it, by the part; so does what is on that thing.
    // What an earlier file said and this one does not is as the parts have it again.
    const ids = [...before, ...this.apart(), ...rows.keys()].filter((id) => was.has(id) || this.held(id) !== undefined), c = this.change(new Set(ids));
    if (c.nodes.length || c.removed.length) this.p.post(c);
  }

  /** Part `n` has been played, and says something of the nodes `said`: what is to be drawn after it, if anything. */
  after(n: number, said: ReadonlySet<string>): Change | undefined {
    const other = this.p.here().generation !== this.generation;
    return this.settle(this.drop((k) => other || k <= n), (id) => said.has(id));
  }

  /** The page has just been shown its whole copy: what is to be drawn after it, if anything. */
  whole(): Change | undefined {
    const at = this.p.here();
    return this.settle(this.drop((k) => at.generation !== this.generation || k < at.next), () => true);
  }

  private ids(): string[] { return [...this.parts.values()].flatMap((h) => [...h.rows.keys()]); }
  private version(): number { return Math.max(-1, ...[...this.parts.values()].map((h) => h.version)); }
  /** The newest row held of a node (null: gone); undefined: none. */
  private held(id: string): NodeRec | null | undefined {
    let r: NodeRec | null | undefined;
    for (const h of this.parts.values()) if (h.rows.has(id)) r = h.rows.get(id);
    return r;
  }
  /** What waits for these parts is held no longer; the nodes it is about. */
  private drop(which: (part: number) => boolean): Set<string> {
    const ids = new Set<string>();
    for (const [n, h] of this.parts) if (which(n)) { clearTimeout(h.late); this.parts.delete(n); for (const id of h.rows.keys()) ids.add(id); }
    return ids;
  }
  /** What is held in or on something that neither a part nor an early row draws is held no longer; the nodes. */
  private apart(): string[] {
    const stands = (r: NodeRec, depth = 0): boolean => {
      if (r.parent === null) return true;
      const up = this.held(r.parent);
      return up === null ? false : up ? depth < 32 && stands(up, depth + 1) : this.p.drawn(r.parent);
    };
    const ids = [...new Set(this.ids())].filter((id) => { const r = this.held(id); return r && !stands(r); });
    for (const h of this.parts.values()) for (const id of ids) h.rows.delete(id);
    return ids;
  }
  /** `gone` is held no longer, and the page is just shown something of the nodes `said`: what is to be drawn after that. */
  private settle(gone: Set<string>, said: (id: string) => boolean): Change | undefined {
    for (const id of this.apart()) gone.add(id);
    const settled = [...gone].filter((id) => this.held(id) === undefined);
    // What is said is drawn as it is said; but a thing it puts where the page draws nothing was never on the page's own
    // list, so nobody else takes it away.
    const c = this.change(new Set([...this.ids().filter(said), ...settled.filter((id) => !said(id) || !this.p.drawn(id))]));
    return settled.length ? { ...c, settled } : c.nodes.length || c.removed.length ? c : undefined;
  }
  /** These nodes as they are to be drawn: as held, else as the parts have them. */
  private change(ids: Set<string>): Change {
    const back = [...ids].filter((id) => this.held(id) === undefined), c: Change = back.length ? this.p.stands(back) : { nodes: [], removed: [] };
    for (const id of ids) { const r = this.held(id); if (r) c.nodes.push(r); else if (r === null) c.removed.push(id); }
    return c;
  }
}

/** What a message of the reader's says of such an edit: by itself, or over what its part or its whole copy says. */
export const earlyIn = (m: { t: string }): Change | undefined => {
  const x = m as { t: string; e?: Change; p?: { early?: Change }; s?: { early?: Change } };
  return x.t === 'early' ? x.e : x.t === 'part' ? x.p?.early : x.t === 'snapshot' ? x.s?.early : undefined;
};
