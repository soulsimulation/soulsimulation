import { beforeEach, test, type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { levelSource, placedChanges, placedModels, placeModel } from '../../gen-mesh/placed-models.ts';
import type { MeshCtx } from '../../gen-mesh/registry.ts';
import { setHeldKindResolver } from '../../v2-engine/held-kind.ts';
import { setTextureRenderer } from '../../gen-mesh/texture-budget.ts';
import { StaticBatchOwner } from '../StaticBatchOwner.ts';
import { LookSwitch } from './first-load.ts';
import { addOwn, holdOwn, letOwn, LOOK_MANY, manyIn, OWN_FIRST, ownModels, waitingThings, type OwnModel } from './first-names.ts';
import { detailLevels, Feeder, measureShape } from './detail-levels.ts';
import { manyFiles, printOf, type ManyFiles } from './many-files.ts';
import type { LookFrameContext } from './registry.ts';

const tick = () => new Promise((r) => setTimeout(r)), OLD = [[1, 2, 3]], NEW = [[4, 5, 6]];
const file = (name: string, x = 0): GLTF => {
  const scene = new THREE.Group(), clay = new THREE.Mesh(new THREE.BoxGeometry(2, 2, 2), new THREE.MeshStandardMaterial({ name: 'clay', map: x ? null : new THREE.Texture() })), pane = new THREE.Mesh(new THREE.PlaneGeometry(), new THREE.MeshStandardMaterial({ name: `pane ${name}` }));
  clay.position.x = x; scene.add(clay, pane); scene.traverse((o) => { o.castShadow = true; }); return { scene, scenes: [scene], animations: [], userData: {} } as unknown as GLTF;
};
/** What the stream has said, by thing. */
const said = { nodes: new Map<string, { origin: string }>(), set(entity: string, record: object) { this.nodes.set(`node ${entity}`, { origin: entity, ...record }); } };
setHeldKindResolver(null, () => said.nodes);
const entry = (over: Partial<ManyFiles> = {}): ManyFiles => ({ things: ['tower', 'tower-panes'], parts: [{ at: [0, 2, 0], box: [-1, -1, -1, 1, 1, 1], levels: [{ file: 'a', triangles: 14, edge: 2 }] }, { box: [-1, -1, -1, 2, 1, 1], levels: [{ file: 'b1', triangles: 400, edge: 0.1 }, { file: 'b', triangles: 14, edge: 2 }] }], when: { value: 'solids', is: printOf(NEW) }, ...over });

beforeEach(() => { said.nodes.clear(); for (const o of ownModels.values()) clearTimeout(o.timer); ownModels.clear(); (LOOK_MANY as Map<string, string[]>).set('w', ['tower', 'tower-panes']); manyIn('w', true); });
/** One view of a tower and its panes, two things of the world; `frames` draws. */
function view(t: TestContext, many = [entry()], tier: 'full' | 'phone' = 'full') {
  const scene = new THREE.Scene(), asked: string[] = [], own: string[] = [], come = new Map<string, { yes(): void; no(): void }>(), drawn: string[] = [], dressed: string[] = [];
  const put = (name: string): OwnModel => {
    const thing = new THREE.Group(), holder = new THREE.Group(); thing.userData.entity = `e_${name}`; holder.name = `mesh ${name}`; thing.add(holder); scene.add(thing);
    const o: OwnModel = { name, entity: `e_${name}`, file: name, holder, own: new THREE.Group(), load: async () => { own.push(name); await tick(); const m = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); m.name = `own ${name}`; o.own.add(m); } };
    addOwn(o); return o;
  };
  const things = ['tower', 'tower-panes'].map(put);
  levelSource.load = (f) => new Promise((yes, no) => { asked.push(f); come.set(f, { yes: () => yes(file(f, asked.indexOf(f))), no: () => no(Error('gone')) }); });
  const target = { now: null as unknown }, renderer = { getRenderTarget: () => target.now, setRenderTarget: (x: unknown) => { target.now = x; }, render: () => {} } as unknown as THREE.WebGLRenderer;
  const feature = manyFiles(), ctx = { renderer, scene, record: { detail: { many } }, changed: true, shot: false, tier, dress: (o: THREE.Object3D) => o.traverse((x) => { if ((x as THREE.Mesh).isMesh) { let p = x.parent; while (p && p.userData.entity === undefined) p = p.parent; dressed.push(`${p?.userData.entity}`); } }) } as unknown as LookFrameContext;
  let stop = feature.start!(ctx) as () => void;
  const picture = () => { const out = new Set<string>(); scene.traverse((o) => { if ((o as THREE.Mesh).isMesh && !o.userData.shadowProxy && o.name !== 'shadow-proxy hook') out.add(o.name.startsWith('own') ? o.name : 'files'); }); return [...out].sort().join(' + '); };
  const frames = async (n = 30) => { for (let i = 0; i < n; i++) { feature.frame!(ctx); drawn.push(picture()); await tick(); } };
  const want = many[0].parts.map((p) => p.levels.at(-1)!.file);
  t.after(() => { stop(); for (const o of ownModels.values()) clearTimeout(o.timer); levelSource.load = null; });
  return { scene, things, put, asked, own, come, drawn, dressed, frames, feature, ctx, all: async () => { for (const one of want) { come.get(one)!.yes(); await frames(4); } }, off: () => stop(), on: () => { stop = feature.start!(ctx) as () => void; ctx.changed = true; } };
}
const both = (...f: string[]) => [...new Set(f)];

