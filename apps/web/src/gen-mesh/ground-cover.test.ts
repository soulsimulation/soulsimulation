import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WebGLObjects } from 'three/src/renderers/webgl/WebGLObjects.js';
import { CORE_KIT, WorldModel, applyBatch, type DefInput, type Entity } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { GroundCover, coverMaterial } from './ground-cover.ts';
import { BLOCK_CELL, blockCellsOf } from './ecology.mesh.ts';
import { COVER_CELL, REC, cellKind, cellSites, coverIndex } from './ground-cover-recipe.ts';
const fixtureModule = '../../../../tools/context-views/fixture.mjs';
const { genesis } = await import(fixtureModule);

function fixture() {
  const model = new WorldModel({ constants: genesis.constants, seed: 'quality-cover' });
  const have = new Set(CORE_KIT.map(d => d.name));
  for (const d of [...CORE_KIT, ...(terrainKit as unknown as DefInput[]).filter(d => !have.has(d.name))]) model.defineDef(d, 'core', 0);
  for (const batch of genesis.batches) {
    const result = applyBatch(model, batch as never, 'god', 0);
    assert.equal(result.result.accepted, true, JSON.stringify(result.result));
  }
  return model;
}

test('the exact context hall excludes every cover kind while outdoor grass remains', () => {
  const model = fixture(), ix = coverIndex(model, blockCellsOf(model), BLOCK_CELL);
  let indoor = 0, outdoor = 0;
  for (const k of [0, 1, 2]) for (let j = -2; j < 2; j++) for (let i = -2; i < 2; i++) {
    const rec = cellKind(ix, i, j, k, cellSites(ix, i, j));
    for (let o = 0; o < rec.length; o += REC) {
      const x = rec[o], z = rec[o + 2];
      if (Math.abs(x) < 6 && Math.abs(z) < 5) indoor++;
      else outdoor++;
    }
  }
  assert.equal(indoor, 0);
  assert.ok(outdoor > COVER_CELL * COVER_CELL, `outdoor instances: ${outdoor}`);
});

test('first-frame instance uploads contain the cover actually drawn, including on a camera switch', () => {
  const model = fixture(), cover = new GroundCover(() => model, { enabled: true, reason: 'test' });
  const scene = new THREE.Scene(); scene.add(cover.group);
  // Scene callbacks run before WebGLRenderer projects objects and WebGLObjects uploads instances.
  cover.bindScene(scene);
  const uploaded = new Map<THREE.BufferAttribute, Float32Array>();
  const info = { render: { frame: 0 } };
  const objects = new WebGLObjects({} as never, { get: (_object: unknown, geometry: THREE.BufferGeometry) => geometry, update() {} } as never, {
    update(attribute: THREE.BufferAttribute) { uploaded.set(attribute, new Float32Array(attribute.array)); }, remove() {},
  } as never, { releaseStatesOfObject() {} } as never, info as never);
  let drawn = 0;
  try {
    for (const [x, y] of [[7, 1.7], [-12, 5.7]]) {
      const camera = new THREE.PerspectiveCamera(); camera.position.set(x, y, 0); camera.updateMatrixWorld();
      // Mirror the real renderer order using Three's actual upload coordinator, without a WebGL context.
      scene.onBeforeRender({} as never, scene, camera, null as never, null as never, null as never);
      const meshes = cover.group.children as THREE.InstancedMesh[];
      for (const mesh of meshes) objects.update(mesh);
      for (const mesh of meshes) {
        mesh.onBeforeRender({} as never, scene, camera, mesh.geometry, mesh.material as THREE.Material, null as never);
        if (!mesh.count) continue;
        drawn += mesh.count;
        const matrices = uploaded.get(mesh.instanceMatrix)!, colours = uploaded.get(mesh.instanceColor!)!;
        assert.ok(matrices.subarray(0, mesh.count * 16).every((v, i) => v === mesh.instanceMatrix.array[i]), `GPU transforms must match the current draw (${mesh.count} ${mesh.name} instances; first uploaded root ${matrices[12]},${matrices[14]})`);
        assert.ok(colours.subarray(0, mesh.count * 3).every((v, i) => v === mesh.instanceColor!.array[i]), 'GPU colours must match the current draw');
        for (let i = 0; i < mesh.count; i++) {
          assert.ok(Math.abs(matrices[i * 16 + 12]) >= 6 || Math.abs(matrices[i * 16 + 14]) >= 5, 'no uploaded instance at the hall floor');
          assert.ok(colours[i * 3] + colours[i * 3 + 1] + colours[i * 3 + 2] > 0, 'no initial black instance colours');
        }
      }
      info.render.frame++;
    }
    assert.ok(drawn > 0, 'real outdoor cover was drawn');
  } finally { cover.dispose(); objects.dispose(); }
});

