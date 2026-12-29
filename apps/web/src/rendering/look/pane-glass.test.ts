import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { drawnInstead, placedAnew, placeModel } from '../../gen-mesh/placed-models.ts';
import { CORNER, paneBodies, paneUniforms, SHARED } from './pane-glass.ts';
import { markPaneSides } from './pane-sides.ts';
import { LookNext, registerLookFrame, tiered, type LookFrameContext } from './index.ts';
import type { LookTier } from './tiered.ts';
import type { WorldLookEntry } from './record.ts';

const world: WorldLookEntry = { subjects: { glass: ['pane*'] }, glass: { centre: 0.1, rim: 0.75, bothSidesFrom: tiered(20, 0), thickness: 0.1, edge: 1 } };
/** A slab; `data`: with the numbers thick glass is drawn from. */
function pane(name: string, data: boolean, size = 30) {
  const g = new THREE.BoxGeometry(), n = g.attributes.position.count, m = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ name, transparent: true, opacity: 0.5, vertexColors: data }));
  if (data) { g.setAttribute('color', new THREE.Float32BufferAttribute(new Float32Array(n * 4).fill(0.3), 4)); g.setAttribute('_pane', new THREE.Float32BufferAttribute(new Float32Array(n * 3).fill(0.1), 3)); }
  m.scale.setScalar(size); return m;
}
function view(tier: LookTier, ...meshes: THREE.Object3D[]) {
  const scene = new THREE.Scene(); scene.add(...meshes); scene.updateMatrixWorld(true);
  const drawn = { opaque: [], transmissive: [], transparent: [] as { object: THREE.Object3D; material: THREE.Material }[] };
  const renderer = { renderLists: { get: () => drawn }, extensions: { has: () => false } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: world } });
  const frame = (night = 0) => look.frame({ night, light: { setLookScale() {} } } as unknown as LookFrameContext);
  look.scan(scene); frame();
  return { look, scene, drawn, frame, colours: () => scene.children.filter((c) => c.name.startsWith('look: pane colour')) as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>[] };
}
const compile = (m: THREE.Mesh) => { const { vertexShader, fragmentShader } = THREE.ShaderLib.physical, shader = { vertexShader, fragmentShader, uniforms: {} as Record<string, THREE.IUniform> }; (m.material as THREE.Material).onBeforeCompile(shader as never, null as never); return shader; };
const state = (m: THREE.Mesh) => { const { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha, premultipliedAlpha, side, shadowSide } = m.material as THREE.Material; return [blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha, premultipliedAlpha, side, shadowSide, m.renderOrder]; };

void test('a shell without the panes\' numbers keeps the film; one that has them gets thick glass, and its colour drawn twice beside it', () => {
  const plain = pane('pane-1', false), thick = pane('pane-2', true), before = [plain, thick].map(state), { look, scene, frame, colours } = view('full', plain, thick);
  assert.ok(compile(plain).uniforms.uGlassFilm && !compile(plain).uniforms.uPane); assert.equal((plain.material as THREE.Material).side, THREE.DoubleSide);
  assert.ok(compile(thick).uniforms.uPane && !compile(thick).uniforms.uGlassFilm); assert.equal((thick.material as THREE.Material).side, THREE.FrontSide, 'one side: the colour is not its to draw');
  const [far, late, near] = colours(); assert.equal(colours().length, 3);
  assert.ok(far.geometry === thick.geometry && near.geometry === thick.geometry);
  assert.ok(far.renderOrder < 0 && 0 < near.renderOrder && near.renderOrder < thick.renderOrder, 'far panes, what stands in the room, near panes, what they mirror');
  assert.ok(far.renderOrder < late.renderOrder && late.renderOrder < 0, 'and once more, before what stands in the room');
  for (const { material: m, matrix } of [far, late, near]) {
    assert.deepEqual([m.side, m.blending, m.blendSrc, m.blendDst, m.blendSrcAlpha, m.blendDstAlpha], [THREE.FrontSide, THREE.CustomBlending, THREE.ZeroFactor, THREE.SrcColorFactor, THREE.ZeroFactor, THREE.OneFactor]);
    assert.ok(matrix.equals(thick.matrixWorld));
  }
  look.set(false);
  assert.deepEqual([plain, thick].map(state), before); assert.deepEqual(scene.children, [plain, thick]);
  assert.equal(compile(thick).fragmentShader, THREE.ShaderLib.physical.fragmentShader); assert.equal(compile(thick).vertexShader, THREE.ShaderLib.physical.vertexShader);
  look.dispose();
});

