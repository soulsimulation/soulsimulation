import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { farGeometry } from './far-forms.ts';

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