test('#10596: a kind with nothing to show is not sent to the card: WebGL would take its empty range for the whole array', () => {
  const model = fixture(), cover = new GroundCover(() => model, { enabled: true, reason: 'test' }), scene = new THREE.Scene(); cover.bindScene(scene);
  try {
    for (const [height, tufts] of [[40, false], [5.7, true], [40, false]] as const) {
      const camera = new THREE.PerspectiveCamera(); camera.position.set(-12, height, 0); camera.updateMatrixWorld();
      const parts = () => (cover.group.children as THREE.InstancedMesh[]).map((m) => [m.instanceMatrix, m.instanceColor!, m.geometry.getAttribute('coverRank') as THREE.BufferAttribute]);
      const before = parts().map((list) => list.map((a) => a.version));
      // a slow machine deals the cells round the camera in more than one picture
      do scene.onBeforeRender({} as never, scene, camera, null as never, null as never, null as never); while (cover.stats.pending);
      const [tall, tuft] = cover.group.children as THREE.InstancedMesh[];
      assert.ok(tall.count > 0); assert.equal(tuft.count > 0, tufts, 'tufts end at 28 m');
      for (const [i, list] of parts().entries()) for (const [k, a] of list.entries()) {
        assert.equal(a.version > before[i][k], (cover.group.children[i] as THREE.InstancedMesh).count > 0, 'sent only when there is something to show');
        assert.ok(a.updateRanges.every((r) => r.count > 0));
      }
    }
  } finally { cover.dispose(); }
});

test('after an edit the cover is made again a few things a picture, the old one drawn meanwhile, and one edit a picture does not keep it from coming', () => {
  const model = fixture();
  let seq = 0; const edit = (ops: object[]) => { const r = applyBatch(model, { ops } as never, 'god', 1); assert.equal(r.result.accepted, true, JSON.stringify(r.result)); seq++; };
  // a town's many things, far from the camera
  for (let n = 0; n < 1500; n += 100) edit(Array.from({ length: 100 }, (_, i) => ({ op: 'place', def: 'core/chair@2', name: `far${n + i}`, p: [30 + ((n + i) % 48), 30 + Math.floor((n + i) / 48)] })));
  const cover = new GroundCover(() => model, { enabled: true, reason: 'test' }, () => seq), scene = new THREE.Scene(); cover.bindScene(scene);
  const camera = new THREE.PerspectiveCamera(); camera.position.set(-12, 5.7, 0); camera.updateMatrixWorld();
  // each look at the clock is half a millisecond later: what is done in a picture does not hang on this machine
  const real = performance.now, asked = model.footprint; let ms = 0, looks = 0;
  model.footprint = (...a) => { looks++; return asked.apply(model, a); };
  const picture = () => { looks = 0; scene.onBeforeRender({} as never, scene, camera, null as never, null as never, null as never); return looks; };
  const [tall] = cover.group.children as THREE.InstancedMesh[];
  const roots = () => Array.from({ length: tall.count }, (_, i) => [tall.instanceMatrix.array[i * 16 + 12], tall.instanceMatrix.array[i * 16 + 14]]);
  let spot = [0, 0]; const under = () => roots().filter(([x, z]) => Math.hypot(x - spot[0], z - spot[1]) < 0.3).length;
  performance.now = () => (ms += 0.5);
  try {
    assert.ok(picture() > 1500, 'the first at once'); for (let i = 0; i < 400; i++) picture();
    spot = roots().find(([x, z]) => x < -14 && x > -30 && z > 8 && z < 20)!;
    const all = tall.count, grass = under(); assert.ok(grass > 0, 'grass where the table will stand');
    edit([{ op: 'place', def: 'core/table@1', name: 'table', p: spot }]);
    let most = 0; const drawn: number[] = [];
    for (let i = 0; i < 12; i++) { most = Math.max(most, picture()); drawn.push(tall.count); }
    assert.ok(most <= 500, `footprints asked for in one picture: ${most}`); assert.equal(drawn[0], all, 'the old cover is drawn');
    for (let i = 0; i < 400; i++) most = Math.max(most, picture());
    assert.ok(most <= 500); assert.equal(under(), 0, 'nothing grows through the table');
    // gone again, while something is moved in every picture
    edit([{ op: 'remove', id: model.get('table')!.id }]);
    for (let i = 0; i < 400; i++) { edit([{ op: 'move', id: model.get('far0')!.id, p: [28, 28 + (i % 2) / 2] }]); picture(); }
    assert.equal(under(), grass, 'it has grown back');
  } finally { performance.now = real; cover.dispose(); }
});

