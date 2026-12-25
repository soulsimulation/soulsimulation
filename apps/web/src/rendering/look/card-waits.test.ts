import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { arrivalMark } from '../../arrival-marks.ts';
import { EntityInstancer } from '../../EntityInstancer.ts';
import { LookNext, type LookValues } from './index.ts';

/** A world with everything that is made ready behind the arrival card: a hall with lamps, plants to come, glazed clay and what lies in it. */
function world() {
  const scene = new THREE.Scene(), named = (name: string, geometry: THREE.BufferGeometry) => { const m = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ name })); m.name = name; scene.add(m); return m; };
  named('shell', new THREE.SphereGeometry(25, 24, 12, 0, Math.PI * 2, 0, Math.PI / 2 + 0.12)); named('orb', new THREE.SphereGeometry(1)); named('pot', new THREE.SphereGeometry(1, 12, 12)); named('seal', new THREE.TorusGeometry(0.1, 0.02, 8, 8)).position.x = 1.2;
  const instancer = new EntityInstancer(); scene.add(instancer.group); instancer.coming = () => [{ name: 'made-up', make: { kind: 'gen', args: { v: 2, shapes: [{ kind: 'sphere', at: [0, 2, 0], r: 1, color: '#86a271', material: 'ceramic' }] } } }];
  return scene;
}
const VALUES: LookValues = {
  subjects: { box: [-40, -3, -40, 40, 37, 40], lamps: ['orb'] }, volume: { strength: 2, shell: ['shell'], cell: 2, seal: 6 }, ceramic: { of: ['pot'], beside: 0.5, trim: [{ of: 'seal', colour: '#888888', rough: 0.5, metal: 0 }] },
  plants: { kinds: [{ of: 'made-up*', part: 'kit:ceramic:0*', variants: 1, lean: 0, stray: 0, size: 0.1, rules: [{ from: { kind: 'sphere' }, as: 'crown' }] }] },
};
void test('the card waits for nothing of this on a phone, nor with the look off: no worker is asked, no turn is taken, no geometry is touched', async (t) => {
  const had = (['Worker', 'document'] as const).map((k) => [k, Object.getOwnPropertyDescriptor(globalThis, k)] as const), renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer; let workers = 0;
  Object.defineProperty(globalThis, 'Worker', { configurable: true, value: class { constructor() { workers++; } postMessage() {} terminate() {} } }); Object.defineProperty(globalThis, 'document', { configurable: true, value: {} });
  const turns = t.mock.method(globalThis, 'setTimeout', () => 0 as unknown as NodeJS.Timeout);
  const open = (tier: 'full' | 'phone', search: string) => { const scene = world(), look = new LookNext({ worldId: 'w', tier, search, renderer, scene, available: true, worlds: { w: VALUES } }); look.scan(scene); return { look, scene }; };
  try {
    const kept = [open('full', ''), open('phone', ''), open('phone', '?look=next')]; assert.deepEqual([kept[0].look.on, kept[1].look.on, kept[2].look.on], [false, false, true]);
    arrivalMark('entity-built'); for (let i = 0; i < 5; i++) await Promise.resolve();
    assert.deepEqual([workers, turns.mock.callCount()], [0, 0]); for (const { scene } of kept) scene.traverse((o) => { const g = (o as THREE.Mesh).geometry; if (g) assert.ok(!g.attributes._beside && !g.attributes._curvature); });
    for (const { look } of kept) look.dispose();
    const { look } = open('full', '?look=next'); for (let i = 0; i < 5; i++) await Promise.resolve(); assert.ok(workers > 0 && turns.mock.callCount() > 0, 'and the same world does begin it all with the look on'); look.dispose();
  } finally { for (const [k, d] of had) if (d) Object.defineProperty(globalThis, k, d); else delete (globalThis as Record<string, unknown>)[k]; }
});
