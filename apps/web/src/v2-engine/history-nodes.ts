// A node record of a world's public history, as the replica's `historyTimeline` gives it, read into the fields the
// bridge reads (v2/web/src/source/source.ts NodeRec). Moved out of history-worker.ts unchanged (#5783), so the page's
// history worker and the notable-moments tool (tools/recording-meta/moments.mjs) read a node one way: no DOM, no
// worker globals, no replica.
import {nativeId as key} from './source/carry-fields.ts';
import {nodeRecord,type Row} from './source/node-record.ts';
import {publicLinks,publicSoul,type NodeRec} from './source/source.ts';
import {gestureEvent,type Gestures} from './source/move-record.ts';
import {ifRead,type RoamAt} from './source/moving.ts';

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

/** What is tied to what over a decoded bundle by kinds' own public links (who plays it, whose turn it is, what a display follows):
 *  `[world µs, node, its links from then on]`, in time order. As written (what the window begins with is at 0), as made and as
 *  unmade; `bundleSouls` says where they are. At both ends and in the order of the links' ids, as the live stream lists them. */
export type LinksAt = [number, string, [string, string][]];
export function linksIn(bundle: unknown): LinksAt[] {
  const at_ = new Map<string, Map<string, [string, string]>>(), ends = new Map<string, [string, string]>(), out: LinksAt[] = [], b = isMap(bundle) ? bundle : new Map<number, unknown>();
  const name = (id: unknown) => { try { return key(id); } catch { return null; } };
  const order = (x: string, y: string) => { const [p, m] = x.split('.'), [q, n] = y.split('.'); return p === q ? Number(m) - Number(n) : p! < q! ? -1 : 1; };
  const say = (at: number, node: string) => { out.push([at, node, [...(at_.get(node) ?? [])].sort(([x], [y]) => order(x, y)).map(([, l]) => l)]); };
  const add = (at: number, id: unknown, type: unknown, of: unknown, audience: unknown) => {
    const link = name(id), two = Array.isArray(of) && of.length === 2 ? of.map(name) : null; if (!link || !two?.[0] || !two[1]) return;
    const [kept] = publicLinks([[null, type, (of as unknown[])[0], audience]], key) ?? []; if (!kept || kept[0].startsWith('souls:')) return;
    const [from, to] = two as [string, string]; ends.set(link, [from, to]);
    for (const [node, other] of [[from, to], [to, from]]) { let l = at_.get(node); if (!l) at_.set(node, l = new Map()); l.set(link, [kept[0], other]); say(at, node); }
  };
  const gone = (at: number, link: string) => { const two = ends.get(link); if (!two) return; ends.delete(link); for (const node of two) { at_.get(node)?.delete(link); say(at, node); } };
  const written = (at: number, v: unknown) => { for (const r of list(v)) { const l = Array.isArray(r) ? r[1] : null; if (isMap(l)) add(at, (r as unknown[])[0], l.get(1), l.get(2), l.get(4)); } };
  const changed = (at: number, v: unknown) => { for (const c of list(v)) { if (!isMap(c)) continue;
    if (c.get(1) === 5) add(at, c.get(2), c.get(3), c.get(4), c.get(6));
    else if (c.get(1) === 6) { const link = name(c.get(2)); if (link) gone(at, link); }
    // (whoever is taken away has no link any more, with no word of it)
    else if (c.get(1) === 2) { const node = name(c.get(2)); for (const link of [...(node && at_.get(node)?.keys()) || []]) gone(at, link); } } };
  const state = b.get(5), view = b.get(6); written(0, isMap(state) && state.get(2));
  for (const e of list(isMap(view) && view.get(8))) { if (!isMap(e)) continue;
    const at = num(e.get(2)), flying = e.get(0), came = e.get(9); written(at, isMap(flying) && flying.get(3)); changed(at, e.get(7)); changed(at, isMap(came) && came.get(1) === 2 && came.get(3)); }
  return out;
}

/** The nodes and changes of a bundle with the links of each on its record, as the live page has them. A link that comes or goes is a
 *  change of what it ties, also when nothing else of it changes. */
export function withLinks<T extends { at: number; nodes: NodeRec[]; removed: string[] }>(links: LinksAt[], from: number, nodes: NodeRec[], transitions: T[],
  change: (at: number, nodes: NodeRec[]) => T): { nodes: NodeRec[]; transitions: T[] } {
  if (!links.length) return { nodes, transitions };
  const now = new Map<string, [string, string][]>(), last = new Map<string, NodeRec>(), out: T[] = [];
  const read = (list: NodeRec[]) => list.map((n) => { const of = now.get(n.id), rec = of?.length ? { ...n, links: of } : n.links ? (({ links: _, ...rest }) => rest)(n) : n; last.set(n.id, rec); return rec; });
  let i = 0; for (; i < links.length && links[i][0] <= from; i++) now.set(links[i][1], links[i][2]);
  const start = read(nodes);
  // the links that change up to `to`: with the node's own change of that moment, else one of their own
  const until = (to: number, own?: T) => {
    while (i < links.length && links[i][0] <= to) {
      const at = links[i][0], tied = new Set<string>();
      for (; i < links.length && links[i][0] === at; i++) { now.set(links[i][1], links[i][2]); tied.add(links[i][1]); }
      const rest = [...tied].filter((id) => last.has(id) && !(own?.at === at && (own.removed.includes(id) || own.nodes.some((n) => n.id === id)))).map((id) => last.get(id)!);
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
export function nodesOf(bundle: unknown, roamAt?: RoamAt): (n: Map<number, unknown>) => ReturnType<typeof nodeRec> {
  const souls = bundleSouls(bundle);
  return (n) => { const rec = ifRead(nodeRec(n), roamAt), soul = souls.get(rec.id); return soul ? { ...rec, soul } : rec; };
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