void test('thickness 0, the neutral value, is the film for everybody', () => {
  const thick = pane('pane-1', true), { look, colours } = view('full', thick);
  look.values({ glass: { thickness: 0 } }); look.frame({ light: { setLookScale() {} } } as unknown as LookFrameContext);
  assert.ok(compile(thick).uniforms.uGlassFilm); assert.equal(colours().length, 0); assert.equal(thick.renderOrder, 0);
  look.dispose();
});

void test('the colour follows its panes: hidden with what they are part of, faded with them, gone when they are; copies are found once drawn', () => {
  const room = new THREE.Group(), thick = pane('pane-1', true), copy = new THREE.Mesh(thick.geometry, thick.material); room.add(thick);
  const { look, scene, drawn, frame, colours } = view('full', room);
  room.visible = false; frame(); assert.deepEqual(colours().map((c) => c.visible), [false, false, false]);
  room.visible = true; (thick.material as THREE.Material).opacity = 0.25; frame(); assert.deepEqual(colours().map((c) => [c.visible, c.material.uniforms.uShown.value]), [[true, 0.5], [false, 0.5], [true, 0.5]]);
  scene.add(copy); drawn.transparent.push({ object: copy, material: copy.material as THREE.Material }); frame(); assert.equal(colours().length, 6);
  drawn.transparent.length = 0; room.remove(thick); copy.removeFromParent(); frame(); assert.equal(colours().length, 0);
  look.dispose();
});

void test('a mesh of panes that takes the place of another has its colour in the same frame, before any list names it', () => {
  const first = pane('pane-1', true), second = new THREE.Mesh(first.geometry.clone(), first.material), third = new THREE.Mesh(first.geometry.clone(), first.material); second.scale.copy(first.scale); third.scale.copy(first.scale); third.visible = false;
  const { look, scene, frame, colours } = view('full', first, third), of = () => colours().filter((c) => c.visible).map((c) => c.geometry);
  assert.deepEqual(new Set(of()), new Set([first.geometry]));
  first.removeFromParent(); scene.add(second); second.updateMatrixWorld(true); frame(); assert.ok(of().length === 2 && of().every((g) => g === second.geometry), 'exchanged');
  second.visible = false; third.visible = true; frame(); assert.ok(of().length === 2 && of().every((g) => g === third.geometry), 'hidden, and another shown');
  look.dispose();
});

void test('at dusk the colour of the near panes goes from after the lamps to before them bit by bit, and the parts are always the whole', () => {
  const { frame, colours, look } = view('full', pane('pane-1', true)), parts = (night: number) => { frame(night); return colours().map((c) => c.visible ? c.material.uniforms.uPart.value as number : 0); };
  assert.deepEqual(parts(0), [1, 0, 1]); assert.deepEqual(parts(1), [1, 1, 0]);
  for (let n = 0, was = 0; n <= 1; n += 0.05) { const [, late, near] = parts(n); assert.ok(Math.abs(late + near - 1) < 1e-9 && late >= was && late - was < 0.2); was = late; }
  look.dispose();
});

