// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/WorldEntityLayer.past-ride.test.ts
// #12178: a ride of a past moment is the one that stood there then, turned as its riders are, whether it still stands, was taken away or
// exchanged since: the real layer with the page's work on the past, and the world's history read as the page reads it.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import * as THREE from 'three';
import { WorldModel, coreLibrary, type Entity } from '@souls/world-compiler';
import { sampleTake } from '../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
import { arrivalMark } from './arrival-marks.ts';
import { CarriedParts } from './v2-engine/take-parts.ts';
import { coursePlaces, coursesOver } from './v2-engine/course-samples.ts';
import { V2Bridge } from './v2-engine/bridge.ts';
import { layerId } from './v2-engine/entity-id.ts';
import { setV2History, V2History } from './v2-engine/history.ts';
import type { Seeked } from './v2-engine/history-worker.ts';
import { setKindEntries } from './v2-engine/kind-entries.ts';
import { seatTurnAt, seatTurnEntities, setSeatTurns } from './v2-engine/seat-turns.ts';
import type { NodeRec } from './v2-engine/source/source.ts';
import { TICK_US, TICKS } from './v2-engine/takes.ts';
import { picturesOf, ThingsPast, type ThenHost } from './v2-engine/things-then.ts';

arrivalMark('card-done'); // the page stands: what is drawn moves
const Q = 2 ** 30, T0 = 1_000_000_000_000, MINUTE = 60_000_000, X = 40, rot = [Q, 0, 0, 0];
type V3 = [number, number, number];
type Inner = { model: WorldModel; draw(e: Entity, ease: boolean): void; now: number; seq: number; seatTurn(id: string, turn: unknown): void };
const bytes = (name: string) => new Uint8Array(readFileSync(new URL(`../../../content/kinds/rides/${name}.json`, import.meta.url)));

/** A world in which ride `was` stood and `is` stands today (null: none), with somebody in the seat `slot` of the first. `round`: how far its
 *  ring has gone at world µs t; today's has gone 1 rad further. */