void test('worn on arrival: the files are asked for, the own models never; nothing is drawn by halves', async (t) => {
  const v = view(t); await v.frames(); assert.deepEqual([v.asked, v.own], [[], []], 'the world has not said');
  said.set('e_tower', { solids: NEW }); await v.frames(); assert.deepEqual(v.asked, ['a'], 'its materials are everybody\'s');
  v.come.get('a')!.yes(); await v.frames(); assert.deepEqual(v.asked, ['a', 'b'], 'the coarse level'); assert.deepEqual(both(...v.drawn), [''], 'one file is not all');
  v.come.get('b')!.yes(); await v.frames(); assert.deepEqual(both(...v.drawn), ['', 'files']); assert.deepEqual(v.own, []);
  const [a, b] = v.things[0].holder.children[0].children, clay = (o: THREE.Object3D) => (o.children[0].children[0] as THREE.Mesh).material;
  assert.deepEqual([a.position.toArray(), b.position.toArray()], [[0, 2, 0], [0, 0, 0]]); assert.equal(clay(a), clay(b), 'one material a name');
  assert.deepEqual(both(...v.dressed), ['e_tower'], 'dressed before it is linked, as what it will be part of');
  assert.deepEqual(placedModels().filter((p) => p.object === a || p.object === b).map((p) => p.levels?.files[0]?.file), [undefined, 'b1']);
  const hit = new THREE.Raycaster(new THREE.Vector3(0.2, 9, 0.3), new THREE.Vector3(0, -1, 0)).intersectObject(v.scene, true)[0]; assert.ok(Math.abs(hit.point.y - 3) < 1e-6);
});

void test('worn while somebody looks: the own models stay until every file is ready, then all change at once, and back', async (t) => {
  said.set('e_tower', { solids: OLD }); const v = view(t); await v.frames(); assert.deepEqual([v.asked, v.own], [[], ['tower', 'tower-panes']]);
  let told = 0; v.drawn.length = 0; said.set('e_tower', { solids: NEW }); await v.frames(); v.come.get('a')!.yes(); await v.frames(); for (const o of v.things) o.holder.addEventListener('childadded', () => told++);
  v.come.get('b')!.yes(); await v.frames(); assert.deepEqual(both(...v.drawn), ['own tower + own tower-panes', 'files']); assert.equal(told, 2, 'both things are told, so the batches let them go');
  const changes = placedChanges(); v.drawn.length = 0; said.set('e_tower', { solids: OLD }); await v.frames(); assert.deepEqual(both(...v.drawn), ['files', 'own tower + own tower-panes']); assert.equal(placedChanges(), changes + 1, 'whoever looks through the models is told (pane-glass.ts)');
  said.set('e_tower', { solids: NEW }); await v.frames(); assert.equal(v.drawn.at(-1), 'files'); assert.equal(v.asked.length, 2, 'nothing is loaded twice'); assert.equal(placedChanges(), changes + 2, 'and told again');
});

