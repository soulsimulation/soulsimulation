// The pictures of Explore's cards are drawn with the world's own renderer while somebody may click. The page never waits for
// the graphics card (a busy one kept it for seconds: clicks in the open window waited), and a picture whose card is no longer
// shown is given up at once.
import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import {WorldPlacePreviews} from '../src/places/WorldPlacePreviews.ts';

const PLACE = {label: 'P', p: [20, 6, 20], target: [10, 2, 10], radius: 6} as const;
function drawing(onTurn: () => void = () => {}, world: THREE.Scene | null = null) {
  let turn = 0, target: unknown = null; const log: string[] = [];
  const v = new THREE.Vector4(), c = new THREE.Color(), width = () => (target as THREE.WebGLRenderTarget | null)?.width;
  const known: Record<string, unknown> = {autoClear: true, shadowMap: {autoUpdate: true, needsUpdate: false},
    getRenderTarget: () => target, setRenderTarget: (t: unknown) => { target = t; }, getViewport: (x: THREE.Vector4) => x.copy(v), getScissor: (x: THREE.Vector4) => x.copy(v),
    getScissorTest: () => false, getClearColor: (x: THREE.Color) => x.copy(c), getClearAlpha: () => 1, compileAsync: async () => { log.push(`compile:0:${turn}`); },
    render: () => { log.push(`render:${width()}:${turn}`); },
    readRenderTargetPixels: (t: THREE.WebGLRenderTarget, _x: number, _y: number, _w: number, _h: number, out: Uint8Array) => { out.fill(255); log.push(`wait:${t.width}:${turn}`); },
    readRenderTargetPixelsAsync: async (t: THREE.WebGLRenderTarget, _x: number, _y: number, _w: number, _h: number, out: Uint8Array) => { log.push(`copy:${t.width}:${turn}`); await null; out.fill(255); return out; }};
  const renderer = new Proxy(known, {get: (o, k) => (k in o ? o[k as string] : () => {})}) as unknown as THREE.WebGLRenderer;
  const box = new THREE.Mesh(new THREE.BoxGeometry(4, 4, 4), new THREE.MeshBasicMaterial()); box.position.set(10, 2, 10);
  const previews = new WorldPlacePreviews(renderer, () => [box], () => world);
  (previews as unknown as {pacer: unknown}).pacer = {turn: async (alive: () => boolean) => { if (!alive()) return false; turn++; onTurn(); return true; }, done() {}};
  return {log, turns: () => turn, draw: (id: string, wanted?: () => boolean) => previews.captureLocation({id, regionId: id, ...PLACE}, 'k', wanted).catch(() => null)};
}

test('a place picture is drawn without the page ever waiting for the graphics card', async () => {
  const d = drawing(); await d.draw('p');
  const widths = d.log.map((l) => +l.split(':')[1]), W = Math.max(...widths);
  assert.ok(d.log.some((l) => l.startsWith(`render:${W}:`)) && d.log.some((l) => l.startsWith(`copy:${W}:`)), `the picture was drawn and copied: ${d.log.join(' ')}`);
  assert.deepEqual(d.log.filter((l) => l.startsWith('wait:')), [], 'no read that stands still until the card is done');
});

test('a card scrolled past, or a closed window, ends its picture at the next step, and those waiting are never begun', async () => {
  let shown = true; const d = drawing(() => { shown = false; });
  const pictures = Array.from({length: 40}, (_, i) => d.draw(`p${i}`, () => shown));
  assert.deepEqual([...new Set(await Promise.all(pictures))], [null]);
  assert.equal(d.turns(), 1, 'one step was under way; the other 39 places take no time at all');
});

test('a card that comes back gets its picture, and one of two cards still shown is enough', async () => {
  let first = false; const d = drawing(), gone = d.draw('p', () => first);
  assert.equal(await gone, null); assert.equal(d.turns(), 0);
  first = true; await Promise.all([d.draw('p', () => false), d.draw('p', () => first)]);
  assert.ok(d.log.some((l) => l.startsWith('copy:')), 'drawn for the one that shows it');
});

test('what the first picture prepared is kept when its card is scrolled past: the next card goes on from there', async () => {
  const world = new THREE.Scene(); for (let i = 0; i < 100; i++) world.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial()));
  let left = 3; const d = drawing(() => { left--; }, world);
  assert.equal(await d.draw('a', () => left > 0), null);
  const before = d.log.filter((l) => l.startsWith('compile:')).length; assert.ok(before >= 1, 'begun');
  left = Infinity; await d.draw('b');
  const all = d.log.filter((l) => l.startsWith('compile:')); assert.equal(new Set(all.map((l) => l.split(':')[2])).size, all.length, 'one set of programs a step');
  assert.equal(all.length, 2 + Math.ceil(100 / 32), 'each set asked for once, over both cards');
});
