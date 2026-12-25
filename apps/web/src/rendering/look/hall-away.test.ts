import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { arrivalMark } from '../../arrival-marks.ts';
import { rawOf } from './ceramic/shapes.ts';
import { fillJob, shellJob, type Job } from './hall-away.ts';
import { answered, type FillAsk, type HallPart, type ShellAsk } from './hall-work.ts';
import { hallPlan } from './hall-light.ts';
import { LookNext, type LookValues } from './index.ts';
import type { VolumeBox, VolumeLamp } from './light-volume.ts';
import { volumeLamps, volumeShell } from './groups/volume.ts';
import { SEATS } from './worker-seats.ts';

const BOX: VolumeBox = [-40, -3, -40, 40, 37, 40], toHalf = THREE.DataUtils.toHalfFloat, OPTIONS = { cell: 2, reach: 12, soft: 1.5, limit: 0.3 };
const LAMPS: VolumeLamp[] = [[3, 0], [-6, 8], [30, 30]].map(([x, z]) => ({ x, y: 1, z, weight: 1, from: 'subject' }));
const HOUSES = [[3, 0], [-6, 8]].map(([x, z]) => ({ x, z, halfX: 3, halfZ: 3, cos: 1, sin: 0, low: 0, high: 5 }));
/** A half ball that stands on the ground, off the middle and turned, twice over: two copies of one mesh. */
const shape = new THREE.SphereGeometry(25, 48, 24, 0, Math.PI * 2, 0, Math.PI / 2 + 0.12);
function hall(plainly = true): HallPart[] {
  const { index, attributes: { position } } = shape, points: HallPart['points'] = { count: position.count, corners: index!.count, corner: (i) => index!.getX(i), at: (v, out) => { out[0] = position.getX(v); out[1] = position.getY(v); out[2] = position.getZ(v); } };
  return [0, 0.7].map((turn) => ({ points, raw: plainly ? rawOf(shape) : undefined, by: new THREE.Matrix4().makeRotationY(turn).setPosition(2.3, 0, -1.1).elements }));
}
/** Workers that answer as hall.worker.ts does, in a later turn; `broken`: how one goes wrong. */
function workers(broken?: 'answer' | 'start' | 'error') {
  const seen = { made: 0, ended: 0, asked: [] as (ShellAsk | FillAsk)[], given: 0 };
  class Fake {
    onmessage: ((e: { data: unknown }) => void) | null = null; onerror: (() => void) | null = null; private gone = false;
    constructor() { seen.made++; if (broken === 'start') throw Error('no worker'); }
    postMessage(ask: ShellAsk | FillAsk, give: Transferable[] = []) {
      seen.given += give.length; const data = structuredClone(ask, { transfer: give as never }); seen.asked.push(data);
      setTimeout(() => { if (this.gone) return; if (broken === 'error') this.onerror?.(); else this.onmessage?.({ data: broken ? null : answered(data, toHalf) }); });
    }
    terminate() { if (!this.gone) seen.ended++; this.gone = true; }
  }
  return { seen, make: () => { try { return new Fake() as unknown as Worker; } catch { return null; } }, Fake };
}
async function done<T>(job: Job<T>): Promise<T> { for (let i = 0; i < 20_000; i++) { if (job.step(2)) return job.value!; await new Promise((r) => { setTimeout(r); }); } throw Error('never done'); }

void test('a worker finds the cells, the plan and the lamps\' light the page would, to the last number, and is let go', async () => {
  const page = shellJob(BOX, 2, hall(), 6, true); assert.ok(page.step(Infinity)); const own = page.value!; assert.ok(own.closed); assert.equal(own.plan, undefined);
  for (const plainly of [true, false]) {
    const w = workers(), mask = await done(shellJob(BOX, 2, hall(plainly), 6, false, w.make));
    assert.deepEqual(mask.cells, own.cells); assert.equal(mask.closed, true); assert.deepEqual(mask.plan, hallPlan(own)); assert.deepEqual([w.seen.made, w.seen.ended, w.seen.given], [1, 1, 2], 'one worker; both copies share two arrays');
    for (const [x, y, z] of [[0, 1, 0], [27, 1, 0], [35, 1, 0]]) assert.deepEqual([mask.at(x, y, z), mask.share(x, y, z), mask.outside(x, y, z)], [own.at(x, y, z), own.share(x, y, z), own.outside(x, y, z)]);
  }
  assert.ok(shape.attributes.position.array.length > 0, 'the page keeps its shape');
  const open = fillJob(BOX, LAMPS, OPTIONS, own, 6, toHalf, true); open.step(Infinity);
  for (const [shell, houses] of [[null, undefined], [own, undefined], [own, HOUSES]] as const) {
    const options = { ...OPTIONS, houses }, here = fillJob(BOX, LAMPS, options, shell, 6, toHalf, true), w = workers(); here.step(Infinity); const there = await done(fillJob(BOX, LAMPS, options, shell, 6, toHalf, false, w.make));
    if (houses) assert.notDeepEqual(there.cells, open.value!.cells, 'a house\'s walls hold its lamp\'s light');
    assert.deepEqual(there.half, here.value!.half); assert.deepEqual(there.cells, here.value!.cells); assert.deepEqual(there.grid, here.value!.grid); assert.ok(there.half!.some((n) => n > 0)); assert.equal(w.seen.ended, 1); assert.ok(own.cells.length, 'the shell keeps its cells');
  }
});

