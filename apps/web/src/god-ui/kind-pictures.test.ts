// #11506: the small pictures in Build's finder.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import * as THREE from 'three';
import { WorldModel, coreLibrary } from '@souls/world-compiler';
import { CreatorKinds, setHeldKinds } from '../v2-engine/creator-kinds.ts';
import { setKindEntries } from '../v2-engine/kind-entries.ts';
import { catalogueOf } from '../v2-engine/creator-catalogue.ts';
import { MaterialLib } from '../gen-mesh/materials.ts';
import { KindPictures, LIGHT_BYTES, RESTS_MS, aim, bake, build, lookOf } from './kind-pictures.ts';

const HASH = 'ab'.repeat(32), enc = new TextEncoder(), at = new URL('../../../../content/kinds/', import.meta.url);
type Entry = { kind: string; owner?: string; looks?: { shape?: { shapes?: unknown[] } }; geometry?: { parts?: unknown[] } };
const all = readdirSync(at, { recursive: true, encoding: 'utf8' }).filter((f) => f.endsWith('.json')).map((f) => JSON.parse(readFileSync(new URL(f, at), 'utf8')) as Entry);
const model = new WorldModel({ constants: { ground: 'land', extent: 350 }, seed: 'pictures' }); model.library = coreLibrary();
const full = (kind: string) => `${kind}@1220${HASH}`;
const run = <T>(g: Generator<void, T>): T => { for (;;) { const s = g.next(); if (s.done) return s.value; } };
// signs write their words on a canvas
const pen: unknown = new Proxy({}, { get: (_t, k) => (k === 'measureText' ? () => ({ width: 10 }) : k === 'createLinearGradient' || k === 'createRadialGradient' ? () => ({ addColorStop() {} }) : k === 'getImageData' || k === 'createImageData' ? (_a: number, _b: number, w = 1, h = 1) => ({ data: new Uint8ClampedArray(w * h * 4) }) : () => {}), set: () => true });
(globalThis as { document?: unknown }).document ??= { createElement: () => ({ getContext: () => pen, width: 1, height: 1 }) };
function page() { const kinds = new CreatorKinds(), end = setHeldKinds(kinds); setKindEntries(new Map(all.map((e) => [e.kind, enc.encode(JSON.stringify(e))]))); return { kinds, end }; }

test('every kind Build offers that has a look of its own gives faces to draw, none of the page’s own', () => {
  const { end } = page(), offered = catalogueOf(all.map((e) => full(e.kind)), all), lib = new MaterialLib(), empty: string[] = [], lost: string[] = []; let drawn = 0;
  try {
    for (const k of offered) {
      const look = lookOf(k.kind), e = all.find((x) => full(x.kind) === k.kind)!;
      if (!look) { if (e.looks?.shape?.shapes?.length) lost.push(k.name); continue; }
      if (look.def.make.kind === 'mesh') continue; // (its file is not here)
      const thing = run(build(look, model, lib)), b = thing && run(bake(thing));
      if (!b || b.box.isEmpty() || !(b.solid || b.clear || b.mapped.length)) { empty.push(k.name); continue; }
      drawn++;
      for (const g of [b.solid, b.clear, ...b.mapped.map((m) => m.geometry)]) if (g) { const p = g.attributes.position!.array; assert.ok(p.every(Number.isFinite), k.name); assert.equal(g.attributes.color!.count, p.length / 3); }
    }
    assert.deepEqual(lost, []); assert.deepEqual(empty, []); assert.ok(drawn >= 450, `${drawn} of ${offered.length}`);
  } finally { end(); }
});

test('a kind of the creator’s own is drawn the moment the stream shows its definition; one with no look keeps its name', () => {
  const { kinds, end } = page(), kind = 'yard:red_stool@1220' + 'cd'.repeat(32);
  try {
    assert.equal(lookOf(kind), null);
    const entry = enc.encode(JSON.stringify({ format: 'souls-entry/1', kind: 'yard:red_stool', owner: 'thing', geometry: { bounds_mm: [400, 500, 400], parts: [{ kind: 'box', at: [0, 250, 0], size: [400, 500, 400], color: '#ff0000' }] } }));
    kinds.apply([{ id: 'd.1', kind: 'souls:kind@1', parent: null, defines: kind, entry }] as never, []);
    const b = run(bake(run(build(lookOf(kind)!, model, new MaterialLib()))!)), c = b.solid!.attributes.color!;
    assert.ok(c.getX(0) > 0.8 && c.getY(0) < 0.1, 'red'); assert.ok(Math.abs(b.box.max.y - 0.5) < 0.02);
    assert.equal(lookOf(full('eden:handshake')), null);
  } finally { end(); }
});

test('the faces are laid together where they stand: copies, turned parts, what is hidden left out', () => {
  const g = new THREE.BoxGeometry(1, 1, 1), root = new THREE.Group(), many = new THREE.InstancedMesh(g, new THREE.MeshStandardMaterial({ color: '#00f' }), 2), glass = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.4 })), hidden = new THREE.Mesh(g, new THREE.MeshStandardMaterial());
  many.setMatrixAt(0, new THREE.Matrix4().makeTranslation(-3, 0, 0)); many.setMatrixAt(1, new THREE.Matrix4().makeTranslation(3, 0, 0)); glass.position.y = 2; glass.scale.y = 2; hidden.position.z = 9; hidden.visible = false;
  root.add(many, glass, hidden);
  const b = run(bake(root));
  assert.equal(b.solid!.attributes.position!.count, 72); assert.equal(b.clear!.attributes.position!.count, 36); assert.ok(Math.abs(b.clear!.attributes.color!.getW(0) - 0.4) < 1e-6);
  assert.deepEqual([b.box.min.toArray(), b.box.max.toArray()], [[-3.5, -0.5, -0.5], [3.5, 3, 0.5]]);
  assert.equal(g.attributes.position!.count, 24, 'the thing’s own geometry is as it was');
});