async function page(name: string, part: string, axis: 'y' | 'z', slot: number, was: string, is: string | null) {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./gen-mesh/index.ts', import.meta.url).href;
  const hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
  const { WorldEntityLayer } = await import('./WorldEntityLayer.ts').finally(() => hook.deregister()); await import('./gen-mesh/kit.mesh.ts');
  const entry = bytes(name), e = JSON.parse(new TextDecoder().decode(entry)) as { kind: string; slots: Record<string, { at_mm: V3 }>; ride: { seats: string[] } };
  setKindEntries(new Map([[e.kind, entry]]));
  const rests = e.ride.seats.map((s) => e.slots[s].at_mm), hub = rests.reduce<number[]>((a, r) => a.map((v, i) => v + r[i] / rests.length), [0, 0, 0]), turn = new THREE.Vector3(0, +(axis === 'y'), +(axis === 'z'));
  const on = (k: number, a: number) => new THREE.Vector3(...rests[k].map((v, i) => v - hub[i]) as V3).applyAxisAngle(turn, a).add(new THREE.Vector3(...hub as V3));
  const round = (t: number, id: string) => .4 + (t - T0) / 1e6 * .02 + (id === was ? 0 : 1);
  const root = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null }, kind = { ...root, id: 'k.1', kind: 'souls:kind@1', parent: 'w.0', defines: `${e.kind}@1`, entry };
  // each ring's seats are on courses that name the ring and the seat
  const ride = (id: string) => ({ ...root, id, kind: `${e.kind}@1`, parent: 'w.0', pos: [X * 1e6, 0, 0], slots: rests.map((p, i) => [i + 1, ...p, 0, 1]), seats: Object.fromEntries(rests.map((_, i) => [i + 1, new Uint8Array([id === was ? 0 : 1, i])])) });
  const courseAt = ((f: Uint8Array, t: bigint) => [...on(f[1], round(Number(t), f[0] ? '' : was)).toArray().map((v) => BigInt(Math.round(v * 1000))), 0n, 0n, 0n]) as never;
  const rider = { ...root, id: 'b.7', kind: 'souls:body@1', parent: was, slot, at: T0, soul: 'soul-abc-7', name: 'Ada' };
  const then = [root, kind, ride(was), rider] as never[], now = [root, kind, ...(is ? [ride(is)] : [])] as unknown as NodeRec[], today = new Map(now.map((n) => [n.id, n]));
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: MINUTE, next: null, nodes: then, samples: [], timeline: { from: T0, transitions: [] }, courses: coursesOver(courseAt, then, [], T0, T0 + MINUTE) } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent)); }, terminate() {} };
  const h = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }, undefined, new CarriedParts({ apply: () => {} } as never)); h.things = new ThingsPast(() => today); setV2History(h);
  // today's own ring, as the live copy has it
  const L0 = T0 + 600_000_000, live = new V2Bridge({ rulesVersion: 'test/1' }); live.receive({ t: 'snapshot', s: { nodes: now, removed: [] } } as never);
  for (let n = 0; n < 4; n++) { const from = L0 + n * 500_000, to = from + 500_000; live.receive({ t: 'part', p: { number: n, from, to, nodes: [], removed: [], samples: [], courses: coursePlaces(courseAt, now.filter((x) => x.seats) as never, from, to) } } as never); }
  setSeatTurns({ at: (id, t) => live.seatTurn(id, t), entities: () => live.ringsHeld().map((r) => r.entity) }); // as the live page has it
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as Inner, model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'ride' }); model.library = coreLibrary();
  inner.model = model; layer.active = true; inner.seq = 10; inner.now = 1000;
  const scene = new THREE.Scene(); scene.add(layer.group);
  if (is) for (const { e, defs } of picturesOf(new Set([is]), today, new Map(), model as never).values()) { for (const d of defs) { model.defs.set(`sha:${d.hash}`, d); model.defs.set(d.ref, d); } model.entities.set(e.id, e); inner.draw(e, false); }
  const from = (T0 + 10_000_000) / TICK_US, got = await h.chunks(from, from + 12 * TICKS, 12);
  const L = layer as unknown as ThenHost & { pastThings(o: object, upTo: number): void };
  /** One picture of the page at world µs `t`, as LiveWorld makes it: the turns of the rings, then the things of then, then its own step. */
  const picture = (t: number, past: boolean) => {
    inner.now += 16; for (const id of seatTurnEntities()) inner.seatTurn(id, seatTurnAt(id, t));
    L.pastThings(h.things!.at(past ? t : null, L, past ? h.carry(t) : null, {}, {}, () => 0), h.things!.upTo); layer.update(.016, inner.now); scene.updateMatrixWorld(true);
  };
  /** How far the rider's seat, as each ring that is seen has it, is from where the world has the seats of ring `id`, m. */
  const off = (t: number, id: string) => {
    const out: number[] = []; layer.group.traverse((o) => { if (o.userData.role !== part) return; for (let p: THREE.Object3D | null = o; p; p = p.parent) if (!p.visible) return; out.push(on(slot - 1, o.rotation[axis]).distanceTo(on(slot - 1, round(t, id))) / 1000); });
    return out;
  };
  return { picture, off, L0, today: is && layerId(today.get(is) as never), end: () => { setV2History(null); setSeatTurns(null); setKindEntries(new Map()); } };
}

for (const [what, name, part, axis, slot] of [['a big wheel', 'big_wheel', 'wheel', 'z', 5], ['a merry-go-round', 'carousel', 'wheel', 'y', 2]] as const) for (const [since, is] of [['taken away since', null], ['exchanged since', 'w.9']] as const)
  test(`${what} ${since}: looking back, it is turned as its riders are, from the first picture on; and today's as today`, async () => {
    const p = await page(name, part, axis, slot, 'w.5', is), live = (when: string) => {
      const t = p.L0 + 1_000_000; for (let k = 0; k < 20; k++) p.picture(t + k * TICK_US, false);
      const off = p.off(t + 19 * TICK_US, 'w.9'); assert.equal(off.length, is ? 1 : 0, `${when}: today's own is seen, and no other`); for (const m of off) assert.ok(m < .03, `${when}: ${m.toFixed(2)} m off`);
      assert.deepEqual(seatTurnEntities(), is ? [p.today] : [], `${when}: only today's rings are asked for`);
    };
    try {
      live('before'); let seen = 0;
      for (let k = 0; k < 60; k++) { const t = T0 + 12_000_000 + k * TICK_US; p.picture(t, true); const off = p.off(t, 'w.5'); if (!off.length) continue; seen++; assert.equal(off.length, 1, `picture ${k}: one ring is seen`); assert.ok(off[0] < .03, `picture ${k}: the seat is drawn ${off[0].toFixed(2)} m from its rider`); }
      assert.ok(seen > 40, `drawn in ${seen} pictures of 60`);
      live('back');
    } finally { p.end(); }
  });
