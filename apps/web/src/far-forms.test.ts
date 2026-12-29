import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { Builder, buildOnce, letGoShapes, sharedGeometryCount } from './gen-mesh/building-kit.ts';
import { farGeometry, together } from './far-forms.ts';

const lit = (hex: number) => new THREE.MeshStandardMaterial({ color: hex });
test('#8120: a simple form keeps the shape and its colours, and loses the trims', () => {
  const house = new THREE.Group(), wall = new THREE.Mesh(new THREE.BoxGeometry(8, 4, 6, 12, 8, 12), lit(0xff0000)); wall.position.y = 2; house.add(wall);
  const roof = new THREE.Mesh(new THREE.ConeGeometry(6, 3, 4), lit(0x0000ff)); roof.position.y = 5.5; house.add(roof);
  for (let i = 0; i < 40; i++) { const trim = new THREE.Mesh(new THREE.BoxGeometry(0.05, 0.05, 0.05), lit(0x00ff00)); trim.position.set(i * 0.1 - 2, 1, 3); house.add(trim); }
  house.position.set(100, 0, 50); house.rotation.y = 1;
  const g = farGeometry(house)!; g.computeBoundingBox(); const b = g.boundingBox!;
  assert.ok(Math.abs(b.max.x - 6) < 0.5 && Math.abs(b.min.x + 6) < 0.5 && Math.abs(b.max.y - 7) < 0.01 && Math.abs(b.min.y) < 0.01, JSON.stringify(b));   // in the thing's own frame
  const tones: Record<string, number> = {}, c = g.attributes.color!; for (let i = 0; i < c.count; i++) { const k = [c.getX(i), c.getY(i), c.getZ(i)].map((x) => (x > 0.5 ? 1 : 0)).join(''); tones[k] = (tones[k] ?? 0) + 1; }
  assert.ok(tones['001']! > 3 && tones['100']! > 100 && (tones['010'] ?? 0) < 40 * 24 / 4, JSON.stringify(tones));   // few of the 960 points of the trims
  const one = farGeometry(new THREE.Mesh(new THREE.BoxGeometry(8, 4, 6, 40, 20, 30), lit(0xffffff)))!; assert.ok(one.index!.count / 3 < 0.8 * 2 * (40 * 20 + 40 * 30 + 20 * 30) * 2);
  assert.equal(farGeometry(new THREE.Group()), null);
});

test('#8120: wings and storeys that touch are one house, a street of joined houses is several', () => {
  const box = (id: string, x: number, z: number, hx = 4, hz = 3) => ({ id, x, z, hx, hz });
  const g = together([box('hall', 0, 0), box('storey', 0, 0), box('wing', 7.05, 0, 3), box('alone', 40, 0)]);
  assert.deepEqual(['hall', 'storey', 'wing'].map((id) => Math.round(g.get(id)!.x * 1000)), [3025, 3025, 3025]); assert.equal(g.has('alone'), false);
  const street = together(Array.from({ length: 20 }, (_, i) => box('h' + i, i * 8, 0))), radii = [...street.values()].map((s) => s.r);
  assert.ok(Math.max(...radii) <= 25 && new Set([...street.values()].map((s) => s.x)).size > 3);
});

test('#8120: what is built once stays in no store, and its arrays are given back', () => {
  const made = () => { const b = new Builder(); b.group = 'g'; b.box(0, 0, 0, 1, 1, 1, '#ffffff'); const root = new THREE.Group(); for (const g of b.emit(materials).groups.values()) root.add(g); return root; };
  const materials = { get: () => new THREE.MeshBasicMaterial() } as unknown as Parameters<Builder['emit']>[0], first = (r: THREE.Object3D) => { let g: THREE.BufferGeometry | null = null; r.traverse((o) => { g ??= (o as THREE.Mesh).geometry ?? null; }); return g! as THREE.BufferGeometry; };
  const before = sharedGeometryCount(), once = buildOnce(made); assert.equal(sharedGeometryCount(), before);
  letGoShapes(once); assert.equal(first(once).attributes.position!.array.length, 0);
  const kept = made(); assert.equal(sharedGeometryCount(), before + 1);
  const again = buildOnce(made); assert.equal(first(again), first(kept)); letGoShapes(again); assert.ok(first(kept).attributes.position!.array.length > 0, 'a shape that is drawn stays');
});