void test('no worker, or one that fails: the page works it out itself; one that is no longer wanted never answers, and its seat is free', async () => {
  const own = shellJob(BOX, 2, hall(), 6, true); own.step(Infinity);
  for (const broken of ['answer', 'start', 'error'] as const) assert.deepEqual((await done(shellJob(BOX, 2, hall(), 6, false, workers(broken).make))).cells, own.value!.cells, broken);
  const w = workers();
  for (let i = 0; i < SEATS + 2; i++) { const job = shellJob(BOX, 2, hall(), 6, false, w.make); for (let n = 0; n < 200; n++) job.step(5); job.end(); assert.equal(job.step(5), false); assert.equal(job.value, null); }
  assert.deepEqual([w.seen.made, w.seen.ended], [SEATS + 2, SEATS + 2]); await done(shellJob(BOX, 2, hall(), 6, false, w.make));
});

void test('the page: the hall and its lamps are ready before the first frame, which shows them at once; a shell that moved is worked out anew', async () => {
  const w = workers(), had = (['Worker', 'document'] as const).map((k) => [k, Object.getOwnPropertyDescriptor(globalThis, k)] as const);
  Object.defineProperty(globalThis, 'Worker', { configurable: true, value: w.Fake }); Object.defineProperty(globalThis, 'document', { configurable: true, value: {} });
  try {
    const scene = new THREE.Scene(), shell = new THREE.Mesh(shape, new THREE.MeshStandardMaterial({ name: 'shell' })), orb = new THREE.Mesh(new THREE.SphereGeometry(1), new THREE.MeshStandardMaterial()); orb.name = 'orb'; orb.position.set(3, 1, 0); shell.position.set(2.3, 0, -1.1); scene.add(shell, orb);
    const values: LookValues = { subjects: { box: BOX, lamps: ['orb'] }, volume: { strength: 2, shell: ['shell'], cell: 2, seal: 6 } }, renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
    const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: values } }), wait = () => new Promise((r) => { setTimeout(r, 5); });
    const frame = (night = 1) => look.frame({ camera: null as never, light: { setLookScale() {} } as never, daylight: 1 - night, night, hour: 22, dt: 0.016, seconds: 0, target: null as never, shot: false, groundHeight: () => null });
    for (let i = 0; i < 400 && w.seen.ended < 2; i++) await wait();   // the rest of the world does not stand yet: only its own file counts
    arrivalMark('entity-built'); await wait(); assert.equal(w.seen.made, 2, 'not again for the rest of the world');
    const first = volumeShell.now!; assert.ok(first?.closed && first.plan); assert.deepEqual(w.seen.asked.map((a) => a.what), ['shell', 'fill']); assert.equal(volumeLamps.all.length, 0, 'nothing is shown yet');
    await wait(); await wait(); frame(); assert.equal(volumeLamps.all.length, 1); assert.equal(volumeShell.now, first); for (let i = 0; i < 20; i++) { frame(); await wait(); } assert.equal(w.seen.made, 2, 'nothing is asked twice');
    arrivalMark('first-live-frame'); shell.position.x += 4; scene.updateMatrixWorld(true); look.values({});
    for (let i = 0; i < 400 && volumeShell.now === first; i++) { frame(); assert.ok(volumeShell.now); await wait(); }
    assert.notEqual(volumeShell.now, first); assert.ok(volumeShell.now!.closed); look.dispose(); assert.equal(volumeShell.now, null);
  } finally { for (const [k, d] of had) if (d) Object.defineProperty(globalThis, k, d); else delete (globalThis as Record<string, unknown>)[k]; }
});
