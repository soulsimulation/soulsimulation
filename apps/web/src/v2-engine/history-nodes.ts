// A node record of a world's public history, as the replica's `historyTimeline` gives it, read into the fields the
// bridge reads (v2/web/src/source/source.ts NodeRec). Moved out of history-worker.ts unchanged (#5783), so the page's
// history worker and the notable-moments tool (tools/recording-meta/moments.mjs) read a node one way: no DOM, no
// worker globals, no replica.
import {nativeId as key} from './source/carry-fields.ts';
import {nodeRecord,type Row} from './source/node-record.ts';
import {isPlayer,publicLinks,publicSoul,type NodeRec} from './source/source.ts';
import {gestureEvent,type Gestures} from './source/move-record.ts';
import {ifRead,type RoamAt} from './source/moving.ts';
import {isBody} from './body-kind.ts';

const num = (v: unknown): number => (typeof v === 'bigint' ? Number(v) : (v as number));

/** What the live page reads of a node and a look back leaves out, and why. The page's
 *  camera and its names are the live world's also while it shows the past. */
export const LEFT_OUT = {
  solids: 'the camera takes walls from the live stream', ways: 'stairs and ladders: as walls', doorways: 'as walls', bounds: 'the page asks the live world for its bounds',
  ground: 'the grounds of a minute come beside its nodes, once each (ground-versions.ts)', groundPalette: 'goes with the ground',
  named: 'a minute has the references of its words and not the words', place: 'as names', texts: 'as names',
} satisfies Partial<Record<Row, string>>;

export const nodeRec = (v: Map<number, unknown>): NodeRec => nodeRecord(v, LEFT_OUT);

const isMap = (v: unknown): v is Map<number, unknown> => v instanceof Map;
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
/** #10158: whose each body is, by its node id: the public `souls:body-of` links of a decoded bundle. `historyTimeline` gives the nodes
 *  without their links. As written (`[id, link]`): in the state its window begins with (`5: {2}`) and in what was on its way then
 *  (a view's record `0: {3}`: one that boards a ride just there). As made (`{1: 5, …}`): in an entry's changes (`7`), of a Soul that
 *  arrives, and in those of an arrival from elsewhere (`9: {1: 2, 3}`). Each is read as the live page reads a node's own
 *  (`publicSoul`): anything else says nothing. */
function bundleSouls(bundle: unknown): Map<string, string> {
  const rows = new Map<string, unknown[]>(), out = new Map<string, string>(), b = isMap(bundle) ? bundle : new Map<number, unknown>();
  const add = (type: unknown, ends: unknown, audience: unknown) => {
    if (!Array.isArray(ends) || ends.length !== 2) return;
    let body: string; try { body = key(ends[0]); } catch { return; }
    const row = [null, type, ends[1], audience], of = rows.get(body); if (of) of.push(row); else rows.set(body, [row]);
  };
  const written = (v: unknown) => { for (const r of list(v)) { const l = Array.isArray(r) ? r[1] : null; if (isMap(l)) add(l.get(1), l.get(2), l.get(4)); } };
  const made = (v: unknown) => { for (const c of list(v)) if (isMap(c) && c.get(1) === 5) add(c.get(3), c.get(4), c.get(6)); };
  const state = b.get(5), view = b.get(6); written(isMap(state) && state.get(2));
  for (const e of list(isMap(view) && view.get(8))) { if (!isMap(e)) continue;
    const flying = e.get(0), came = e.get(9); written(isMap(flying) && flying.get(3)); made(e.get(7)); made(isMap(came) && came.get(1) === 2 && came.get(3)); }
  for (const [body, links] of rows) { const soul = publicSoul(links); if (soul) out.set(body, soul); }
  return out;
}

/** #11931: who plays what over a decoded bundle: `[world µs, thing, its players from then on]`, in time order, from the public
 *  `player` links as written (what the window begins with is at 0) and as made and unmade. `bundleSouls` says where they are. */
export function playersIn(bundle: unknown): [number, string, string[]][] {
  const on = new Map<string, [string, string]>(), out: [number, string, string[]][] = [], b = isMap(bundle) ? bundle : new Map<number, unknown>();
  const name = (id: unknown) => { try { return key(id); } catch { return null; } };
  const say = (at: number, thing: string) => { out.push([at, thing, [...new Set([...on.values()].filter(([t]) => t === thing).map(([, body]) => body))]]); };
  const add = (at: number, id: unknown, type: unknown, ends: unknown, audience: unknown) => {
    const link = name(id), thing = Array.isArray(ends) && ends.length === 2 ? name(ends[1]) : null; if (!link || !thing) return;
    const [public_] = publicLinks([[null, type, (ends as unknown[])[0], audience]], key) ?? []; if (!public_ || !isPlayer(public_[0])) return;
    on.set(link, [thing, public_[1]]); say(at, thing);
  };
  const written = (at: number, v: unknown) => { for (const r of list(v)) { const l = Array.isArray(r) ? r[1] : null; if (isMap(l)) add(at, (r as unknown[])[0], l.get(1), l.get(2), l.get(4)); } };
  const changed = (at: number, v: unknown) => { for (const c of list(v)) { if (!isMap(c)) continue;
    if (c.get(1) === 5) add(at, c.get(2), c.get(3), c.get(4), c.get(6));
    else if (c.get(1) === 6) { const link = name(c.get(2)), was = link && on.get(link); if (link && was) { on.delete(link); say(at, was[0]); } }
    // (whoever is taken away plays no more, with no word of its link)
    else if (c.get(1) === 2) { const gone = name(c.get(2)); for (const [link, [thing, body]] of [...on]) if (gone === body || gone === thing) { on.delete(link); say(at, thing); } } } };
  const state = b.get(5), view = b.get(6); written(0, isMap(state) && state.get(2));
  for (const e of list(isMap(view) && view.get(8))) { if (!isMap(e)) continue;
    const at = num(e.get(2)), flying = e.get(0), came = e.get(9); written(at, isMap(flying) && flying.get(3)); changed(at, e.get(7)); changed(at, isMap(came) && came.get(1) === 2 && came.get(3)); }
  return out;
}

