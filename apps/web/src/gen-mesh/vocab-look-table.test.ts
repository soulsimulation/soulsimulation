// A role the def's looks table names is posed once, by the table; a role it does not name keeps the legacy state pose.
import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three';
import { applyLook, setLooksClock } from './vocab-look.ts';
import type { MeshCtx } from './registry.ts';

const part = (role: string) => { const m = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshStandardMaterial()); m.userData.role = role; return m; };
function draw(looks_table: unknown[] | undefined) {
  const root = new THREE.Group(), door = part('door'), lid = part('lid'); root.add(door, lid);
  const ctx = { def: { params: {}, state: { open: { type: 'bool', default: false } }, components: {} }, params: {},
    entity: { id: 'chest-1', state: { open: true } }, args: looks_table ? { looks_table } : {}, baked: { box: [1, 1, 1] } } as unknown as MeshCtx;
  applyLook(root, ctx);
  return { door, lid };
}
const deg = (r: number) => Math.round((r * 180) / Math.PI);

test('a role the looks table names is posed once, at the table\'s value; an unnamed role keeps the state pose', () => {
  // the table lifts the lid 50 degrees about x when open; it names no door
  const { door, lid } = draw([{ part: 'lid', field: 'open', do: 'rotate', axis: 'x', at: { true: -50000, false: 0 } }]);
  assert.equal(deg(lid.rotation.x), -50, 'the lid is at the table\'s 50 degrees only, not 108 + 50');
  assert.equal(deg(door.rotation.y), deg(-Math.PI * 0.48), 'the door, not in the table, swings as stateRoles has always drawn it');
});

test('with no looks table every legacy role keeps the state pose', () => {
  const { door, lid } = draw(undefined);
  assert.equal(deg(lid.rotation.x), deg(-Math.PI * 0.6));
  assert.equal(deg(door.rotation.y), deg(-Math.PI * 0.48));
});

test('a pick row\'s parts are the table\'s too', () => {
  const { door, lid } = draw([{ field: 'open', do: 'pick', at: { true: 'door', false: 'lid' } }]);
  assert.equal(door.rotation.y, 0, 'the door is shown by the pick, not swung by stateRoles');
  assert.equal(door.visible, true); assert.equal(lid.visible, false);
});

test('#8444: a row with over_us goes from the state the thing last drew to the new one over that time, from when the page has it', async () => {
  const table = [{ part: 'boom', field: 'low_end', do: 'rotate', axis: 'x', at: { end_1: -9000, end_2: 9000 }, over_us: 300000 }];
  const draw = (low_end: string, preview = false) => {
    const root = new THREE.Group(), boom = part('boom'), base = new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshStandardMaterial()); root.add(boom, base);
    applyLook(root, { def: { params: {}, state: { low_end: { type: 'enum', values: ['end_1', 'end_2'], default: 'end_1' } }, components: {} }, params: {},
      entity: { id: 'see-saw-8444', state: { low_end } }, args: { looks_table: table }, baked: { box: [1, 1, 1] }, preview } as unknown as MeshCtx);
    return { boom, base, frame: () => base.onBeforeRender(null as never, null as never, null as never, null as never, null as never, null as never) };
  };
  assert.equal(deg(draw('end_1').boom.rotation.x), -9, 'first drawn: where the state has it');
  const next = draw('end_2');
  assert.ok(next.boom.rotation.x < 0, 'the new picture starts where the last one was');
  await new Promise((r) => setTimeout(r, 360));
  next.frame();
  assert.equal(deg(next.boom.rotation.x), 9, 'and is at the new state once over_us has passed');
  assert.equal(deg(draw('end_2').boom.rotation.x), 9, 'the same state drawn again is not eased');
  // #10372: a picture of it at another moment stands in its own state at once, and today's does not ease from it
  assert.equal(deg(draw('end_1', true).boom.rotation.x), -9);
  assert.equal(deg(draw('end_2').boom.rotation.x), 9, 'nor from a picture of the past');
});

test('#11563: a slow part in a picture of the past is where it was at the moment shown, forwards and backwards', () => {
  const root = new THREE.Group(), gate = part('gate'); root.add(gate);
  const then = { prev: { open: false }, since: 5_000_000, place: [] as ((us: number) => void)[] };
  applyLook(root, { def: { params: {}, state: { open: { type: 'bool', default: false } }, components: {} }, params: {}, entity: { id: 'gate-11563', state: { open: true } }, preview: true, then,
    args: { looks_table: [{ part: 'gate', field: 'open', do: 'slide', axis: 'y', at: { true: 3000, false: 0 }, over_us: 24_000_000 }] }, baked: { box: [1, 1, 1] } } as unknown as MeshCtx);
  assert.equal(gate.position.y, 3, 'with no moment said: its state');
  const at = (s: number) => { for (const f of then.place) f(s * 1e6); return gate.position.y; };
  assert.deepEqual([5, 11, 17, 17, 29, 40, 11, 5, 4].map(at), [0, 0.75, 1.5, 1.5, 3, 3, 0.75, 0, 0]);
});

test('#11563: beside a value that runs by the world\'s time, a slow part of the past keeps its place, whatever the live thing under that id does', () => {
  const root = new THREE.Group(), gate = part('gate'), hand = part('hand'), post = part('post'); root.add(gate, hand, post);
  const table = [{ part: 'gate', field: 'open', do: 'slide', axis: 'y', at: { true: 3000, false: 0 }, over_us: 24_000_000 }, { part: 'hand', field: 'run', do: 'rotate', axis: 'z', range: [0, 360], to: [0, 360_000] }];
  const state = { open: true, run: { value: 0, set_us: 0, per_s: 6 } }, def = { params: {}, state: { open: { type: 'bool', default: false }, run: { type: 'int', default: 0, min: 0, max: 360 } }, components: {} };
  const ctx = (open: boolean, more: object) => ({ def, params: {}, entity: { id: 'gate-and-hand', state: { ...state, open } }, args: { looks_table: table }, baked: { box: [1, 1, 1] }, ...more }) as unknown as MeshCtx;
  let now = 0; setLooksClock(() => now);
  try {
    for (const open of [false, true]) { const live = new THREE.Group(); live.add(part('gate'), part('hand'), part('post')); applyLook(live, ctx(open, {})); } // the live one has just begun to open
    const then = { prev: { ...state, open: false }, since: 5_000_000, place: [] as ((us: number) => void)[] };
    applyLook(root, ctx(true, { preview: true, then }));
    const at = (s: number) => { now = s * 1e6; for (const f of then.place) f(now); post.onBeforeRender(...([] as unknown as Parameters<typeof post.onBeforeRender>)); return [gate.position.y, Math.abs(deg(hand.rotation.z))]; };
    assert.deepEqual([5, 11, 17, 11].map(at), [[0, 30], [0.75, 66], [1.5, 102], [0.75, 66]]);
  } finally { setLooksClock(() => null); }
});