void test('the way back for one who never had the own models, and the look switched off: the files stay until those are there', async (t) => {
  said.set('e_tower', { solids: NEW }); const v = view(t); await v.frames(); await v.all(); await v.frames(); assert.equal(v.drawn.at(-1), 'files');
  v.off(); v.drawn.length = 0; const seen: string[] = []; for (let i = 0; i < 9; i++) { v.feature.frame!({ ...v.ctx, record: { detail: { many: [] } } } as unknown as LookFrameContext); seen.push(v.scene.getObjectByName('many files') ? 'files' : 'own'); await tick(); }
  assert.deepEqual(both(...seen), ['files', 'own']); assert.ok(v.scene.getObjectByName('own tower') && v.scene.getObjectByName('own tower-panes'));
  v.on(); await v.frames(3); await v.all(); await v.frames(); assert.equal(v.drawn.at(-1), 'files');
  said.set('e_tower', { solids: OLD }); await v.frames(); assert.equal(v.drawn.at(-1), 'own tower + own tower-panes');
});

void test('a file that does not come leaves the thing its own model, and is said once', async (t) => {
  const warn = t.mock.method(console, 'warn', () => {}); said.set('e_tower', { solids: NEW }); const v = view(t); await v.frames(); assert.deepEqual(v.own, []);
  v.come.get('a')!.yes(); await v.frames(5); v.come.get('b')!.no(); await v.frames(); assert.deepEqual(both(...v.drawn), ['', 'own tower + own tower-panes']); assert.equal(warn.mock.callCount(), 1); assert.equal(v.asked.length, 2);
});

void test('`not`, a thing drawn anew, and two of one name', async (t) => {
  said.set('e_tower', { solids: NEW }); const v = view(t, [entry({ when: { value: 'solids', not: printOf(OLD) } })]); await v.frames(); await v.all(); await v.frames(); assert.equal(v.drawn.at(-1), 'files');
  v.drawn.length = 0; v.things[0].holder.parent!.removeFromParent(); v.put('tower'); await v.frames(); assert.deepEqual(both(...v.drawn), ['files']); assert.deepEqual(v.own, []);
  ownModels.clear(); v.scene.clear(); const [one, two] = [v.put('tower'), v.put('tower')]; ownModels.set('other', one); await v.frames(); assert.equal(two.holder.children.length, 0, 'which of the two is not guessed');
});

void test('own models wait only where the look is wanted, only so long, and never when its code fails', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const load = t.mock.fn(async () => {}), one = (): OwnModel => ({ name: 'tower', entity: 'e', file: 'f', holder: new THREE.Group(), own: new THREE.Group(), load });
  holdOwn(true); addOwn(one()); assert.equal(load.mock.callCount(), 0); t.mock.timers.tick(10_000); assert.equal(load.mock.callCount(), 1);
  const late = one(); addOwn(late); void letOwn(late); t.mock.timers.tick(20_000); assert.equal(load.mock.callCount(), 2, 'once');
  manyIn('w', false); addOwn(one()); assert.equal(load.mock.callCount(), 3);
  t.mock.method(console, 'warn', () => {}); const scene = new THREE.Scene(), options = { worldId: 'w', tier: 'full' as const, search: '?look=next', renderer: {} as THREE.WebGLRenderer, scene, available: true };
  ownModels.clear(); const look = new LookSwitch(options, () => Promise.reject(Error('gone'))); addOwn(one()); assert.equal(load.mock.callCount(), 3); await look.probe().set(true); assert.equal(load.mock.callCount(), 4); look.dispose(); assert.equal(ownModels.size, 0);
  for (const over of [{ search: '' }, { search: '?look=next&shot' }, { worldId: 'other' }, { available: false }, { tier: 'phone' as const }]) { const n = load.mock.callCount(), s = new LookSwitch({ ...options, ...over }, () => new Promise(() => {})); addOwn(one()); assert.equal(load.mock.callCount(), n + 1, JSON.stringify(over)); s.dispose(); }
});

