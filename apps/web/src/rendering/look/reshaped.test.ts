import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { StaticBatchOwner } from '../StaticBatchOwner.ts';
import { Boulders } from './ground/boulders.ts';

const boulder = (x: number) => { const m = new THREE.Mesh(new THREE.DodecahedronGeometry(1, 1), new THREE.MeshStandardMaterial({ color: 0x111111 })); m.name = `garden-boulder-${x}`; m.position.set(x, 0.4, 0); return m; };
/** The page's part of it: a merged copy is asked whether it is true, and made anew, only when the number goes up. */
function page() {
  const scene = new THREE.Scene(), owner = new StaticBatchOwner(scene), roots: THREE.Group[] = [], strewn = new Boulders(); let revision = 0, prepared = -1, generation = 0, told = 0;
  return {
    strewn, roots, get told() { return told; },
    add(x: number) { const root = new THREE.Group(); root.add(boulder(x), new THREE.Mesh(new THREE.DodecahedronGeometry(0.5, 1), new THREE.MeshStandardMaterial({ color: 0x884422 })).translateX(x + 3), new THREE.Mesh(new THREE.DodecahedronGeometry(0.5, 1), new THREE.MeshStandardMaterial({ color: 0x884422 })).translateX(x + 5)); scene.add(root); scene.updateMatrixWorld(true); roots.push(root); revision++; },
    async prepare() { if (prepared !== revision) { prepared = revision; await owner.prepare(roots, { sourcePolicy: 'complete-roots/1', budgetPolicy: 'partial-cells/1', generation: ++generation, sharePlainMaterials: true, incremental: true, hideWholeRoots: true }); } },
    exchange() { const before = strewn.exchanged; while (strewn.dress(roots.map((r) => r.children[0] as THREE.Mesh), ['#6b5c55'])); if (strewn.exchanged !== before) { revision++; told++; } },
    back() { strewn.dispose(scene); revision++; },
    /** What is drawn at the boulders: a mesh of its own, or the merged copy. */
    drawn() { let own: string[] = []; owner.withRender(() => { own = roots.map((r) => { const m = r.children[0] as THREE.Mesh; return r.visible && m.visible ? (m.material as THREE.Material).name || 'its own' : 'copy'; }); }, revision); return own; },
    dispose() { owner.dispose(); },
  };
}

void test('a boulder that was merged into a copy before it became rock is drawn as rock from the next picture on, and given back the same way', async () => {
  const p = page(); p.add(0); p.add(20); await p.prepare(); assert.deepEqual(p.drawn(), ['copy', 'copy']);
  p.exchange(); assert.equal(p.told, 1, 'two boulders, one word'); assert.deepEqual(p.drawn(), ['look ground boulder', 'look ground boulder'], 'at once, before the copies are made anew');
  await p.prepare(); assert.deepEqual(p.drawn(), ['look ground boulder', 'look ground boulder']); p.exchange(); assert.equal(p.told, 1, 'nothing new, no word');
  // one that streams in later, merged before anybody looks
  p.add(40); await p.prepare(); assert.deepEqual(p.drawn(), ['look ground boulder', 'look ground boulder', 'copy']); p.exchange(); assert.equal(p.drawn()[2], 'look ground boulder'); await p.prepare(); assert.equal(p.told, 2);
  // the look off: the world's own stones, first by themselves and then in copies again
  p.back(); assert.deepEqual(p.drawn(), ['its own', 'its own', 'its own']); await p.prepare(); assert.deepEqual(p.drawn(), ['copy', 'copy', 'copy']); p.dispose();
});
void test('without the word the copy goes on being drawn: that is what the word is for', async () => {
  const p = page(); p.add(0); await p.prepare(); p.drawn(); while (p.strewn.dress([p.roots[0].children[0] as THREE.Mesh], ['#6b5c55'])); assert.deepEqual(p.drawn(), ['copy']); p.dispose();
});