void test('the inner faces look up the inside themselves: no other patch bends their view of the sky, and phones look nothing up', () => {
  const thick = pane('pane-1', true), { look } = view('full', thick);
  look.values({ subjects: { box: [-9, 0, -9, 9, 9, 9] }, reflections: { glass: true, orbs: true } });
  const shader = compile(thick), text = shader.fragmentShader;
  assert.ok('uPaneInside' in shader.uniforms && 'uMirrorAt' in shader.uniforms); assert.equal(text.split('vec3 mirrorMeet(').length, 2, 'said once'); assert.ok(text.includes('#include <envmap_physical_pars_fragment>'));
  look.dispose();
  const phone = view('phone', thick); assert.ok(!compile(thick).fragmentShader.includes('uPaneInside')); phone.look.dispose();
});

void test('a pane mirrors the lights that throw a shadow, and not the page\'s fill, which stands for no sun', () => {
  for (const tier of ['full', 'phone'] as const) {
    const thick = pane('pane-1', true), { look } = view(tier, thick), text = compile(thick).fragmentShader;
    const asked = /#if NUM_DIR_LIGHT_SHADOWS > 0 && NUM_DIR_LIGHTS > NUM_DIR_LIGHT_SHADOWS([\s\S]*?)paneSpark = max\( paneSpark - paneFill\.directSpecular/.exec(text);
    assert.ok(asked, 'taken out only where another light throws a shadow'); assert.ok(asked[1].includes('#if UNROLLED_LOOP_INDEX >= NUM_DIR_LIGHT_SHADOWS'), 'those with a shadow come first, and stay');
    assert.ok(text.includes('vec3 paneLight = ( paneSpark + paneMirror )')); assert.ok(!/paneLight = \([^;]*reflectedLight\.directSpecular/.test(text));
    // what it calls is still there under these names, and has these parts
    const { lights_fragment_begin: lights, common } = THREE.ShaderChunk; assert.ok(lights.includes('getDirectionalLightInfo( directionalLight, directLight );') && lights.includes('RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );'));
    assert.match(common, /struct ReflectedLight \{\s*vec3 directDiffuse;\s*vec3 directSpecular;\s*vec3 indirectDiffuse;\s*vec3 indirectSpecular;\s*\};/);
    look.dispose();
  }
});

void test('panes throw no shadow while the look is on, also those nobody has looked at yet; nothing else changes, and off gives it back', () => {
  for (const tier of ['full', 'phone'] as const) {
    const seen = pane('pane-1', true), unseen = new THREE.Mesh(seen.geometry, seen.material), film = pane('pane-2', false), rib = pane('rib', false), later = new THREE.Group(), clone = new THREE.Mesh(seen.geometry, (seen.material as THREE.Material).clone());
    later.add(clone); const all = [seen, unseen, film, rib, clone]; for (const m of all) m.castShadow = true;
    const { look, scene } = view(tier, seen, unseen, film, rib), casts = () => all.map((m) => m.castShadow), baked = { userData: {} as { stillChanged?: number } };
    const frame = () => look.frame({ night: 0, light: { setLookScale() {}, baked } } as unknown as LookFrameContext), values = (thickness: number) => { look.values({ glass: { thickness } }); frame(); };
    look.set(false); look.set(true); frame(); baked.userData = {}; // the page's lights have the cached one from the first frame on
    assert.deepEqual(casts(), [false, false, true, true, true]); frame(); assert.equal(baked.userData.stillChanged, undefined, 'the shadow of still things is drawn anew only when one came or went');
    scene.add(later); values(0.1); assert.deepEqual(casts(), [false, false, true, true, false]); assert.equal(baked.userData.stillChanged, 1);
    unseen.removeFromParent(); frame(); assert.deepEqual(casts(), [false, true, true, true, false]); assert.equal(baked.userData.stillChanged, 2);
    values(0); assert.deepEqual(casts(), [true, true, true, true, true]); values(0.1); assert.deepEqual(casts(), [false, true, true, true, false]);
    look.set(false); assert.deepEqual(casts(), [true, true, true, true, true]); assert.equal(baked.userData.stillChanged, 5);
    look.dispose();
  }
});

void test('the panes of a level that takes the place of another throw no shadow in its first picture either, however short ago the scene was looked through', (t) => {
  t.mock.method(performance, 'now', () => 1e6);
  const object = new THREE.Group(), far = new THREE.Group(), near = new THREE.Group(), joined = new THREE.Group(), glass = pane('pane-1', true), placed = (model: THREE.Object3D) => ({ gltf: { scene: model } as unknown as GLTF, object, model });
  for (const g of [far, near, joined]) { const m = new THREE.Mesh(glass.geometry, glass.material); m.castShadow = true; g.add(m); } object.add(far);
  const { look, scene } = view('full', object), baked = { userData: {} as { stillChanged?: number } }, casts = () => { const names: string[] = []; scene.traverse((o) => { if (o.castShadow) names.push(o.parent!.uuid); }); return names; };
  const frame = () => look.frame({ night: 0, light: { setLookScale() {}, baked } } as unknown as LookFrameContext); look.values({ glass: { thickness: 0.1 } }); frame(); assert.deepEqual(casts(), []); baked.userData = {};
  far.removeFromParent(); object.add(near); drawnInstead(placed(far), () => {}); frame(); assert.deepEqual(casts(), [], 'another level'); assert.equal(baked.userData.stillChanged, 1, 'and the shadow of still things is drawn anew');
  near.removeFromParent(); object.add(far); drawnInstead(placed(far), null); frame(); assert.deepEqual(casts(), [], 'the first one again, whose shadow was given back while it was out');
  object.add(joined); placeModel(placed(joined)); frame(); assert.deepEqual(casts(), [], 'a part that joins'); assert.equal(baked.userData.stillChanged, 3);
  frame(); assert.equal(baked.userData.stillChanged, 3);
  // between two frames: gone before the shadow of still things is planned (still-sun.ts, order -95)
  const planned: string[][] = []; t.after(registerLookFrame({ id: 'as still-sun', order: -95, frame: () => { planned.push(casts()); } })); frame(); planned.length = 0;
  far.removeFromParent(); object.add(near); placedAnew(); frame(); assert.deepEqual(planned, [[]]); look.dispose();
});

/** What the shader does for one corner: above 0, its face is turned outwards. */
function outwards(m: THREE.Mesh, corner: number) {
  const boxes = compile(m).uniforms.uPaneBody.value as THREE.Vector3[], at = new THREE.Vector3().fromBufferAttribute(m.geometry.attributes.position, corner).applyMatrix4(m.matrixWorld), n = new THREE.Vector3().fromBufferAttribute(m.geometry.attributes.normal, corner);
  for (let i = 0; i < boxes.length; i += 2) { const box = new THREE.Box3(boxes[i], boxes[i + 1]).clone().expandByScalar(0.05); if (box.containsPoint(at)) return Math.sign(n.dot(at.sub(new THREE.Vector3((boxes[i].x + boxes[i + 1].x) / 2, boxes[i].y * 0.75 + boxes[i + 1].y * 0.25, (boxes[i].z + boxes[i + 1].z) / 2)))); }
  return 0;
}
/** Upright slabs in a ring, `cut` meshes of one material; each entry of `sides` is one corner's side. */
function shell(cut: number, x = 0, radius = 20) {
  const material = new THREE.MeshStandardMaterial({ name: 'pane-1', transparent: true, opacity: 0.5, vertexColors: true }), group = new THREE.Group(), slabs = 24;
  for (let part = 0; part < cut; part++) {
    const position: number[] = [], normal: number[] = [];
    for (let i = part * slabs / cut; i < (part + 1) * slabs / cut; i++) {
      const g = new THREE.BoxGeometry(4, 10, 0.2).toNonIndexed().translate(0, 5, radius).rotateY(i / slabs * 2 * Math.PI);
      position.push(...g.attributes.position.array); normal.push(...g.attributes.normal.array);
    }
    const g = new THREE.BufferGeometry(), n = position.length / 3;
    g.setAttribute('position', new THREE.Float32BufferAttribute(position, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(normal, 3));
    g.setAttribute('color', new THREE.Float32BufferAttribute(new Float32Array(n * 4).fill(0.3), 4)); g.setAttribute('_pane', new THREE.Float32BufferAttribute(new Float32Array(n * 3).fill(0.1), 3));
    group.add(new THREE.Mesh(g, material));
  }
  group.position.x = x; return { group, sides: () => (group.children as THREE.Mesh[]).flatMap((m) => Array.from({ length: m.geometry.attributes.position.count }, (_, i) => outwards(m, i))) };
}
void test('a shell in four meshes has the same outside as in one, beside another shell and with a small one standing in it', () => {
  const one = shell(1), first = view('full', one.group), whole = one.sides(); first.look.dispose();
  assert.ok(whole.includes(1) && whole.includes(-1) && !whole.includes(0));
  const four = shell(4), beside = shell(2, 60), within = shell(1, 8, 4); four.group.userData.entity = 'a'; within.group.userData.entity = 'b';
  const { look, frame, drawn } = view('full', four.group, beside.group, within.group);
  for (const { children } of [four.group, beside.group, within.group]) for (const object of children as THREE.Mesh[]) drawn.transparent.push({ object, material: object.material as THREE.Material });
  frame();
  assert.deepEqual(four.sides(), whole); assert.deepEqual(beside.sides(), whole);
  const small = shell(1, 0, 4), alone = view('full', small.group), itself = small.sides(); alone.look.dispose();
  frame(); assert.deepEqual(within.sides(), itself);
  look.dispose();
});

void test('no pane is kept once the look is off, and with it its world', async () => {
  const gone: WeakRef<object>[] = [];
  (() => { const thick = pane('pane-1', true), taken = pane('pane-2', true), { look, scene } = view('full', thick, taken); taken.removeFromParent(); look.set(false); look.dispose(); scene.clear(); gone.push(new WeakRef(thick), new WeakRef(taken)); })();
  const { setFlagsFromString } = await import('node:v8'), { runInNewContext } = await import('node:vm'); setFlagsFromString('--expose-gc');
  const collect = runInNewContext('gc') as () => void;
  for (let i = 0; i < 5; i++) { await new Promise((r) => setTimeout(r, 0)); collect(); }
  assert.deepEqual(gone.map((g) => g.deref()?.constructor.name), [undefined, undefined]);
});

void test('a phone draws them once, with the colour in the blend; no second mesh', () => {
  const thick = pane('pane-1', true), { look, colours } = view('phone', thick), m = thick.material as THREE.Material, text = compile(thick).fragmentShader;
  assert.equal(colours().length, 0); assert.deepEqual([m.blendSrc, m.blendDst, m.side], [THREE.SrcAlphaFactor, THREE.SrcColorFactor, THREE.FrontSide]);
  assert.ok(text.includes('paneThrough( diffuseColor.rgb') && !text.includes('paneFlat'), 'no waves there');
  look.dispose();
});

void test('bloom adds its alpha and leaves the panes their colour factors; off gives everything back in the right order', () => {
  const plain = pane('pane-1', false), thick = pane('pane-2', true), before = [plain, thick].map(state), { look } = view('full', plain, thick), alone = state(thick);
  look.values({ bloom: { strength: 0.05 } });
  const factors = (m: THREE.Mesh) => { const { blendSrc, blendDst, blendSrcAlpha, blendDstAlpha } = m.material as THREE.Material; return [blendSrc, blendDst, blendSrcAlpha, blendDstAlpha]; };
  assert.deepEqual(factors(thick), [THREE.OneFactor, THREE.OneMinusSrcColorFactor, THREE.ConstantAlphaFactor, THREE.OneMinusSrcAlphaFactor]);
  assert.deepEqual(factors(plain), [THREE.OneFactor, THREE.OneMinusSrcAlphaFactor, THREE.ConstantAlphaFactor, THREE.OneMinusSrcAlphaFactor]);
  look.values(null); assert.deepEqual(state(thick), alone);
  look.set(false); assert.deepEqual([plain, thick].map(state), before);
  look.dispose();
});

void test('a shell in several things is one body where the record names it as one, and only there', () => {
  const parts = (x: number, name: string) => { const { group } = shell(4, x); group.children.forEach((c, i) => { c.userData.entity = `${name}-${i}`; ((c as THREE.Mesh).material as THREE.Material).name = name; }); group.updateMatrixWorld(true); return group.children as THREE.Mesh[]; };
  const box = (b: THREE.Box3) => [...b.min.toArray(), ...b.max.toArray()].map((v) => +v.toFixed(3)), one = shell(1).group; one.updateMatrixWorld(true);
  const whole = paneBodies(one.children as THREE.Mesh[]).map(box), a = parts(0, 'pane-a'), b = parts(200, 'pane-b'); assert.equal(whole.length, 1);
  assert.equal(paneBodies(a).length, 4, 'the fault: each part a body of its own');
  assert.deepEqual(paneBodies(a, ['pane-a']).map(box), whole);
  assert.equal(paneBodies([...a, ...b], ['pane-a']).length, 1 + 4, 'what is not named stays as it was');
  const two = shell(1).group, other = shell(1, 60).group; two.children[0].userData.entity = 'c'; other.children[0].userData.entity = 'd'; for (const g of [two, other]) g.updateMatrixWorld(true);
  assert.equal(paneBodies([...two.children, ...other.children] as THREE.Mesh[], ['pane-a']).length, 2);
  // a part that comes later moves the middle: the faces are asked again, and look as in the whole
  const sheet = (m: THREE.Mesh) => { const g = m.geometry, n = g.attributes.position.count; g.setIndex(Array.from({ length: n }, (_, i) => i)); return m; }, all = paneBodies(a, ['pane-a'])[0], at = all.getCenter(new THREE.Vector3()), part = sheet(a[0]), p = part.geometry.attributes._pane as THREE.BufferAttribute;
  for (const _ of markPaneSides(part, at)); const { version } = p; for (const _ of markPaneSides(part, at.clone().addScalar(0.1))); assert.equal(p.version, version); for (const _ of markPaneSides(part, at.clone().addScalar(9))); assert.equal(p.version, version + 1);
  // the same window in two houses: the first one tells the faces, the other never asks again
  const first = sheet(shell(1).group.children[0] as THREE.Mesh), second = new THREE.Mesh(first.geometry, first.material), q = first.geometry.attributes._pane as THREE.BufferAttribute; second.position.x = 60; second.updateMatrixWorld(true);
  const before = q.version; for (let i = 0; i < 2; i++) for (const m of [first, second]) for (const _ of markPaneSides(m, at)); assert.equal(q.version, before + 1);
});

void test('a pane that bends far round, or stands askew, has one outer face and one inner face', () => {
  // a slab bent through 150 degrees, whose middle of bend is not the middle of its body: corner by corner one face is both
  const g = new THREE.BufferGeometry(), at: number[] = [], n: number[] = [], index: number[] = [], STEPS = 20;
  for (const face of [1, -1]) for (let i = 0; i <= STEPS; i++) for (const y of [0, 4]) {
    const a = (i / STEPS) * Math.PI * 150 / 180, r = 5 + 0.05 * face; at.push(20 + r * Math.cos(a), y, r * Math.sin(a)); n.push(face * Math.cos(a), 0, face * Math.sin(a));
  }
  for (const face of [0, 1]) for (let i = 0; i < STEPS; i++) { const o = face * (STEPS + 1) * 2 + i * 2; index.push(...(face ? [o, o + 2, o + 1, o + 1, o + 2, o + 3] : [o, o + 1, o + 2, o + 1, o + 3, o + 2])); }
  const count = at.length / 3, half = count / 2; g.setIndex(index);
  g.setAttribute('position', new THREE.Float32BufferAttribute(at, 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(n, 3));
  g.setAttribute('_pane', new THREE.Float32BufferAttribute(Array.from({ length: count }, () => [0.1, 7, 1]).flat(), 3));
  const middle = new THREE.Vector3(18, 1, 6), away = Array.from({ length: half }, (_, i) => n[i * 3] * (at[i * 3] - middle.x) + n[i * 3 + 2] * (at[i * 3 + 2] - middle.z) > 0);
  assert.ok(away.includes(true) && away.includes(false), 'the fault: told by corners the face has two sides');
  const mesh = new THREE.Mesh(g), told = () => Array.from({ length: count }, (_, i) => g.attributes._pane.getY(i));
  assert.ok([...markPaneSides(mesh, middle)].length > 1, 'in portions');
  assert.equal(new Set(told().slice(0, half)).size, 1); assert.equal(new Set(told().slice(half)).size, 1);
  assert.equal(Math.abs(told()[0] - 7), 0.25); assert.equal(told()[0] + told()[half], 14, 'one is outside, the other inside');
  const before = told(), version = (g.attributes._pane as THREE.BufferAttribute).version; for (const _ of markPaneSides(mesh, middle)); assert.deepEqual(told(), before); assert.equal((g.attributes._pane as THREE.BufferAttribute).version, version, 'once for each geometry');
  // the quarter is for the side alone: every shader gets the plain number, so nothing drawn by it jumps when the faces are told apart
  assert.match(CORNER, /number = floor\( _pane\.y \+ 0\.5 \)/); assert.match(CORNER, /vPane = vec4\( _pane\.x, number,/);
  // a single sheet is no slab, and keeps its number
  const flat = new THREE.PlaneGeometry(); flat.setAttribute('_pane', new THREE.Float32BufferAttribute([0.1, 3, 1, 0.1, 3, 1, 0.1, 3, 1, 0.1, 3, 1], 3));
  for (const _ of markPaneSides(new THREE.Mesh(flat), middle)); assert.equal(flat.attributes._pane.getY(0), 3);
});

void test('seen from outside by day a pane has more of its colour, at night no more than before', () => {
  const { look, frame } = view('full', pane('pane-1', true)), at = (night: number) => { frame(night); return paneUniforms.uPaneOutside.value; };
  assert.equal(at(0), 0, 'neutral: nothing changes');
  look.values({ glass: { outside: 2 } }); assert.equal(at(0), 2); const dusk = at(0.25); assert.ok(dusk > 0 && dusk < 2); assert.equal(at(1), 0);
  look.dispose(); assert.match(SHARED, /side > 0\.0 \? pow\( left/, 'outer faces alone');
});

void test('panes of one colour share the colour\'s materials, however many things they come in; one that fades, or has another colour, does not; none is left over', () => {
  const panes = [0, 1, 2, 3].map((i) => pane(`pane-${i}`, true)), { look, frame, colours } = view('full', ...panes), glass = panes.map((p) => p.material as THREE.MeshStandardMaterial);
  const kinds = () => new Set(colours().map((c) => c.material)).size; for (const m of glass) m.color.set('#ffffff');
  frame(); assert.equal(colours().length, 12); assert.equal(kinds(), 3, 'four panes, three draws each, three materials');
  const usual = glass[0].opacity; glass[0].opacity = usual / 2; frame(); assert.equal(kinds(), 6, 'the one that fades has its own');
  assert.deepEqual([...new Set(colours().map((c) => c.material.uniforms.uShown.value))].sort(), [0.5, 1], 'and the others do not fade with it');
  glass[0].opacity = usual; frame(); assert.equal(kinds(), 3, 'back among them');
  let gone = 0; const old = new Set(colours().map((c) => c.material)); for (const m of old) m.addEventListener('dispose', () => { gone++; });
  for (const m of glass) m.color.set('#80ff80'); frame(); assert.equal(kinds(), 3); assert.equal(gone, 3, 'the old colour is let go');
  assert.ok(colours().every((c) => c.material.uniforms.uColour.value.equals(glass[0].color)));
  look.dispose();
});