void test('a phone draws the own models until the files are there, and never neither', async (t) => {
  said.set('e_tower', { solids: NEW }); manyIn('w', false); const v = view(t, undefined, 'phone'); await v.frames(); assert.deepEqual(v.own.sort(), ['tower', 'tower-panes']); assert.equal(v.drawn.at(-1), 'own tower + own tower-panes');
  await v.all(); await v.frames(); assert.equal(v.drawn.at(-1), 'files'); assert.ok(v.drawn.slice(2).every((d) => d === 'files' || d === 'own tower + own tower-panes'), v.drawn.join(' '));
  ownModels.clear(); v.own.length = 0; v.put('tower'); assert.deepEqual(v.own, ['tower'], 'nor does one that is built later wait');
});

void test('where the world is known to show the own models still, they are asked for at once, and the files take over when it changes', async (t) => {
  (OWN_FIRST as Set<string>).add('w'); t.after(() => (OWN_FIRST as Set<string>).delete('w')); manyIn('w', true); assert.deepEqual(waitingThings(), []);
  const v = view(t); await tick(); assert.deepEqual(v.own, ['tower', 'tower-panes'], 'before the world has said anything'); await v.frames(); assert.deepEqual(v.asked, []);
  said.set('e_tower', { solids: OLD }); await v.frames(); assert.deepEqual(v.asked, [], 'no file is asked for');
  v.drawn.length = 0; said.set('e_tower', { solids: NEW }); await v.frames(); await v.all(); await v.frames(); assert.deepEqual(both(...v.drawn), ['own tower + own tower-panes', 'files']);
});

void test('Little Martians has its new dome: a computer that opens it does not ask for the old one while it waits for the files', () => {
  manyIn('verdelis-eden-1', true); assert.deepEqual(waitingThings(), ['eden-dome', 'eden-dome-glass']);
  let asked = 0; addOwn({ name: 'eden-dome', entity: 'e_dome', file: 'f', holder: new THREE.Group(), own: new THREE.Group(), load: async () => { asked++; } }); assert.equal(asked, 0);
});

void test('a stored model of a named thing waits, any other is built as before', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('https://world.example/w/w/'); const { meshFor } = await import('../../gen-mesh/registry.ts'); await import('../../gen-mesh/mesh.mesh.ts');
  const ctx = (name: string) => ({ def: { name, make: { kind: 'mesh', asset: 'f'.repeat(64) }, size: { box: [1, 1, 1] }, components: {} }, entity: { id: `e_${name}` }, model: {}, materials: {} }) as unknown as MeshCtx;
  assert.deepEqual(waitingThings(), ['tower', 'tower-panes']); holdOwn(false); assert.deepEqual(waitingThings(), []); holdOwn(true);
  const holder = meshFor(ctx('tower').def)!.build!(ctx('tower')) as THREE.Group; assert.equal(ownModels.get('e_tower')?.holder, holder); assert.equal(holder.children.length, 0);
});

void test('parts are never merged: each is drawn, or not, for itself', async (t) => {
  said.set('e_tower', { solids: NEW }); const v = view(t); await v.frames(); await v.all(); await v.frames();
  const thing = v.things[0].holder.parent!, parts: THREE.Mesh[] = []; v.scene.updateMatrixWorld(true); thing.traverse((o) => { if (o.userData.keepDetail) parts.push(o as THREE.Mesh); });
  const merged = async () => { const batches = new StaticBatchOwner(v.scene); await batches.prepare([thing], { generation: 1, sharePlainMaterials: true }); batches.withRender(() => {}); const n = batches.inspection().batches; batches.dispose(); return n; };
  assert.equal(parts.length, 4); assert.equal(await merged(), 0); for (const p of parts) p.onBeforeRender = THREE.Mesh.prototype.onBeforeRender; assert.ok(await merged() > 0);
});