/** The nodes and changes of a bundle with who plays each thing on its record, as the live page has it from the record's own links.
 *  A player that comes or goes is a change of the thing, also when nothing else of it changes. */
export function withPlayers<T extends { at: number; nodes: NodeRec[]; removed: string[] }>(players: [number, string, string[]][], from: number, nodes: NodeRec[], transitions: T[],
  change: (at: number, nodes: NodeRec[]) => T): { nodes: NodeRec[]; transitions: T[] } {
  if (!players.length) return { nodes, transitions };
  const now = new Map<string, string[]>(), last = new Map<string, NodeRec>(), out: T[] = [];
  const read = (list: NodeRec[]) => list.map((n) => { const by = now.get(n.id), rec = by ? { ...n, players: by } : n; last.set(n.id, rec); return rec; });
  let i = 0; for (; i < players.length && players[i][0] <= from; i++) now.set(players[i][1], players[i][2]);
  const start = read(nodes);
  // the changes of who plays up to `to`: with the thing's own change of that moment, else one of their own
  const until = (to: number, own?: T) => {
    while (i < players.length && players[i][0] <= to) {
      const at = players[i][0], things = new Set<string>();
      for (; i < players.length && players[i][0] === at; i++) { now.set(players[i][1], players[i][2]); things.add(players[i][1]); }
      const rest = [...things].filter((id) => last.has(id) && !(own?.at === at && (own.removed.includes(id) || own.nodes.some((n) => n.id === id)))).map((id) => last.get(id)!);
      if (own?.at === at) return rest;
      if (rest.length) out.push(change(at, read(rest)));
    }
    return [];
  };
  for (const t of transitions) { const more = until(t.at, t); for (const id of t.removed) last.delete(id); out.push({ ...t, nodes: read([...t.nodes, ...more]) }); }
  until(Infinity);
  return { nodes: start, transitions: out };
}

/** Reads the timeline nodes of a decoded bundle: each by `nodeRec`, a Soul's body with its Soul, as the live page has it.
 *  `roamAt`: the replica's, which says where a thing the world itself moves is. */
export function nodesOf(bundle: unknown, roamAt?: RoamAt): (n: Map<number, unknown>) => ReturnType<typeof nodeRec> & { speed?: [number, number, number] } {
  const souls = bundleSouls(bundle);
  const speed = (n: Map<number, unknown>) => { const m = n.get(8), v = isMap(m) ? list(m.get(2)).map(num) : []; return v.length === 3 && v.some((x) => x !== 0) && v.every(Number.isFinite) ? v as [number, number, number] : null; };
  // how fast a body went at its newest step: past-way-in.ts
  return (n) => { const rec = ifRead(nodeRec(n), roamAt), soul = souls.get(rec.id), went = isBody({ ...rec, soul }) ? speed(n) : null; return soul || went ? { ...rec, ...(soul ? { soul } : {}), ...(went ? { speed: went } : {}) } : rec; };
}

/** #10286: what the bodies did with themselves over a decoded bundle (a nod, a wave, a sit; a run cut short), at each time a record
 *  says so, in time order: the events the live page draws gestures from, by the same reader (`gestureEvent`). */
export type GesturesAt = Gestures & { at: number };
export function gesturesOf(bundle: unknown): GesturesAt[] {
  const view = isMap(bundle) ? bundle.get(6) : null, out = new Map<number, GesturesAt>();
  for (const e of list(isMap(view) && view.get(8))) for (const v of list(isMap(e) && e.get(8))) {
    if (!isMap(v)) continue;
    const at = num((e as Map<number, unknown>).get(2)), of = out.get(at) ?? { at, moves: [], runEnds: [] };
    if (gestureEvent(of, v.get(1), v.get(2), at) && (of.moves.length || of.runEnds.length)) out.set(at, of);
  }
  return [...out.values()].sort((a, b) => a.at - b.at);
}

/** #10251: what to say of a bundle whose `historyTimeline` counted records older than the one before them (`8: [how many, the
 *  first's sequence]`): a writer's fault, played at that one's time. Once for each bundle; null when there is nothing (new) to say. */
export function lateWords(said: Set<string>, bundleKey: string, late: unknown): string | null {
  if (!Array.isArray(late) || late.length !== 2 || said.has(bundleKey)) return null;
  said.add(bundleKey);
  return `history: ${late[0]} of the records in ${bundleKey} are older than the one before them (the first is record ${late[1]}); each is played at that one's time`;
}
