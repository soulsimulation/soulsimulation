// A stretch of a busy Eden for the page's 200 ms step (picture-hands.ts `wireHands`): the world of the committed
// template, as the stream gives it, with some things of creators' kinds; `souls` Souls who walk, take things, set them
// down and switch lamps. Made by rule from a seed, so two copies of the code play the very same one. Used by
// step-cost.test.ts and tools/bench/page-step/step.mjs; no page loads it.
import { readdirSync, readFileSync } from 'node:fs';
import { WorldModel, applyBatch, coreLibrary, correctKitDefines, type Entity } from '@souls/world-compiler';
import type { CreatorKinds as Kinds } from './creator-kinds.ts';
import type { WorldState as World } from './world-state.ts';
import type { NodeRec } from './source/source.ts';

export type Pieces = { kinds: Kinds; world: World; parts: import('./take-parts.ts').CarriedParts; edges: import('./world-state.ts').EdgeLog };
type V3 = [number, number, number];
type Q4 = [number, number, number, number];
type Layer = { model: WorldModel; seq: number };
type Diff = { seq: number; diff: { upserts: Entity[]; removes: string[]; defs: { ref: string; hash: string }[]; world?: object } };

const ROOT = new URL('../../../../', import.meta.url), Q = 2 ** 30, T0 = 1_000_000_000_000, PART_US = 1_000_000;
const read = (path: string) => JSON.parse(readFileSync(new URL(path, ROOT), 'utf8'));
const um = (v: number) => Math.round(v * 1e6);
const turn = (yaw: number): Q4 => [Math.round(Math.cos(yaw / 2) * Q), 0, Math.round(Math.sin(yaw / 2) * Q), 0];
/** A small seeded sequence of numbers in [0, 1). */
const dice = (seed: number) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };

/** A committed template's world as the entity layer holds it. */
export function edenModel(template = 'eden-2026'): WorldModel {
  const g = read(`worlds/templates/${template}.json`);
  const m = new WorldModel({ constants: { ground: 'land', extent: 1000, ...g.constants }, seed: 'step-stretch' });
  m.library = coreLibrary();
  let tick = 1;
  const apply = (batch: unknown) => { const r = applyBatch(m, batch as never, 'genesis', tick++, { trusted: true }); if (!r.result.accepted) throw new Error(JSON.stringify(r.result).slice(0, 400)); };
  if (g.state) apply({ ops: [{ op: 'world', state: g.state }], group: 'genesis' });
  for (const b of g.batches) apply(correctKitDefines({ ops: b.ops, group: b.group ?? 'genesis' }).batch);
  return m;
}

/** The content kinds' entries with a shape or bounds, by kind: whole, and as the page's build gives them to it. */
export function contentKinds() {
  const all: Record<string, Record<string, unknown>> = {}, bounds: Record<string, number[]> = {}, looks: Record<string, unknown> = {}, state: Record<string, Record<string, unknown[]>> = {};
  for (const family of readdirSync(new URL('content/kinds/', ROOT))) for (const f of readdirSync(new URL(`content/kinds/${family}/`, ROOT)).sort()) {
    if (!f.endsWith('.json')) continue;
    const e = read(`content/kinds/${family}/${f}`);
    if (typeof e.kind !== 'string' || e.owner !== 'thing' || !Array.isArray(e.geometry?.bounds_mm)) continue;
    all[e.kind] = e; bounds[e.kind] = e.geometry.bounds_mm;
    for (const [k, f] of Object.entries((e.state ?? {}) as Record<string, { n?: unknown; type?: string; default?: unknown; values?: unknown }>)) if (typeof f?.n === 'number' && ['bool', 'int', 'enum'].includes(f.type ?? ''))
      (state[e.kind] ??= {})[k] = [f.n, f.type, typeof f.default === 'boolean' ? Number(f.default) : f.default ?? null, ...(Array.isArray(f.values) ? [f.values] : [])];
    if (Array.isArray(e.looks?.shape?.shapes)) looks[e.kind] = { format: 'souls-entry/1', kind: e.kind, state: e.state ?? {}, geometry: { bounds_mm: e.geometry.bounds_mm }, ...(e.links ? { links: e.links } : {}), looks: { shape: e.looks.shape, ...(e.looks.table ? { table: e.looks.table } : {}) } };
  }
  return { all, bounds, looks, state };
}