void test('for one who arrives, what is in view comes first, the nearest first, and is enough to begin with', async (t) => {
  const at = (x: number, z: number): ManyFiles['parts'][number] => ({ at: [x, 0, z], box: [-1, -1, -1, 1, 1, 1], levels: [{ file: `${x},${z}`, triangles: 14, edge: 2 }] });
  const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 1000), release = setTextureRenderer({ compile: () => new Set() } as unknown as THREE.WebGLRenderer, new THREE.Scene(), camera); t.after(release);
  said.set('e_tower', { solids: NEW }); const v = view(t, [entry({ parts: [at(0, -90), at(0, 20), at(0, -60), at(0, 9), at(0, -30), at(1, 200), at(2, 200), at(3, 200)] })]);
  await v.frames(); v.come.get('0,-90')!.yes(); await v.frames(); assert.deepEqual(v.asked, ['0,-90', '0,-30', '0,-60']);
  const there = () => v.scene.getObjectByName('many files')?.children.length ?? 0;
  v.come.get('0,-30')!.yes(); await v.frames(); assert.equal(there(), 0, 'a hole in view'); v.come.get('0,-60')!.yes(); await v.frames(); assert.equal(there(), 3); assert.deepEqual(v.asked.slice(3), ['0,9', '0,20', '1,200', '2,200', '3,200']);
  v.come.get('0,9')!.yes(); await v.frames();
  camera.rotation.y = Math.PI; await v.frames(); assert.equal(there(), 4, 'what comes into view is drawn at once'); for (const f of ['0,20', '1,200', '2,200', '3,200']) { v.come.get(f)?.yes(); await v.frames(); } assert.equal(there(), 8); assert.deepEqual(v.own, []);
});

void test('rays meet the level that is drawn, by three\'s own way', async (t) => {
  const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 1000), renderer = { domElement: { clientHeight: 1000 }, getRenderTarget: () => null, setRenderTarget: () => {}, render: () => {} } as unknown as THREE.WebGLRenderer;
  const object = new THREE.Group(), scene = new THREE.Scene(), coarse = file('b'), fine = file('b'), gltf = { ...coarse } as GLTF; (fine.scene.children[0] as THREE.Mesh).geometry = new THREE.BoxGeometry(3, 3, 3, 9, 9, 9); object.add(gltf.scene); scene.add(object);
  placeModel({ gltf, object, model: gltf.scene, levels: { files: [{ file: 'fine', triangles: 972, edge: 0.1 }], shape: { ...measureShape(gltf.scene), edge: 2 } } }); levelSource.load = async () => fine; t.after(() => { levelSource.load = null; });
  const feature = detailLevels(), ctx = { renderer, scene, camera, record: { detail: { levels: [], edgePx: 8, hysteresis: 0.2, ahead: 1.6, finer: false } }, changed: true } as unknown as LookFrameContext, stop = feature.start!(ctx) as () => void; t.after(stop); camera.position.z = 30;
  for (let i = 0; i < 200; i++) { feature.frame!(ctx); ctx.changed = false; await tick(); }
  const hit = new THREE.Raycaster(new THREE.Vector3(0.4, 0.4, 9), new THREE.Vector3(0, 0, -1)).intersectObject(scene, true)[0]; assert.ok(Math.abs(hit.point.z - 1.5) < 1e-6, 'on a phone too: every level is one of its own'); assert.equal((hit.object as THREE.Mesh).raycast, THREE.Mesh.prototype.raycast);
});

void test('for one who arrives, the level the rule draws comes after the coarse ones in view and before all that is out of view; nothing waits for it', async (t) => {
  const at = (z: number): ManyFiles['parts'][number] => ({ at: [0, 0, z], box: [-1, -1, -1, 1, 1, 1], levels: [{ file: `${z} middle`, triangles: 400, edge: 0.5 }, { file: `${z}`, triangles: 14, edge: 5 }] });
  const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 1000), release = setTextureRenderer({ compile: () => new Set(), domElement: { clientHeight: 1000 } } as unknown as THREE.WebGLRenderer, new THREE.Scene(), camera); t.after(release);
  said.set('e_tower', { solids: NEW }); const v = view(t, [entry({ parts: [at(-30), at(-90), at(20)] })]); Object.assign(v.ctx.record.detail, { edgePx: 80, hysteresis: 0, ahead: 1.6 });
  await v.frames(); v.come.get('-30')!.yes(); await v.frames(); assert.deepEqual(v.asked, ['-30', '-90']); v.come.get('-90')!.yes(); await v.frames();
  assert.deepEqual(v.asked, ['-30', '-90', '-30 middle', '20'], 'the far part is drawn coarse: from 54 m on'); assert.equal(v.scene.getObjectByName('many files')?.children.length, 2, 'the picture stands');
});