for (const thing of ['table', 'meadow']) test(`a ${thing} moved there, on, and back again while the cover is being made: the cover is the one a page opened later has`, () => {
  const real = performance.now, camera = new THREE.PerspectiveCamera(); camera.position.set(-12, 5.7, 0); camera.updateMatrixWorld();
  const page = (model: WorldModel, seq: () => number) => {
    const cover = new GroundCover(() => model, { enabled: true, reason: 'test' }, seq), scene = new THREE.Scene(); cover.bindScene(scene);
    const pictures = (n: number) => { for (let i = 0; i < n; i++) scene.onBeforeRender({} as never, scene, camera, null as never, null as never, null as never); };
    const drawn = () => (cover.group.children as THREE.InstancedMesh[]).map((m) => Array.from(m.instanceMatrix.array.slice(0, m.count * 16)).join(',')).join('|');
    return { cover, pictures, drawn };
  };
  const [there, on] = [[-17, 9], [-9, 5]];
  try {
    for (const between of [1, 3, 5, 7]) {
      const model = fixture(); let seq = 0, ms = 0;
      const edit = (ops: object[]) => { const r = applyBatch(model, { ops } as never, 'god', 1); assert.equal(r.result.accepted, true, JSON.stringify(r.result)); seq++; };
      for (let n = 0; n < 1500; n += 100) edit(Array.from({ length: 100 }, (_, i) => ({ op: 'place', def: 'core/chair@2', name: `far${n + i}`, p: [30 + ((n + i) % 48), 30 + Math.floor((n + i) / 48)] })));
      if (thing === 'table') edit([{ op: 'place', def: 'core/table@1', name: 'table', p: [-15, 6] }]);
      // ground over an outline has no place of its own: the page puts another record under the same id
      const put = ([x, z]: number[]) => {
        if (thing === 'table') return edit([{ op: 'move', id: model.get('table')!.id, p: [x, z] }]);
        model.delete('w.meadow'); seq++;
        model.insert({ id: 'w.meadow', def: 'core/meadow@1', in: { parent: 'world' }, shape: { area: [[x - 5, z - 5], [x + 5, z - 5], [x + 5, z + 5], [x - 5, z + 5]] } } as never);
      };
      if (thing === 'meadow') put([-15, 6]);
      const open = page(model, () => seq); performance.now = () => (ms += 0.5); open.pictures(600);
      put(there); open.pictures(1); put(on); open.pictures(between); put(there); open.pictures(600);
      performance.now = real; const later = page(model, () => 1); do later.pictures(5); while (later.cover.stats.pending);
      assert.ok(open.drawn() === later.drawn(), `with ${between} pictures between`);
      open.cover.dispose(); later.cover.dispose();
    }
  } finally { performance.now = real; }
});