/** The template's things as the stream's nodes, a building's rooms, floors and windows as frames of their own. */
export function edenNodes(m: WorldModel): NodeRec[] {
  const out: NodeRec[] = [{ id: 'w.0', kind: 'eden:world@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null },
    { id: 'w.1', kind: 'eden:ground@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, tileSize: 16000, tiles: [], defBodies: [] }];
  let n = 2;
  for (const e of m.entities.values()) {
    const d = m.resolvedDef(e.def)!, w = m.worldPose(e), id = `w.${n++}`, name = d.name.replace(/^core-/, '').replace(/^.*\//, '').replace(/^eden-/, '').replace(/-/g, '_');
    out.push({ id, kind: `eden:${name}@1`, parent: 'w.0', slot: null, pos: [um(w.x), um(w.y), um(w.z)], rot: turn(w.yaw), at: null, origin: e.id, def: d.ref, slots: [[1, 0, 450, 0, 0, 1]],
      ...(e.shape && 'path' in e.shape && e.shape.path ? { line: e.shape.path.map(([x, z]) => [Math.round(x * 1000), Math.round(z * 1000)]) } : {}) });
    const frames = /cottage|hall|tower|barn|cafe|house/.test(name) && !/bird|dog/.test(name) ? ['floor', 'floor', 'room', 'room', 'room', ...Array(12).fill('window')] : [];
    frames.forEach((f, k) => out.push({ id: `w.${n++}`, kind: `eden:${f}@1`, parent: id, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, origin: `${e.id}/${f}-${k}` }));
  }
  return out;
}

export type Stretch = { souls: number; first: { nodes: NodeRec[]; removed: string[] }; parts: object[] };

/** `seconds` of the world with `souls` Souls: the first copy, then a part for each second. */
export function stretch(m: WorldModel, souls: number, seconds: number, seed = 1): Stretch {
  const roll = dice(seed), { all } = contentKinds(), enc = new TextEncoder(), nodes = edenNodes(m), at = (k: number) => T0 + Math.round(k * PART_US);
  const node = (id: string, kind: string, pos: V3, extra: Partial<NodeRec> = {}): NodeRec => ({ id, kind, parent: 'w.0', slot: null, pos, rot: [Q, 0, 0, 0], at: null, ...extra });
  const light = nodes.filter((n) => /lamp|campfire/.test(n.kind) && n.origin), small = nodes.filter((n) => /:(chair|stool|crate|basket|bench)@/.test(n.kind) && n.origin);
  const entry = (kind: string, tint: string) => enc.encode(JSON.stringify({ format: 'souls-entry/1', kind, owner: 'thing', state: { lit: { n: 6, type: 'bool', default: false } },
    geometry: { bounds_mm: [120, 75, 120], parts: [{ kind: 'box', at: [0, 37, 0], size: [120, 75, 120], tint: 'crust' }], palette: { crust: tint } }, points: { grip: { role: 'grip', at_mm: [0, 40, 0] } } }));
  // things creators made (a few placed live, whose record has no slot points: take-parts.ts W4): three kinds of their own, and some of the content's
  const made: NodeRec[] = ['a', 'b', 'c'].map((k, i) => node(`k.${i}`, 'souls:kind@1', [0, 0, 0], { parent: null, defines: `maker:${k}@1`, entry: entry(`maker:${k}`, `#c0${i}040`) }));
  for (let i = 0; i < 150; i++) made.push(node(`c.${i}`, `maker:${'abc'[i % 3]}${i % 5 ? '@1' : ''}`, [um(roll() * 200 - 100), 0, um(roll() * 200 - 100)], { rot: turn(roll() * 6) }));
  Object.keys(all).sort().forEach((kind, i) => { const [x, y, z] = (all[kind].geometry as { bounds_mm: number[] }).bounds_mm; made.push(node(`d.${i}`, `${kind}@1`, [um(roll() * 200 - 100), 0, um(roll() * 200 - 100)], { solids: [[0, 0, x / 2, z / 2, 0, 0, y]], ...(i % 100 ? { slots: [[1, 0, y, 0, 0, 1]] } : {}), ...(i % 9 ? {} : { tint: [['tint:whole', 0x336699]] as [string, number][] }) })); });
  const body = (i: number, p: V3, t: number): NodeRec => node(`b.${i}`, 'souls:body@1', p, { soul: `soul-${i}`, name: `Soul ${i}`, at: t });
  const where = Array.from({ length: souls }, (): V3 => [um(roll() * 300 - 150), 0, um(roll() * 300 - 150)]);
  const holds: (NodeRec | null)[] = where.map(() => null), now = new Map([...nodes, ...made].map((n) => [n.id, n]));
  const first = { nodes: [...nodes, ...made, ...where.map((p, i) => body(i, p, T0))], removed: [] };
  const loose = [...small, ...made.filter((n) => n.id.startsWith('c.'))].map((n) => n.id), taken = new Set<string>(), parts: object[] = [];
  let fresh = 0;
  for (let k = 0; k < seconds; k++) {
    const changed = new Map<string, NodeRec>(), removed: string[] = [], carryChanges: object[] = [], samples: unknown[] = [];
    const put = (n: NodeRec, t: number) => { now.set(n.id, n); changed.set(n.id, n); carryChanges.push({ at: t, node: n.id, pose: { parent: n.parent, slot: n.slot, pos: n.pos, rot: n.rot } }); };
    for (let i = 0; i < souls; i++) {
      if (roll() < 0.6) { // walks
        const p = where[i], to: V3 = [p[0] + um(roll() * 2 - 1), 0, p[2] + um(roll() * 2 - 1)];
        for (let s = 0; s < 4; s++) samples.push([`b.${i}`, 'w.0', null, at(k + s / 4), ...[0, 1, 2].map((a) => Math.round(p[a] + (to[a] - p[a]) * s / 4))]);
        where[i] = to; changed.set(`b.${i}`, body(i, to, at(k + 1)));
      }
      const held = holds[i], act = roll(), t = at(k + 0.1 + roll() * 0.8);
      if (!held && act < 0.08) { // takes a thing: one of the world's own, or a creator's
        const id = loose[Math.floor(roll() * loose.length)];
        if (taken.has(id)) continue;
        taken.add(id); holds[i] = { ...now.get(id)!, parent: `b.${i}`, slot: 5, pos: [0, 0, 100_000] }; put(holds[i]!, t);
      } else if (held && act < 0.2) { // sets it down where it stands
        put({ ...now.get(held.id)!, parent: 'w.0', slot: null, pos: [...where[i]], rot: turn(roll() * 6) }, t); taken.delete(held.id); holds[i] = null;
      } else if (act > 0.97 && light.length) { // switches a lamp, or lights a fire
        const l = now.get(light[Math.floor(roll() * light.length)].id)!, n = { ...l, fields: { ...l.fields, 28: roll() < 0.5 ? 1 : 0 } };
        now.set(n.id, n); changed.set(n.id, n);
      }
    }
    if (k % 3 === 1) { const n = node(`n.${fresh++}`, `maker:${'abc'[k % 3]}@1`, [um(roll() * 50), 0, um(roll() * 50)]); now.set(n.id, n); changed.set(n.id, n); } // a creator adds one
    if (k % 5 === 4) { const id = `c.${Math.floor(roll() * 150)}`; if (now.has(id) && !taken.has(id) && !changed.has(id)) { now.delete(id); taken.add(id); removed.push(id); } } // and takes one away
    if (k % 7 === 3) { const c = now.get(`d.${k}`)!, n = { ...c, tint: [['tint:whole', Math.floor(roll() * 0xffffff)]] as [string, number][] }; now.set(n.id, n); changed.set(n.id, n); }
    if (k === Math.floor(seconds / 2)) { const n = { ...now.get('k.0')!, id: 'k.8', defines: 'maker:a@2', entry: entry('maker:a', '#20a0f0') }; now.set(n.id, n); changed.set(n.id, n); } // a kind is made anew: things that name it plainly are of the new one
    // the stream names the world's own frame as changed in most parts of a busy world, though nothing in its record is other
    if (carryChanges.length) changed.set('w.0', structuredClone(now.get('w.0')!));
    parts.push({ number: k, from: at(k), to: at(k + 1), hash: null, samples, removed, nodes: [...changed.values()], carryChanges });
  }
  return { souls, first, parts };
}

/** The entity layer, as far as the step sees it: its model and sequence, and each diff applied as WorldEntityLayer does. */
export function plainLayer(model: WorldModel) {
  const layer: Layer & { take(log: readonly unknown[]): void; put(d: Diff, seq: number): void } = { model, seq: 1,
    put(d, seq) {
      layer.seq = seq;
      for (const def of d.diff.defs) { model.defs.set(`sha:${def.hash}`, def as never); model.defs.set(def.ref, def as never); }
      for (const id of d.diff.removes) model.delete(id);
      for (const e of d.diff.upserts) { if (model.entities.has(e.id)) model.delete(e.id); model.insert(e); }
      if (d.diff.world) model.state = { ...model.state, ...d.diff.world } as WorldModel['state'];
    },
    take(log) { for (const d of log as Diff[]) if (typeof d.seq === 'number' && d.seq > layer.seq) layer.put(d, d.seq); } };
  return layer;
}