void test('a coarse edge chosen long does not keep the finest level away', async (t) => {
  const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 1000), renderer = { domElement: { clientHeight: 1000 }, getRenderTarget: () => null, setRenderTarget: () => {}, render: () => {} } as unknown as THREE.WebGLRenderer;
  const object = new THREE.Group(), scene = new THREE.Scene(), gltf = file('b'); object.add(gltf.scene); scene.add(object); levelSource.load = async (f) => { const g = file('b'); g.scene.children[0].name = f; return g; }; t.after(() => { levelSource.load = null; });
  placeModel({ gltf, object, model: gltf.scene, levels: { files: [{ file: 'near', triangles: 900, edge: 0.1 }, { file: 'middle', triangles: 90, edge: 0.4 }], shape: { ...measureShape(gltf.scene), edge: 15 } } });
  const feature = detailLevels(), ctx = { renderer, scene, camera, record: { detail: { levels: [], edgePx: 80, hysteresis: 0, ahead: 1.6, finer: true } }, changed: true } as unknown as LookFrameContext; t.after(feature.start!(ctx) as () => void);
  const drawn = async (z: number) => { camera.position.z = z; for (let i = 0; i < 200; i++) { feature.frame!(ctx); ctx.changed = false; await tick(); } const seen: string[] = []; object.traverse((o) => { if ((o as THREE.Mesh).isMesh && !o.userData.shadowProxy) seen.push(o.name); }); return seen[0]; };
  assert.deepEqual([await drawn(2), await drawn(40), await drawn(400)], ['near', 'middle', '']);
});

void test('many small meshes go to the graphics card in a few frames, and no more than so many bytes in one', () => {
  const turns: string[][] = [], feed = (count: number, size: number) => {
    const root = new THREE.Group(), left = new Set<unknown>(); turns.length = 0;
    for (let i = 0; i < count; i++) { const g = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(new Float32Array(size), 3)).setIndex(new THREE.BufferAttribute(new Uint16Array(3), 1)); root.add(new THREE.Mesh(g, new THREE.MeshBasicMaterial())); left.add(g.attributes.position).add(g.index); }
    let frame: string[] = []; const renderer = { getRenderTarget: () => null, setRenderTarget: () => {}, render: (s: THREE.Scene) => { const g = (s.children[0] as THREE.Mesh).geometry; for (const [n, a] of Object.entries(g.attributes)) if (n !== 'position') { left.delete(a); frame.push(n); } if (g.index) { left.delete(g.index); frame.push('index'); } } } as unknown as THREE.WebGLRenderer;
    const f = new Feeder(); f.start(root, null); while (!f.step({ renderer, scene: new THREE.Scene() } as unknown as LookFrameContext)) { turns.push(frame); frame = []; } f.dispose(); assert.equal(left.size, 0); return turns.length;
  };
  assert.equal(feed(100, 300), 7); assert.equal(feed(4, 600_000), 4, 'big ones one a frame');
});

/** How many of each stand in the scene. */
const counted = (v: ReturnType<typeof view>) => { const n: Record<string, number> = {}; v.scene.traverse((o) => { const name = o.name === 'many files' && o.children.length ? 'files' : o.name.startsWith('own ') ? o.name : ''; if (name) n[name] = (n[name] ?? 0) + 1; }); return n; };
const OWN = { 'own tower': 1, 'own tower-panes': 1 };

void test('a named thing the record has no files for, on this tier, does not wait', async (t) => {
  said.set('e_tower', { solids: NEW }); const v = view(t, [entry({ parts: [] })]); await v.frames(3); assert.deepEqual(counted(v), OWN);
});

