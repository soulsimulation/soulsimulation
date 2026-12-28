// #11731: a creator's copy of a library thing does what its original does by itself: it turns, sways and sounds.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import * as THREE from 'three';
import type { StoredDef } from '@souls/world-compiler';
import { animate, hasMotion } from '../gen-mesh/motion.ts';
import { defSpecs } from '../gen-mesh/sound-plan.ts';
import { rideMotionDef } from '../gen-mesh/kits/ride-balloon.ts';
import { kindDef, shownState } from './creator-kinds.ts';
import { libraryDef } from './source/stream-scene.ts';
import { drawnState } from './world-state.ts';

type Rec = { kind: string; looks: { model?: string; like?: string; table?: Record<string, unknown>[]; shape: { shapes: Record<string, unknown>[] } } & Record<string, unknown>; state?: Record<string, Record<string, unknown>> } & Record<string, unknown>;
const KINDS = new URL('../../../../content/kinds/', import.meta.url);
const library = readdirSync(KINDS, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(new URL(f, KINDS), 'utf8')) as Rec)
  .filter((e) => e.owner !== 'place' && e.looks?.shape?.shapes?.length && libraryDef(e.kind)?.form === 'point');
/** What `god make --like <kind>` writes: the record under a name of its own, without the library's look, with `like`. */
const copyOf = (e: Rec, change: (r: Rec) => void = () => {}): Rec => {
  const { model: _m, ...looks } = structuredClone(e.looks), r = { ...structuredClone(e), kind: `mine:copy_${e.kind.split(':')[1]}`, looks: { ...looks, like: e.kind } } as Rec;
  change(r);
  return r;
};
const drawn = (r: Rec) => kindDef(`${r.kind}@1a2b3c4d5e6f7a8b`, new TextEncoder().encode(JSON.stringify(r)))!;
const named = (name: string) => library.find((e) => e.kind === name)!;
/** How `def` stands and has its parts turned at `t`, in a state. */
function at(def: StoredDef, t: number, state?: Record<string, unknown>) {
  const obj = new THREE.Group(), part = def.components.spin?.role ? new THREE.Group() : null;
  if (part) { part.name = `role:${def.components.spin!.role}`; obj.add(part); }
  animate(obj, { id: 'a', seed: 7, def: def.ref, in: { parent: 'world' }, ...(state ? { state } : {}) } as never, def, 1.8e9 + t, { y: 0, yaw: 0 });
  return [obj.position.y, ...obj.rotation.toArray().slice(0, 3), ...(part ? part.rotation.toArray().slice(0, 3) : [])].map((v) => Math.round(Number(v) * 1e6));
}

test('every library thing with shapes of its own: its copy moves as it does and makes its sounds', () => {
  assert.ok(library.length > 150, `${library.length} kinds`);
  const lost: string[] = [];
  let moving = 0, sounding = 0;
  for (const e of library) {
    const was = rideMotionDef(libraryDef(e.kind)!), d = drawn(copyOf(e)), own = new Set((e.looks.table ?? []).filter((r) => r.do === 'rotate').map((r) => r.part));
    const { spin, sway, hover, route, swing } = was.components, turns = spin && !own.has(spin.role);
    if (turns || sway || hover || route || swing) moving++;
    if (turns && !e.looks.shape.shapes.some((s) => s.role === spin.role)) lost.push(`${e.kind}: no part ${spin.role}`);
    for (const [k, v] of Object.entries({ spin: turns ? spin : undefined, sway, hover, route, swing })) if (v && JSON.stringify((d.def.components as Record<string, unknown>)[k]) !== JSON.stringify(v)) lost.push(`${e.kind}: ${k}`);
    const heard = defSpecs(was), kinds = (h: ReturnType<typeof defSpecs>) => new Set([...h.own, ...h.implied].map((s) => s.kind)), has = kinds(defSpecs(d.def));
    if (heard.own.length) sounding++;
    if (heard.own.length) for (const k of kinds(heard)) if (!has.has(k)) lost.push(`${e.kind}: sound ${k}`);
  }
  assert.deepEqual(lost, []);
  assert.ok(moving >= 10 && sounding >= 10, `${moving} that move, ${sounding} that sound`);
});

test('a copied mill turns as fast as the library\'s beside it, and stands when it is stopped; so does one made without its name', () => {
  const mill = named('eden:windmill'), was = libraryDef(mill.kind)!, d = drawn(copyOf(mill));
  assert.ok(hasMotion(d.def));
  for (const t of [0, 1.5, 4]) assert.deepEqual(at(d.def, t), at(was, t));
  assert.notDeepEqual(at(d.def, 0), at(d.def, 1.5), 'it turns');
  assert.deepEqual(at(d.def, 0, { on: false }), at(d.def, 1.5, { on: false }));
  const before = drawn(copyOf(mill, (r) => { delete r.looks.like; }));
  assert.equal(before.def.components.spin, undefined, 'one made before the word stays as it is');
});

test('one that is no mill: a flag sways, and a balloon of rides does not hang in the air', () => {
  const flag = drawn(copyOf(named('eden:flagpole'))).def;
  assert.deepEqual(at(flag, 2), at(libraryDef('eden:flagpole')!, 2));
  assert.notDeepEqual(at(flag, 0), at(flag, 1));
  const balloon = drawn(copyOf(named('eden:balloon'))).def;
  assert.equal(balloon.components.hover, undefined);
  assert.deepEqual(at(balloon, 2), at(rideMotionDef(libraryDef('eden:balloon')!), 2));
});

test('what its maker changed counts: no sails, no turning; a turn of its own record\'s, only that one', () => {
  const mill = named('eden:windmill');
  const bare = drawn(copyOf(mill, (r) => { r.looks.shape.shapes = r.looks.shape.shapes.filter((s) => s.role !== 'blade'); }));
  assert.equal(bare.def.components.spin, undefined);
  const own = drawn(copyOf(mill, (r) => { r.state = { ...r.state, turn: { n: 90, type: 'int', min: 0, max: 360, default: 0, audience: { rule: 'everyone' } } }; r.looks.table = [...(r.looks.table ?? []), { part: 'blade', field: 'turn', do: 'rotate', axis: 'z', from: [0, 360], to: [0, 360000] }]; }));
  assert.equal(own.def.components.spin, undefined);
});

test('a sound its record says is heard once, and one that follows a switch follows the copy\'s own', () => {
  const mill = defSpecs(drawn(copyOf(named('eden:windmill'))).def).own.filter((s) => s.kind === 'creak');
  assert.equal(mill.length, 1);
  const boat = named('eden:motorboat'), was = libraryDef(boat.kind)!, d = drawn(copyOf(boat)), n = Number(boat.state!.running.n);
  for (const on of [true, false]) {
    const state = shownState({ [n]: on ? 1n : 0n } as never, d);
    assert.equal(state.on, drawnState({ running: on }, was as never).on, `running ${on}`);
    assert.equal(state.on, on);
  }
});

test('a name that is no library thing\'s changes nothing', () => {
  const mill = named('eden:windmill');
  for (const like of ['mine:windmill', 'eden:no_such_thing', 'windmill', 7, null]) {
    const d = drawn(copyOf(mill, (r) => { (r.looks as Record<string, unknown>).like = like; }));
    assert.deepEqual([d.def.components.spin, d.def.components.sound], [undefined, undefined], String(like));
  }
});