test('all of a thing is in the picture, whatever its shape', () => {
  for (const [w, h, d] of [[1, 1, 1], [0.02, 0.3, 0.02], [12, 0.2, 1], [3, 0.01, 3], [1, 30, 1]] as const) {
    const box = new THREE.Box3(new THREE.Vector3(-w / 2, 0, -d / 2), new THREE.Vector3(w / 2, h, d / 2)), cam = new THREE.PerspectiveCamera(24, 1, 0.01, 100); aim(cam, box);
    let most = 0; for (const x of [box.min.x, box.max.x]) for (const y of [0, h]) for (const z of [box.min.z, box.max.z]) { const p = new THREE.Vector3(x, y, z).project(cam); most = Math.max(most, Math.abs(p.x), Math.abs(p.y)); assert.ok(p.z > -1 && p.z < 1, 'between near and far'); }
    assert.ok(most <= 0.96 && most > 0.6, `${w} x ${h} x ${d}: ${most}`);
  }
});

/** The pictures with a clock and an idle moment of the test's own; `files`: the size of each model's file. */
function made(spare: number, files: Record<string, number | null> = {}) {
  let now = 0; const log: string[] = [], freed: string[] = [];
  const p = new KindPictures({ renderer: {} as never, model: () => model }, spare, { idle: async () => {}, now: () => now, studio: { warm: async () => {}, shoot: async () => new Uint8Array(4), dispose() {} }, encode: async () => `blob:${log.length}`, free: (u) => { freed.push(u); },
    size: async (sha) => files[sha] ?? null, model: async (def) => { log.push(def.name); return new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); } });
  return { p, log, freed, later: (ms: number) => { now += ms; }, done: async () => { for (let i = 0; i < 400; i++) await new Promise((r) => setImmediate(r)); } };
}
test('drawn are the kinds in view and a screen around it; on a phone no other is kept', async () => {
  const { end } = page(), [a, b, c] = ['eden:bench', 'eden:chair', 'eden:barrel'].map(full) as [string, string, string], t = made(0);
  try {
    t.p.want([a], [b]); await t.done();
    assert.ok(t.p.get(a)?.url); assert.ok(t.p.get(b)?.url); assert.equal(t.p.get(c), undefined);
    t.p.want([c], [b]); await t.done();
    assert.equal(t.p.get(a), undefined); assert.equal(t.freed.length, 1); assert.ok(t.p.get(b)?.url && t.p.get(c)?.url);
    t.p.want([full('eden:handshake')], []); await t.done(); assert.deepEqual(t.p.get(full('eden:handshake')), { none: true });
    const wide = made(1); wide.p.want([a], [b]); await wide.done(); wide.p.want([c], []); await wide.done(); assert.equal(wide.freed.length, 1); assert.ok(wide.p.get(b)?.url, 'the one seen last is kept');
  } finally { end(); }
});
test('a model’s file is fetched for a tile in view; a large one says its size until its tile has rested there', async () => {
  const { kinds, end } = page(), light = '1'.repeat(64), heavy = '2'.repeat(64), kind = (n: string) => `yard:${n}@1220${n === 'light' ? light : heavy}`;
  for (const [n, sha] of [['light', light], ['heavy', heavy]] as const) kinds.apply([{ id: `d.${n}`, kind: 'souls:kind@1', parent: null, defines: kind(n), entry: enc.encode(JSON.stringify({ format: 'souls-entry/1', kind: `yard:${n}`, owner: 'thing', geometry: { bounds_mm: [1000, 1000, 1000] }, looks: { model: `upload:1220${sha}` } })) }] as never, []);
  const t = made(9, { [light]: 1000, [heavy]: LIGHT_BYTES + 1 });
  try {
    t.p.want([], [kind('light'), kind('heavy')]); await t.done(); assert.equal(t.log.length, 0, 'only near: nothing is fetched');
    t.p.want([kind('light'), kind('heavy')], []); await t.done();
    assert.ok(t.p.get(kind('light'))?.url); assert.deepEqual(t.p.get(kind('heavy')), { bytes: LIGHT_BYTES + 1 }); assert.equal(t.log.length, 1);
    t.p.want([], [kind('heavy')]); t.later(RESTS_MS * 5); t.p.want([kind('heavy')], []); await t.done(); assert.equal(t.log.length, 1, 'it only scrolled by');
    t.later(RESTS_MS); t.p.want([kind('heavy')], []); await t.done(); assert.ok(t.p.get(kind('heavy'))?.url);
  } finally { end(); t.p.dispose(); }
});
test('a picture that fails is a name, and the next is drawn', async () => {
  const { end } = page(), t = made(9); let n = 0; const p = new KindPictures({ renderer: {} as never, model: () => model }, 9, { ...(t.p as unknown as { tools: object }).tools, encode: async () => { if (!n++) throw Error('lost'); return 'blob:x'; } });
  try { p.want(['eden:bench', 'eden:chair'].map(full), []); await t.done(); assert.deepEqual(p.get(full('eden:bench')), { none: true }); assert.ok(p.get(full('eden:chair'))?.url); } finally { end(); }
});