test('#11518: nothing stands through a deck of the moment looked back to, and it is all there again in the present', () => {
  const model = fixture(), cover = new GroundCover(() => model, { enabled: true, reason: 'test' }), scene = new THREE.Scene(); cover.bindScene(scene);
  const camera = new THREE.PerspectiveCamera(); camera.position.set(-12, 5.7, 0); camera.updateMatrixWorld();
  const y = model.terrain.sample(-20, 14), ring = [[-24, 10], [-16, 10], [-16, 18], [-24, 18]];
  const deck = (id: string, up: number) => ({ id, def: 'core-pier@1', in: { parent: 'world' }, params: { planks: [{ y: y + up, ring }] } }) as unknown as Entity;
  const on = () => {
    do scene.onBeforeRender({} as never, scene, camera, null as never, null as never, null as never); while (cover.stats.pending);
    let n = 0; for (const m of cover.group.children as THREE.InstancedMesh[]) for (let i = 0; i < m.count; i++) { const [x, z] = [m.instanceMatrix.array[i * 16 + 12], m.instanceMatrix.array[i * 16 + 14]]; if (x > -24 && x < -16 && z > 10 && z < 18) n++; }
    return n;
  };
  try {
    const today = on(), low = [deck('e_low', 0.12)]; assert.ok(today > 20, `${today} there today`);
    cover.underDecks(low); assert.equal(on(), 0, 'none through its boards');
    const { rebuilds } = cover.stats; cover.underDecks([...low]); on(); assert.equal(cover.stats.rebuilds, rebuilds, 'the same decks in the next picture: nothing is dealt again');
    cover.underDecks([deck('e_high', 3)]); assert.equal(on(), today, 'under a high one they grow');
    cover.underDecks(low); on(); cover.underDecks(); assert.equal(on(), today, 'the present');
  } finally { cover.dispose(); }
});

test('scene binding chains the prior callback, is idempotent, and restores on rebind and disposal', () => {
  const cover = new GroundCover(() => null, { enabled: true, reason: 'test' });
  const first = new THREE.Scene(), second = new THREE.Scene(), camera = new THREE.PerspectiveCamera();
  const events: string[] = [];
  const priorFirst: THREE.Scene['onBeforeRender'] = function (this: THREE.Scene) { assert.equal(this, first); events.push('first'); };
  const priorSecond: THREE.Scene['onBeforeRender'] = function (this: THREE.Scene) { assert.equal(this, second); events.push('second'); };
  first.onBeforeRender = priorFirst; second.onBeforeRender = priorSecond;
  cover.prepare = received => { assert.equal(received, camera); events.push('cover'); };
  try {
    cover.bindScene(first); const hook = first.onBeforeRender;
    cover.bindScene(first); assert.equal(first.onBeforeRender, hook);
    first.onBeforeRender({} as never, first, camera, null as never, null as never, null as never);
    assert.deepEqual(events, ['first', 'cover']);
    cover.bindScene(second);
    assert.equal(first.onBeforeRender, priorFirst);
    second.onBeforeRender({} as never, second, camera, null as never, null as never, null as never);
    assert.deepEqual(events, ['first', 'cover', 'second', 'cover']);
    cover.dispose(); assert.equal(second.onBeforeRender, priorSecond);
    // A retained old wrapper must not prepare a disposed or rebound cover.
    hook({} as never, first, camera, null as never, null as never, null as never);
    assert.deepEqual(events, ['first', 'cover', 'second', 'cover', 'first']);
  } finally { cover.dispose(); }
});

test('tall grass and tufts share one program and keep their own values; flowers have their own', () => {
  const [tall, tuft, flower] = (['tall', 'tuft', 'flower'] as const).map((kind) => {
    const m = coverMaterial(kind), { vertexShader, fragmentShader } = THREE.ShaderLib.lambert, shader = { vertexShader, fragmentShader, uniforms: {} as Record<string, THREE.IUniform> };
    m.onBeforeCompile(shader as never, null as never); return { text: shader.vertexShader + shader.fragmentShader, key: m.customProgramCacheKey(), cover: shader.uniforms.uCover.value as THREE.Vector4 };
  });
  assert.equal(tuft.text, tall.text); assert.equal(tuft.key, tall.key); assert.notDeepEqual(tuft.cover, tall.cover); assert.notEqual(flower.key, tall.key); assert.notEqual(flower.text, tall.text);
});