void test('the record leaves the files out while they are on their way: the own models come; and it may take them in again', async (t) => {
  said.set('e_tower', { solids: NEW }); const v = view(t); await v.frames(); v.come.get('a')!.yes(); await v.frames(2);
  const detail = v.ctx.record.detail as unknown as { many: readonly ManyFiles[] }, was = detail.many; detail.many = []; await v.frames(5); assert.deepEqual(counted(v), OWN);
  detail.many = was; for (let i = 0; i < 4; i++) { await v.frames(20); for (const c of v.come.values()) c.yes(); } await v.frames(); assert.deepEqual(counted(v), { files: 1 });
});

void test('the look off and on again before the own models have come: never both, and the files once', async (t) => {
  said.set('e_tower', { solids: NEW }); const v = view(t); await v.frames(); await v.all(); await v.frames(); const done: (() => void)[] = [];
  for (const o of v.things) o.load = () => new Promise<void>((yes) => { done.push(() => { const m = new THREE.Mesh(new THREE.BoxGeometry()); m.name = `own ${o.name}`; o.own.add(m); yes(); }); });
  v.off(); await tick(); await tick(); v.on(); await v.frames(3); await v.all(); await v.frames(); assert.deepEqual(counted(v), { files: 1 }); for (const d of done) d(); await v.frames(); assert.equal(done.length, 2); assert.deepEqual(counted(v), { files: 1 });
  v.off(); await tick(); await tick(); await tick(); assert.deepEqual(counted(v), OWN);
});

void test('a thing the world draws anew while its own model is in the picture does not wait again', async (t) => {
  said.set('e_tower', { solids: OLD }); const v = view(t); await v.frames(); v.ctx.changed = false; await v.frames(3); v.drawn.length = 0;
  v.things[0].holder.parent!.removeFromParent(); v.things[0] = v.put('tower'); await v.frames(5); assert.ok(v.drawn.filter((x) => !x.includes('own tower +')).length <= 1, String(v.drawn));
});

void test('files out of the picture ask for no finer level', async (t) => {
  const camera = new THREE.PerspectiveCamera(60, 1, 0.1, 1000), renderer = { compile: () => new Set(), domElement: { clientHeight: 1000 }, getRenderTarget: () => null, setRenderTarget: () => {}, render: () => {} } as unknown as THREE.WebGLRenderer; t.after(setTextureRenderer(renderer, new THREE.Scene(), camera));
  said.set('e_tower', { solids: NEW }); const v = view(t); camera.position.z = 500; camera.updateMatrixWorld(); Object.assign(v.ctx, { camera, renderer }); Object.assign(v.ctx.record.detail, { levels: [], edgePx: 8, hysteresis: 0.2, ahead: 1.6, finer: true });
  const levels = detailLevels(), stop = levels.start!(v.ctx) as () => void; t.after(stop); const run = async (n: number) => { for (let i = 0; i < n; i++) { levels.frame!(v.ctx); await v.frames(1); } };
  await run(30); await v.all(); await run(100); assert.deepEqual(counted(v), { files: 1 }); said.set('e_tower', { solids: OLD }); await run(30); assert.deepEqual(counted(v), OWN);
  const before = v.asked.length; camera.position.z = 3; camera.updateMatrixWorld(); await run(100); assert.deepEqual(v.asked.slice(before), []);
  said.set('e_tower', { solids: NEW }); await run(100); assert.ok(v.asked.length > before, 'in the picture again, it does');
});

void test('a layer built after the page\'s config was taken, before its view is there, still knows the things of many files', () => {
  const page = `globalThis.window = globalThis; globalThis.location = new URL('https://example.org/w/w/?look=next'); globalThis.__simConfig = { worldId: 'w' };
    const config = await import(${JSON.stringify(new URL('../../start/inline-config.ts', import.meta.url).href)}), names = await import(${JSON.stringify(new URL('./first-names.ts', import.meta.url).href)});
    names.LOOK_MANY.set('w', ['tower']); await config.takeInlineConfig(); if (globalThis.__simConfig) throw Error('the config is still there');
    console.log(JSON.stringify([names.mayBeMany('tower'), names.mayBeMany('hut'), names.waitingThings()]));`;
  assert.deepEqual(JSON.parse(execFileSync(process.execPath, ['--input-type=module', '-e', page], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] })), [true, false, ['tower']]);
});
