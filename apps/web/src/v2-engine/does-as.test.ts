// #11731: a creator's copy of a library thing does what its original does by itself: it turns, sways and sounds.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import * as THREE from 'three';
import type { StoredDef } from '@souls/world-compiler';
import { animate, hasMotion } from '../gen-mesh/motion.ts';
import { defSpecs } from '../gen-mesh/sound-plan.ts';
import { LIGHT, lightOn } from '../gen-mesh/light-on.ts';
import { standing } from '../camera/places.ts';
import { rideMotionDef } from '../gen-mesh/kits/ride-balloon.ts';
import { CreatorKinds, kindDef, shownState } from './creator-kinds.ts';
import { libraryDef } from './source/stream-scene.ts';
import { drawnState } from './world-state.ts';

type Rec = { kind: string; looks: { model?: string; like?: string; table?: Record<string, unknown>[]; shape: { shapes: Record<string, unknown>[] } } & Record<string, unknown>; state?: Record<string, Record<string, unknown>> } & Record<string, unknown>;
const KINDS = new URL('../../../../content/kinds/', import.meta.url);
const library = readdirSync(KINDS, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(new URL(f, KINDS), 'utf8')) as Rec)
  .filter((e) => e.owner !== 'place' && e.looks?.shape?.shapes?.length && libraryDef(e.kind)?.form === 'point');
/** What `god make --like <kind>` writes: the record under a name of its own, without the library's look, with `like`. */
const copyOf = (e: Rec, change: (r: Rec) => void = () => {}): Rec => {
  const { model: _m, ...looks } = structuredClone(e.looks), r = { ...structuredClone(e), kind: 'mine:thing', looks: { ...looks, like: e.kind } } as Rec;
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

/** `r` with a lamp of its own on a switch of its own. */
const withLamp = (r: Rec) => {
  r.state = { ...r.state, lamp: { n: 91, type: 'bool', default: false, audience: { rule: 'everyone' } } };
  r.looks.shape.shapes = [...r.looks.shape.shapes, { kind: 'sphere', at: [0, 2500, 900], r: 200, color: '#ffdd88', glow: 1000, role: 'light', pivot: [0, 2500, 900] }];
  r.looks.table = [...(r.looks.table ?? []), { part: 'light', field: 'lamp', do: 'glow', at: { false: 0, true: 1000 } }];
};
const fieldsOf = (r: Rec, now: Record<string, boolean>) => Object.fromEntries(Object.entries(now).map(([k, v]) => [Number(r.state![k].n), v ? 1n : 0n])) as never;

test('the light and the doing of a copy each follow their own switch', () => {
  const mill = copyOf(named('eden:windmill'), withLamp), d = drawn(mill);
  for (const lamp of [true, false]) {
    const s = shownState(fieldsOf(mill, { on: true, lamp }), d);
    assert.notDeepEqual(at(d.def, 0, s).slice(4), at(d.def, 1.5, s).slice(4), `the mill turns, its lamp ${lamp}`);
    assert.equal(lightOn(s), lamp);
    const still = shownState(fieldsOf(mill, { on: false, lamp }), d);
    assert.deepEqual(at(d.def, 0, still).slice(4), at(d.def, 1.5, still).slice(4), 'and stands when it is stopped');
    assert.equal(lightOn(still), lamp, 'its lamp as it was');
  }
  const boat = copyOf(named('eden:motorboat'), withLamp), b = drawn(boat);
  for (const running of [true, false]) for (const lamp of [true, false]) {
    const s = shownState(fieldsOf(boat, { running, lamp }), b);
    assert.deepEqual([s.on, lightOn(s)], [running, lamp], `engine ${running}, lamp ${lamp}`);
  }
});

test('a ride the world turns is not turned by the page\'s clock', () => {
  assert.equal(drawn(copyOf(named('eden:carousel'))).def.components.spin?.rpm, 0);
});

test('what lit before this lights as it did: a library thing with a lamp and a doing, a creator\'s own from before', () => {
  for (const on of [undefined, true, false]) for (const lit of [undefined, true, false]) {
    const s = { ...(on === undefined ? {} : { on }), ...(lit === undefined ? {} : { lit }) };
    assert.equal(lightOn(s), on !== false && lit !== false, JSON.stringify(s));
  }
  assert.equal(lightOn(undefined), true);
  const own = copyOf(named('eden:bench'), (r) => { delete r.looks.like; withLamp(r); }), d = drawn(own);
  assert.ok(d.def.components.lights?.length);
  for (const lamp of [true, false]) assert.equal(lightOn(shownState(fieldsOf(own, { lamp }), d)), lamp);
});

test('one that is silent until it is switched on is silent as a copy too', () => {
  const d = drawn(copyOf(named('mars:generator')));
  assert.equal((d.def.state as Record<string, { default?: unknown }>).on.default, false);
});

test('the camera takes a mill for lit by its lamp, not by its turning; a moment gone by tells its lamp too', () => {
  const mill = copyOf(named('eden:windmill'), (r) => { withLamp(r); delete (r.looks.shape as Record<string, unknown>).tags; }), d = drawn(mill), id = `${mill.kind}@1a2b3c4d5e6f7a8b`;
  const kinds = new CreatorKinds(() => '');
  kinds.apply([{ id: 'k', kind: 'souls:kind', parent: null, defines: id, entry: new TextEncoder().encode(JSON.stringify(mill)) }] as never, []);
  for (const lamp of [true, false]) {
    const fields = fieldsOf(mill, { on: true, lamp }), state = shownState(fields, d);
    const m = { entities: new Map([['a', { def: d.def.ref, in: { parent: 'world' }, state }]]), resolvedDef: () => d.def, worldPose: () => ({ x: 0, z: 0 }), footprint: () => [{ y0: 0, y1: 9 }] };
    assert.deepEqual(standing(m), [{ x: 0, z: 0, lit: lamp }]);
    const then = kinds.stateOf({ id: 'a', kind: id, parent: 'root', pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0], slot: null, fields } as never, { def: d.def.ref }, () => undefined);
    assert.deepEqual([then.on, then[LIGHT]], [true, lamp]);
  }
});

