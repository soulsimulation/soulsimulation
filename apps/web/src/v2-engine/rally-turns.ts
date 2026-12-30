// #11834: the two ends of a rally, from the world's own records: whose turn it is and how many strokes there were, kept in each player's track.
// Fetched when a world has a kind that counts strokes (bridge.ts): no other visitor needs it.
import { inTime } from './hand-line.ts';
import type { Body } from './takes.ts';

type NodeRec = { id: string; kind: string; parent: string | null; slot: number | null; fields?: Record<number, unknown>; links?: readonly (readonly [string, string])[] };
type World = {
  nodes: { get(id: string): NodeRec | undefined }; entries: ReadonlyMap<string, Uint8Array>;
  tracks: ReadonlyMap<string, { node: NodeRec | null; gone: number | null; exchanges?: Body['exchanges'] }>;
  world(id: string): { p: readonly number[] } | null;
};

type Side = { role: string; count: number; turn: number };
type Entry = { state?: Record<string, { type?: string; n: number; values?: string[] }>; slots?: Record<string, { admits?: unknown; posture?: unknown }>; roles?: Record<string, { places?: { slots?: unknown }; turn?: { field?: string } }> };
const read = new WeakMap<Uint8Array, (Side | undefined)[]>();
/** For each place of an entry (its slots in order, from 1) the side of a rally it belongs to: a standing place of a role whose turn an enum field `turn`
 *  says by the role's name, in an entry that counts the hits in `strokes`; with the numbers of those two fields. */
function sidesOf(bytes: Uint8Array): (Side | undefined)[] {
  let sides = read.get(bytes);
  if (!sides) {
    let e: Entry | null = null;
    try { e = JSON.parse(new TextDecoder().decode(bytes)) as Entry | null; } catch { /* not an entry: no court */ }
    const count = e?.state?.strokes, turn = e?.state?.turn, roles = e?.roles;
    sides = !e || count?.type !== 'int' || turn?.type !== 'enum' || !Array.isArray(turn.values) ? [] : [undefined, ...Object.entries(e.slots ?? {}).map(([name, s]) => {
      if (s?.admits !== 'body' || s.posture === 'sit' || s.posture === 'lie') return undefined;
      const role = turn.values!.find((r) => { const slots = roles?.[r]?.places?.slots; return roles?.[r]?.turn?.field === 'turn' && Array.isArray(slots) && slots.includes(name); });
      return role ? { role, count: count.n, turn: turn.n } : undefined;
    })];
    read.set(bytes, sides);
  }
  return sides;
}

/** The side of a rally a place belongs to, by the entry the thing borrows (field 27) or its own: also where the world has the places' own rows. */
function placeOf(w: World, n: NodeRec, slot: number) {
  for (const kind of [n.fields?.[27], n.kind]) {
    const entry = typeof kind === 'string' ? w.entries.get(kind) ?? w.entries.get(kind.split('@')[0]) : undefined;
    if (entry) return sidesOf(entry)[slot];
  }
  return undefined;
}

// Public roles bind the two ends. Never infer a shot from occupying a place.
export function observeExchanges(w: World, at: number): void {
  const pairs = new Map<string, { id: string; role: string; turn: number; count: number }[]>();
  for (const [id, track] of w.tracks) {
    const body = track.node;
    if (!body?.parent || body.slot == null || track.gone != null) continue;
    const host = w.nodes.get(body.parent), slot = host && placeOf(w, host, body.slot);
    if (!slot || !host?.fields || typeof host.fields[slot.turn] !== 'string') continue;
    // Others may stand on the same court without a ball: whoever holds a role there that is not this place's own is not in the rally.
    const roles = body.links?.filter(([, thing]) => thing === body.parent).map(([type]) => type.split('@')[0].split(':').pop());
    if (roles?.length && !roles.includes(slot.role)) continue;
    const pair = pairs.get(body.parent) ?? [];
    pair.push({ id, ...slot });
    pairs.set(body.parent, pair);
  }
  const seen = new Set<string>();
  for (const [host, pair] of pairs) {
    if (pair.length !== 2 || pair[0].role === pair[1].role) continue;
    const fields = w.nodes.get(host)?.fields;
    const current = fields?.[pair[0].turn], count = fields?.[pair[0].count] ?? 0;
    if (typeof current !== 'string' || (typeof count !== 'number' && typeof count !== 'bigint')) continue;
    const state = { turn: current.split('@')[0].split(':').pop(), strokes: Number(count) };
    if (!Number.isSafeInteger(state.strokes) || state.strokes < 0 || !pair.some(p => p.role === state.turn)) continue;
    for (const [i, {id, role}] of pair.entries()) {
      const t = w.tracks.get(id)!, other = pair[1-i].id, a = w.world(id), b = w.world(other);
      if (!a || !b) continue;
      seen.add(id);
      const log = t.exchanges ??= [];
      let cursor = log.length;
      while (cursor > 0 && log[cursor - 1].at >= at) cursor--;
      const prev = log[cursor - 1], ready = role === state.turn;
      if (log[cursor]?.at === at) log.splice(cursor, 1);
      if (prev?.other === other && prev.host === host && prev.count === state.strokes && prev.ready === ready) continue;
      const same = prev && prev.other === other && prev.host === host && prev.at < at;
      const hit = same && prev.ready && !ready && prev.count + 1 === state.strokes;
      // The last flight is still arriving during the next player's backswing.
      // Retain its time only across two consecutive certified strokes.
      const arriving = same && !prev.ready && ready && prev.count + 1 === state.strokes ? prev.contact : undefined;
      inTime(log, { at, host, other, count: state.strokes, ready,
        yaw: Math.atan2(b.p[2] - a.p[2], b.p[0] - a.p[0]), ...(hit ? { contact: at + 550_000 } : {}),
        ...(arriving !== undefined ? { arriving } : {}) });
    }
  }
  for (const [id,t] of w.tracks) if (!seen.has(id) && t.exchanges?.at(-1)?.other)
    inTime(t.exchanges, { at, other: '', host: '', count: 0, ready: false, yaw: 0 });
}