test('a boat\'s lamp is drawn shining with its engine off, and dark with it on when its own switch is off', () => {
  const boat = copyOf(named('eden:motorboat'), withLamp), d = drawn(boat);
  const glow = (running: boolean, lamp: boolean) => {
    const obj = new THREE.Group(), mesh = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ emissive: '#ffdd88', emissiveIntensity: 1 }));
    obj.add(mesh);
    animate(obj, { id: 'a', seed: 7, def: d.def.ref, in: { parent: 'world' }, state: shownState(fieldsOf(boat, { running, lamp }), d) } as never, d.def, 1.8e9, { y: 0, yaw: 0 });
    return (mesh.material as THREE.MeshStandardMaterial).emissiveIntensity > 0;
  };
  assert.deepEqual([glow(false, true), glow(true, true), glow(true, false), glow(false, false)], [true, true, false, false]);
});

test('a field a maker names `shines`, or any other word, is only a field: the light goes by its lamp', () => {
  for (const like of [false, true]) {
    const r = copyOf(named('eden:bench'), (x) => { if (!like) delete x.looks.like; withLamp(x); x.state!.shines = { n: 92, type: 'bool', default: false, audience: { rule: 'everyone' } }; }), d = drawn(r);
    for (const lamp of [true, false]) for (const shines of [true, false]) {
      const s = shownState(fieldsOf(r, { lamp, shines }), d);
      assert.deepEqual([lightOn(s), s.shines], [lamp, shines], `like ${like}, lamp ${lamp}, shines ${shines}`);
    }
  }
  assert.doesNotMatch(LIGHT, /^[a-z][a-z0-9_]*$/i, 'no field of a record can have the light\'s own key');
});
