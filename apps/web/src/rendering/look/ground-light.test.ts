import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { HALL_DEEP, hallPlan } from './hall-light.ts';
import { VolumeFill, volumeGrid, type VolumeBox } from './light-volume.ts';
import { ShellMask, type ShellPart } from './shell-mask.ts';
import { AHEAD, ASKED, ASKS_GLSL, commonLevel, FADED, floorLight, GroundLight, HIGH_GLSL, UNDER_GLSL, groundAhead, groundLight, type GroundLightNow, groundMiddle, heights, HEIGHTS_GLSL, INDOORS_GLSL, IN_THE_HALL, LAYERS, layerHeight, leftAt, lostAt, sortScene, lightChanged, ROOF_HIGH_GLSL, SHELL_READ, toneOf, WALLS_READ, WALLS_UP, wideAt } from './ground-light.ts';
import './index.ts';
import { lookFrames, lookPatches, type LookFrameContext, type LookShader } from './registry.ts';
import { volumeShell } from './groups/volume.ts';
import { resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { installNightLighting } from '../../light/WorldNightLights.ts';

void test('the map lies in front of the viewer, on whole steps, and stays until the viewer is well away', () => {
  const at = groundMiddle({ x: 3, z: 1 }, { x: 103, z: 1 }, 128, null);
  assert.deepEqual(at, { x: 32, z: 0 });
  assert.equal(groundMiddle({ x: 12, z: 5 }, { x: 112, z: 5 }, 128, at), at, 'a few steps on it is the same map');
  const next = groundMiddle({ x: 23, z: 1 }, { x: 123, z: 1 }, 128, at);
  assert.notEqual(next, at); assert.equal(next.x % 8, 0);
  assert.deepEqual(groundMiddle({ x: 0, z: 0 }, { x: 0, z: 0 }, 128, null), { x: 0, z: 0 }, 'looking straight down');
  assert.deepEqual(groundMiddle({ x: 0, z: 0 }, { x: 8, z: 0 }, 128, null), { x: 8, z: 0 }, 'not past what it looks at');
});

void test('whatever wears the look of the ground is ground, also a mesh no record names', () => {
  const [bounce, ground] = ['bounce', 'ground'].map((id) => lookPatches().find((p) => p.id === id)!), record = resolveLook('full', { bounce: { strength: 1 }, ground: { of: ['land *'] } });
  const sand = new THREE.MeshStandardMaterial(), stone = new THREE.MeshStandardMaterial(), mesh = (m: THREE.Material, name: string) => Object.assign(new THREE.Mesh(new THREE.BufferGeometry(), m), { name });
  const lit = (m: THREE.Material, name: string) => bounce.applies(m, mesh(m, name), record, 'full'), was = ground.applies;
  assert.ok(lit(sand, 'a bank nobody has heard of')); assert.ok(!lit(sand, 'land 3'));
  ground.applies = (m) => m === sand;
  try { assert.ok(!lit(sand, 'a bank nobody has heard of')); assert.ok(lit(stone, 'a stone on it')); } finally { ground.applies = was; }
});

void test('the light has faded out before the end of the map, wherever the viewer is when the map moves on', () => {
  let at: ReturnType<typeof groundMiddle> | null = null, most = 0;
  for (let i = 0; i < 4000; i++) {
    const turn = i * 0.013, eye = { x: i * 0.11, z: 30 * Math.sin(i / 90) }, target = { x: eye.x + 50 * Math.cos(turn), z: eye.z + 50 * Math.sin(turn) };
    at = groundMiddle(eye, target, 128, at); const now = groundAhead(eye, target, 128);
    most = Math.max(most, Math.abs(now.x - at.x), Math.abs(now.z - at.z));
  }
  assert.ok(most > 5 && most + FADED * 128 < 64, String(most));
});

void test('layers start at the ground, end at the top and lie closer together near the ground', () => {
  const all = Array.from({ length: LAYERS }, (_, i) => layerHeight(i, 60));
  assert.equal(all[0], 0); assert.ok(Math.abs(all.at(-1)! - 60) < 1e-9);
  for (let i = 2; i < LAYERS; i++) assert.ok(all[i] - all[i - 1] > all[i - 1] - all[i - 2]);
});

void test('the level is the one most of the ground is at, whatever stands or falls away beside it', () => {
  assert.equal(commonLevel([-2.2, -2.2, -2.2, 14, -30, NaN, -2.2]), -2.2);
  assert.equal(commonLevel([NaN]), null);
});

void test('sky, bodies and glow are no ground, light comes through glass, and the key tells when something comes or goes', () => {
  const scene = new THREE.Scene(), box = new THREE.BoxGeometry(), add = (name: string, m: THREE.Material, mesh = new THREE.Mesh(box, m)) => { mesh.name = name; scene.add(mesh); return mesh; };
  const floor = add('floor', new THREE.MeshStandardMaterial()), pane = add('pane', new THREE.MeshStandardMaterial({ transparent: true })), halo = add('halo', new THREE.MeshBasicMaterial({ blending: THREE.AdditiveBlending }));
  const body = add('body', new THREE.MeshStandardMaterial(), new THREE.SkinnedMesh(box, new THREE.MeshStandardMaterial())), hidden = add('hidden', new THREE.MeshStandardMaterial()); hidden.visible = false;
  const grown = add('published plant, drawn by another', new THREE.MeshStandardMaterial()), stones = add('stones round the viewer', new THREE.MeshStandardMaterial()); grown.userData.undrawn = true; stones.userData.lookGround = true;
  const sky = new THREE.Group(), dome = new THREE.Mesh(box, new THREE.MeshBasicMaterial()); sky.name = 'atmosphere (test)'; sky.add(dome); scene.add(sky);
  const hemi = new THREE.HemisphereLight(); scene.add(hemi); floor.onBeforeRender = () => {};
  const was = sortScene(scene);
  assert.deepEqual(new Set(was.left), new Set([halo, body, grown, stones, dome])); assert.deepEqual(was.clear, [pane]); assert.deepEqual(was.hooked, [floor]); assert.deepEqual(was.lights, [hemi]);
  assert.equal(sortScene(scene).key, was.key);
  add('bench', new THREE.MeshStandardMaterial()); assert.notEqual(sortScene(scene).key, was.key);
});

void test('one lookup in every lit material on full, none on phones, and off by default', () => {
  installNightLighting();
  const patch = lookPatches().find((p) => p.id === 'bounce')!, lit = new THREE.MeshStandardMaterial(), world = WORLD_LOOKS['verdelis-eden-1'];
  assert.equal(patch.applies(lit, null, resolveLook('full', {}), 'full'), false);
  assert.equal(patch.applies(lit, null, resolveLook('phone', world), 'phone'), false);
  assert.equal(patch.applies(lit, null, resolveLook('full', world), 'full'), true);
  assert.equal(patch.applies(new THREE.MeshBasicMaterial(), null, resolveLook('full', world), 'full'), false);
  const land = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial()); land.name = 'far land: ground';
  assert.equal(patch.applies(land.material, land, resolveLook('full', world), 'full'), false, 'the ground gets none, and has no sampler left for it');
  const floor = lookPatches().find((p) => p.id === 'floor-light')!, text = { fragmentShader: THREE.ShaderLib.standard.fragmentShader, vertexShader: THREE.ShaderLib.standard.vertexShader, uniforms: {} } as unknown as Parameters<NonNullable<typeof patch.patch>>[0];
  assert.equal(floor.applies(land.material, land, resolveLook('full', world), 'full'), false, 'nor the hall\'s light, until it wears the look\'s own surface, whose picture carries it'); assert.equal(floor.applies(lit, null, resolveLook('full', world), 'full'), false);
  assert.equal(floor.applies(land.material, land, resolveLook('phone', world), 'phone'), false); assert.equal(floor.patch!(text, { material: lit, record: resolveLook('full', world), tier: 'full' }), true);
  assert.equal(text.fragmentShader.match(/\bsampler\w+/g)?.length, THREE.ShaderLib.standard.fragmentShader.match(/\bsampler\w+/g)?.length, 'without one more texture where it has none to spare'); assert.match(text.vertexShader, /vFloorLight = texelFetch\( uGroundBend/);
  assert.equal(floor.uniforms!.uGroundBend, lookPatches().find((p) => p.id === 'ground')!.uniforms!.uGroundBend, 'the same picture, one unit');
  for (const name of ['standard', 'lambert', 'phong', 'toon'] as const) {
    const shader = { fragmentShader: THREE.ShaderLib[name].fragmentShader, vertexShader: THREE.ShaderLib[name].vertexShader, uniforms: {} } as Parameters<NonNullable<typeof patch.patch>>[0];
    assert.equal(patch.patch!(shader, { material: lit, record: resolveLook('full', world), tier: 'full' }), true, name);
    assert.equal(shader.fragmentShader.match(/(textureLod|texelFetch)\( uGroundLight/g)!.length, 4, 'the place, the hall\'s edge, what is granted, the walls'); assert.match(shader.fragmentShader, /c\.a > 0\.0 && c\.a < 11\.99 \? textureLod/, 'the second only near a hall\'s walls');
  }
  assert.equal(groundLight.uGroundLightOn.value, 0);
});

void test('a wall of the hall reads the light of a wall, everything else the hall\'s, each in one read', () => {
  installNightLighting();
  const [bounce, wall] = ['bounce', 'hall-wall'].map((id) => lookPatches().find((p) => p.id === id)!), of = (name: string, more = {}) => new THREE.MeshStandardMaterial({ name, ...more }), eden = resolveLook('full', WORLD_LOOKS['verdelis-eden-1']);
  const is = (m: THREE.Material, record = eden, tier: 'full' | 'phone' = 'full') => wall.applies(m, null, record, tier);
  assert.deepEqual([is(of('eden-ceramic')), is(of('eden-glass', { transparent: true })), is(of('stone')), is(of('eden-ceramic'), resolveLook('phone', WORLD_LOOKS['verdelis-eden-1']), 'phone')], [true, false, false, false]);
  for (const id of ['eden-2026-1', 'mars-2027-1']) assert.equal(is(of('eden-ceramic'), resolveLook('full', WORLD_LOOKS[id])), false, 'no hall is named there');
  const text = (patches: typeof bounce[]) => { const shader = { fragmentShader: THREE.ShaderLib.standard.fragmentShader, vertexShader: THREE.ShaderLib.standard.vertexShader, uniforms: {} } as Parameters<NonNullable<typeof bounce.patch>>[0]; for (const p of [...patches].sort((a, b) => a.order - b.order)) assert.equal(p.patch!(shader, { material: of(''), record: eden, tier: 'full' }), true, p.id); return shader.fragmentShader; };
  const plain = text([bounce]), side = text([bounce, wall]), reads = (s: string) => s.match(/(textureLod|texelFetch)\( uGroundLight/g)!.length;
  assert.equal(side.replace(SHELL_READ, WALLS_READ), plain); assert.notEqual(side, plain); assert.equal(reads(side), reads(plain));
  // the place it reads, in texels: upright the third, facing up the second, always in the middle of the layer that is no place
  const at = (y: number, foot = 0) => (new Function('max', 'n', 'foot', `return ${SHELL_READ.match(/vec3\((.*)\), 0\.0/)![1].replace(/^/, '[').replace(/$/, ']')}`) as (...a: unknown[]) => number[])(Math.max, { y }, foot);
  for (const [y, x] of [[0, 2.5], [-0.6, 2.5], [1, 1.5]]) { const [u, v, w] = at(y); assert.ok(Math.abs(u * 96 - x) < 1e-4 && Math.abs(v * 96 - 0.5) < 1e-4 && Math.abs(w * (LAYERS + 1) - LAYERS - 0.5) < 1e-4, `${y}: ${u * 96}`); assert.ok(Math.abs(at(y, 1)[1] * 96 - 1.5) < 1e-4 && at(y, 1)[0] === u, 'down at the floor the row over it, in the same one read'); }
});

void test('a new map is drawn over a dozen frames, in one even light, and the page finds everything as it left it', async () => {
  const scene = new THREE.Scene(), box = new THREE.BoxGeometry(), floor = new THREE.Mesh(box, new THREE.MeshStandardMaterial()), body = new THREE.SkinnedMesh(box, new THREE.MeshStandardMaterial());
  const sun = new THREE.DirectionalLight(0xffeecc, 3), hemi = new THREE.HemisphereLight(0x8899ff, 0x554433, 0.7), hook = () => {};
  scene.add(floor, body, sun, hemi); scene.fog = new THREE.FogExp2(0x999999, 0.01); scene.background = new THREE.Color(0x123456); scene.environmentIntensity = 0.7; floor.onBeforeRender = hook; scene.updateMatrixWorld(true);
  let target: unknown = null, clear = 0x777777, depth = 1; const drawn: string[] = [];
  const renderer = { toneMappingExposure: 1.3, autoClear: true, shadowMap: { autoUpdate: true, needsUpdate: false }, getPixelRatio: () => 1, getRenderTarget: () => target, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, setRenderTarget: (t: unknown) => { target = t; }, initRenderTarget: () => {},
    getClearColor: (c: THREE.Color) => c.setHex(clear), getClearAlpha: () => 1, setClearColor: (c: THREE.Color | number) => { clear = typeof c === 'number' ? c : c.getHex(); }, state: { buffers: { depth: { setClear: (d: number) => { depth = d; } } } },
    render: (s: THREE.Scene) => { if (s !== scene) return; assert.equal(body.layers.mask, 0); assert.equal(renderer.shadowMap.autoUpdate, false); assert.notEqual(floor.onBeforeRender, hook);
      if (s.overrideMaterial) { assert.equal(depth, 0); drawn.push('height'); } else { assert.equal(depth, 1); assert.equal(sun.intensity, 0); assert.equal(hemi.intensity, Math.PI); assert.equal(s.environmentIntensity, 0); drawn.push('colour'); } } };
  const light = new GroundLight(), now = { renderer, scene, eye: new THREE.Vector3(), target: new THREE.Vector3(20, 0, 0), light: { sun, baked: null, hemi }, dt: 0.1, seconds: 0, shot: false, tuning: { strength: 1, lamps: 1, walls: 1, across: 128, cut: 2.4, roof: 6, high: 60 }, lamps: null, shell: null, groundHeight: (x: number) => (x > 40 ? null : -2) } as unknown as GroundLightNow;   // and no way to read anything back
  const same = () => { assert.deepEqual([body.layers.mask, floor.onBeforeRender === hook, sun.intensity, hemi.intensity, hemi.color.getHex(), hemi.groundColor.getHex(), scene.environmentIntensity, (scene.fog as THREE.FogExp2).density, scene.overrideMaterial, scene.matrixWorldAutoUpdate, renderer.toneMappingExposure, renderer.shadowMap.autoUpdate, clear, depth, target],
    [1, true, 3, 0.7, 0x8899ff, 0x554433, 0.7, 0.01, null, true, 1.3, true, 0x777777, 1, null]); };
  for (let i = 0; i < 14; i++) { const before = drawn.length; light.frame(now); same(); assert.ok(drawn.length - before <= 1, 'one draw of the scene a frame'); await Promise.resolve(); await Promise.resolve(); now.seconds += 0.1; }
  assert.deepEqual(drawn, [...Array(4).fill('colour'), ...Array(4).fill('height')]); assert.equal(light.drawings, 1);
  assert.ok(groundLight.uGroundLightOn.value > 0 && groundLight.uGroundLightOn.value < 1, 'it comes up softly'); assert.equal(groundLight.uGroundLightMin.value.y, -2.5);
  now.seconds = 60; for (let i = 0; i < 3; i++) light.frame(now); assert.equal(light.drawings, 1, 'nothing came or went');
  // a quarter that lacked a program is drawn again, and no light is made of it before
  const other = new GroundLight(), wants: boolean[] = [], lacks = { ...now, whole: (draw: () => void) => { draw(); return wants.shift() ?? true; } }; drawn.length = 0; wants.push(false, false, true, true, true, true, false);
  for (let i = 0; i < 10; i++) { other.frame(lacks); same(); } assert.equal(other.drawings, 0); assert.deepEqual(drawn, [...Array(6).fill('colour'), ...Array(4).fill('height')]);
  other.frame(lacks); assert.equal(drawn.length, 11); assert.equal(other.drawings, 1); other.dispose(); light.frame(now);
  // the ground of the first one in the rough, while programs are being linked, its roofs never; then all in full, and the light stays on meanwhile
  let roughly = 0, fully = 0; const early = new GroundLight(), first = { ...now, seconds: 0, roughly: (draw: () => void) => { roughly++; draw(); return true; }, whole: (draw: () => void) => { fully++; draw(); return true; } } as GroundLightNow;
  for (let i = 0; i < 30; i++) { early.frame(first); same(); await Promise.resolve(); } assert.deepEqual([early.drawings, roughly, fully], [1, 4, 4]); const on = groundLight.uGroundLightOn.value; assert.ok(on > 0);
  early.renew(); first.roughly = null; for (let i = 0; i < 12; i++) { early.frame(first); same(); assert.ok(groundLight.uGroundLightOn.value >= on, 'never dark in between'); await Promise.resolve(); } assert.deepEqual([early.drawings, roughly, fully], [2, 4, 12]); early.dispose(); light.frame(now);
  // a roof whose program never comes keeps the first one waiting for ten seconds, no longer, also when the rest is linked already
  for (const roughly of [(draw: () => void) => { draw(); return true; }, null]) {
    // only the roofs are drawn with a material laid over everything: those are never whole
    let roofs = false; const { render: plain } = renderer; renderer.render = (o) => { if (o === scene) roofs = !!o.overrideMaterial; plain(o); };
    const never = new GroundLight(), stuck = { ...now, seconds: 0, roughly, whole: (draw: () => void) => { roofs = false; draw(); return !roofs; } } as unknown as GroundLightNow;
    for (; !never.drawings && stuck.seconds < 20; stuck.seconds += 0.1) { never.frame(stuck); await Promise.resolve(); } assert.ok(stuck.seconds > 10 && stuck.seconds < 11, `${roughly ? 'before' : 'after'}: ${stuck.seconds}`); never.dispose(); renderer.render = plain; light.frame(now);
  }
  // while nothing changes it hardly works at all; a new light wakes it
  const { render } = renderer, fills = (frames: number, each = () => {}) => { let n = 0; renderer.render = (o) => { if (o !== scene) n++; render(o); }; for (let i = 0; i < frames; i++) { each(); light.frame(now); } renderer.render = render; return n; };
  const rests = () => { const n = fills(80); assert.ok(n >= 10 && n <= 12, `at rest one part in eight frames, the hall's own is two: ${n}`); };
  fills(100); rests(); sun.position.x += 0.01; rests();
  sun.intensity = 2; assert.ok(fills(80) >= 240, 'all of it again'); rests();
  // a sun that goes down slowly: no frame differs from the one before by much, but all of them from what was worked out last
  let slow = 0; assert.ok(fills(20, () => { sun.intensity *= 0.999; slow++; }) <= 4, 'two in a hundred is nothing yet'); assert.ok(fills(100, () => { sun.intensity *= 0.999; slow++; }) >= 240, `awake after ${slow} frames`);
  // a still picture whose hour is set anew: the hall's light is worked out for the new one, too
  now.shot = true; const inside = light as unknown as { follow(n: unknown, settling: boolean): void }, own2 = inside.follow; let followed = 0; inside.follow = function (n, settling) { if (settling) followed++; own2.call(light, n, settling); };
  const many = () => { followed = 0; for (let i = 0; i < 120; i++) light.frame(now); return followed; }; many(); many(); assert.equal(many(), 0, 'settled');
  sun.position.set(-9, 2, -4); assert.ok(many() >= 30, 'the sun stands elsewhere'); assert.equal(many(), 0); scene.environmentIntensity = 0.3; assert.ok(many() >= 30, 'another sky'); scene.environmentIntensity = 0.7; many(); now.shot = false; inside.follow = own2;
  sun.intensity = 3;
  light.dispose(); assert.equal(groundLight.uGroundLightOn.value, 0);
});

void test('a light has changed by its share of what it was, a dark one too', () => {
  assert.equal(lightChanged([1, 0.5, 0.2], [1.02, 0.5, 0.2]), false); assert.equal(lightChanged([1, 0.5, 0.2], [1.05, 0.5, 0.2]), true);
  assert.equal(lightChanged([0, 0, 0], [0.01, 0, 0]), true); assert.equal(lightChanged([], [0, 0, 0]), true); assert.equal(lightChanged([5, 5, 5, 0.1, 0, 0], [5, 5, 5, 0.2, 0, 0]), true, 'each colour for itself');
});

void test('roughness and metalness of one picture are read as one, and two pictures as two', () => {
  const patch = lookPatches().find((p) => p.id === 'one-rough-map')!, record = resolveLook('full', { bounce: { strength: 1 } }), a = new THREE.Texture(), b = new THREE.Texture();
  const on = (roughnessMap: THREE.Texture | null, metalnessMap: THREE.Texture | null, r = record) => patch.applies(new THREE.MeshStandardMaterial({ roughnessMap, metalnessMap }), null, r, 'full');
  assert.equal(on(a, a), true); assert.equal(on(a, b), false); assert.equal(on(null, null), false); assert.equal(on(a, a, resolveLook('full')), false);
  const shader = { vertexShader: '', fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as unknown as LookShader; patch.patch!(shader, { material: new THREE.MeshStandardMaterial(), record, tier: 'full' });
  const text = shader.fragmentShader, at = (s: string) => text.indexOf(s);
  assert.ok(at('#include <metalnessmap_pars_fragment>') < at('#define metalnessMap roughnessMap')); assert.ok(at('#define metalnessMap roughnessMap') < at('#include <metalnessmap_fragment>') && at('#include <metalnessmap_fragment>') < at('#undef metalnessMap'));
});

void test('a shell without a hall is walked once, not every frame, and once more after the values changed', () => {
  let asked = 0, shot = true; const mask = { at: () => { asked++; return 0; }, fits: () => false, outside: () => true, box: [0, 0, 0, 4, 4, 4], grid: { nx: 2, ny: 2, nz: 2, dx: 2, dy: 2, dz: 2 } };
  const light = new GroundLight(), enter = () => (light as unknown as { enter(now: unknown): void }).enter({ shell: { mask }, tuning: { walls: 1 }, shot });
  enter(); assert.equal(asked, 8); enter(); enter(); assert.equal(asked, 8);
  light.forget(); enter(); assert.equal(asked, 16);
  // a page that runs works on it for a moment a frame and has no hall until it is done; another shell meanwhile starts anew
  const now = performance.now, wide = { ...mask, at: () => { asked++; return 1; }, grid: { ...mask.grid, nz: 40 } }, plain = light as unknown as { hall: object | null }; let clock = 0; shot = false; asked = 0;
  performance.now = () => (clock += 3);
  try { mask.at = wide.at; mask.grid = wide.grid; light.forget(); enter(); assert.ok(asked > 0 && asked < 40); assert.equal(plain.hall, null); for (let i = 0; i < 200 && !plain.hall; i++) enter(); assert.ok(plain.hall); assert.equal(asked, 160, 'each cell once'); } finally { performance.now = now; }
  light.dispose();
});

/** How much a side at a place, facing some way, counts as in the hall of these walls: through the mask, the plan and the light's own grid, as the shaders read them. */
function inHallOf(parts: ShellPart[], box: VolumeBox) {
  const mask = new ShellMask(box, volumeGrid(box, 2.2), parts, 10); mask.step(); assert.ok(mask.closed); const { deep, nx, ny, nz } = hallPlan(mask)!, { dx, dy, dz } = mask.grid, foot = box[1] + 0.5, high = 60, cells = 96, across = 256;
  const between = (n: number, u: number) => { const v = Math.min(n - 1, Math.max(0, u - 0.5)), i = Math.min(n - 2, Math.floor(v)); return [i, v - i] as const; };
  const deepAt = (p: readonly number[]) => { const q = p.map((v, i) => Math.min(box[i + 3], Math.max(box[i], v))), [i, f] = between(nx, (q[0] - box[0]) / dx), [j, g] = between(ny, (q[1] - box[1]) / dy), [k, h] = between(nz, (q[2] - box[2]) / dz); let all = 0;
    for (let n = 0; n < 8; n++) all += (n & 1 ? f : 1 - f) * (n & 2 ? g : 1 - g) * (n & 4 ? h : 1 - h) * deep[((k + (n >> 2)) * ny + j + ((n >> 1) & 1)) * nx + i + (n & 1)] * 2 * HALL_DEEP / 255;
    return Math.max(0, all - Math.hypot(...p.map((v, n) => v - q[n]))); };
  const known = new Map<number, number>(), cell = (i: number, l: number, k: number) => { const n = (k * cells + i) * LAYERS + l; let v = known.get(n); if (v === undefined) known.set(n, v = deepAt([((i + 0.5) / cells - 0.5) * across, foot + layerHeight(l, high), ((k + 0.5) / cells - 0.5) * across])); return v; };
  const look = ([x, y, z]: readonly number[]) => { const [i, f] = between(cells, (x / across + 0.5) * cells), [k, h] = between(cells, (z / across + 0.5) * cells), [l, g] = between(LAYERS, Math.min(1, Math.log2(1 + Math.max(0, y - foot) / 1.5) / Math.log2(1 + high / 1.5)) * (LAYERS - 1) + 0.5); let all = 0;
    for (let n = 0; n < 8; n++) all += (n & 1 ? f : 1 - f) * (n & 2 ? g : 1 - g) * (n & 4 ? h : 1 - h) * cell(i + (n & 1), l + ((n >> 1) & 1), k + (n >> 2));
    return all; };
  const [, low, top] = IN_THE_HALL.match(/smoothstep\( ([\d.]+), ([\d.]+), deep \)/)!.map(Number);
  return (at: readonly number[], n: readonly number[]) => { const t = Math.min(1, Math.max(0, (look(at.map((v, i) => v + AHEAD * n[i])) - low) / (top - low))); return t * t * (3 - 2 * t); };
}
/** A vault 80 m long turned out of the grid by `turn`: walls to 18 m, there a bulge 6 m out over them, and a roof on it; a wall closes each
 *  end; and a pillar stands before one wall, 5 m clear of it: the ball does not fit between them. */
function vault(turn: number) {
  const outline: [number, number][] = [[22, -2], [22, 18], [28, 22], [28, 34], [14, 42], [-14, 42], [-28, 34], [-28, 22], [-22, 18], [-22, -2]], [c, s] = [Math.cos(turn), Math.sin(turn)], place = (u: number, y: number, along: number) => [u * c - along * s, y, u * s + along * c];
  const corners: number[][] = [], four = (a: number[], b: number[], d: number[], e: number[]) => corners.push(a, b, d, b, d, e);
  for (let i = 1; i < outline.length; i++) { const [a, b] = [outline[i - 1], outline[i]]; four(place(...a, -40), place(...b, -40), place(...a, 40), place(...b, 40)); }
  for (const end of [-40, 40]) for (let i = 0; i < outline.length / 2 - 1; i++) { const m = outline.length - 1 - i; four(place(...outline[i], end), place(...outline[i + 1], end), place(...outline[m], end), place(...outline[m - 1], end)); }
  four(place(27, -2, 4), place(27, 18, 4), place(27, -2, 9), place(27, 18, 9));
  return { part: { triangles: corners.length / 3, corner: (i) => i, vertices: corners.length, at: (v, out) => { out.set(corners[v]); } } satisfies ShellPart, place, way: (u: number, y: number) => [u * c, y, u * s] };
}
// up to its full height, under what hangs over it and behind a pillar, and never over in a line
void test('the outer side of a hall\'s wall is outside down to its foot, wherever the grid\'s cells fall, and its inner side inside', () => {
  const slope = Math.hypot(4, 6), spots: readonly (readonly [number, number, readonly [number, number]])[] = [...[-1.5, 0, 3, 7, 11, 15].map((h) => [22, h, [1, 0]] as const), [25, 20, [4 / slope, -6 / slope]], [28, 25, [1, 0]], [28, 31, [1, 0]]];
  for (const turn of [0, 0.2, 0.45, 0.785]) {
    const { part, place, way } = vault(turn), share = inHallOf([part], [-76, -3, -76, 76, 50, 76]);
    for (let along = -30; along <= 30; along += 2.3) {
      for (const [u, y, n] of spots) for (const side of [1, -1]) {
        const at = (off: number) => place(side * (u + off * n[0]), y + off * n[1], along), out = share(at(0.5), way(side * n[0], n[1])), into = share(at(-0.5), way(-side * n[0], -n[1])), where = `${turn} ${along.toFixed(1)} ${side * u} ${y}`;
        assert.ok(out < 0.2, `outer side ${where}: ${out}`); assert.ok(into > 0.8, `inner side ${where}: ${into}`);
      }
      // up the outer side to the bulge: never a line
      for (let y = -1.5, was = share(place(22.5, y, along), way(1, 0)); y < 17; y += 0.25) { const v = share(place(22.5, y, along), way(1, 0)); assert.ok(Math.abs(v - was) < 0.1, `${turn} ${along} ${y}: ${was} to ${v}`); was = v; }
    }
  }
});

/** Sums in GLSL with nothing but numbers in them, done here. */
const sum = (glsl: string, given: Record<string, number>) => (new Function('smoothstep', 'max', 'min', ...Object.keys(given), `return ${glsl}`) as (...a: unknown[]) => number)((a: number, b: number, x: number) => THREE.MathUtils.smoothstep(x, a, b), Math.max, Math.min, ...Object.values(given));
void test('the grid tells a hall by a height over 0 and another roof by one under 0, and a roof nobody asked for not at all', () => {
  const cell = { walled: 0, deep: 0, uRoofs: 1, covered: 1, roofHigh: 3.3 }, room = sum(HIGH_GLSL, cell), under = (number: number, high: number) => sum(UNDER_GLSL, { number, high });
  assert.equal(room, -3.3); assert.equal(sum(HIGH_GLSL, { ...cell, walled: 0.6, deep: 5 }), 5, 'a hall keeps how deep it is there');
  assert.equal(sum(HIGH_GLSL, { ...cell, uRoofs: 0 }) + 0, 0); assert.equal(sum(HIGH_GLSL, { ...cell, covered: 0 }) + 0, 0);
  assert.equal(under(room, 0.5), 1, 'the floor'); assert.equal(under(room, 3.4), 0, 'the top of the roof'); assert.equal(under(12, 3), 0, 'in a hall'); assert.equal(under(0, 0.5), 0, 'in the open');
  const asks = (up: number, facing: number) => sum(ASKS_GLSL, { up, facing });
  assert.equal(under(room, asks(3.3, -1)), 1, 'the ceiling, which is the roof the grid knows'); assert.ok(under(room, asks(3.3, -0.8)) > 0.9, 'a sloping one'); assert.equal(under(room, asks(3.4, 1)), 0, 'the top of the roof');
  assert.equal(under(0, asks(0.7, -1)), 0, 'the lower side of a bench in the open'); assert.equal(asks(2, 0), 2, 'a wall');
});
void test('a house of two storeys is indoors on both: its lowest ceiling alone would put the upper one on a roof, in the open', () => {
  const uCut = 2.4, uRoof = 8.4, m = heights(); assert.equal(m.blendEquation, THREE.MaxEquation); assert.equal(m.depthTest, false, 'nothing hides anything');
  // what is over one place, metres over the ground: ceiling, floor upstairs, a ceiling there, the roof; the card keeps the largest of each
  const seen = (over: number[]) => HEIGHTS_GLSL.map((glsl) => over.reduce((most, vHigh) => Math.max(most, sum(glsl, { vHigh, uRoof, uCut })), 0));
  const grid = (over: number[], tops = true) => { const [low, any, top] = seen(over); assert.equal(any, 1); return sum(HIGH_GLSL, { walled: 0, deep: 0, uRoofs: 1, covered: 1, roofHigh: sum(ROOF_HIGH_GLSL.replace('uMin.y', 'foot'), { lowest: uRoof - low, highest: tops ? uCut + top : uCut, foot: -0.5 }) }); };
  const inside = (number: number, up: number, facing: number) => sum(UNDER_GLSL, { number, high: sum(ASKS_GLSL, { up: up + 0.5, facing }) }), near = (a: number, b: number, what: string) => assert.ok(Math.abs(a - b) < 1e-9, `${what}: ${a}`);
  const house = [2.8, 3, 5.8, 6], before = grid(house, false), now = grid(house); near(before, -3.3, 'the first ceiling'); near(now, -6.5, 'the top of the house'); near(grid([...house].reverse()), now, 'drawn in any order');
  for (const [what, up, facing] of [['floor', 0, 1], ['wall', 1.7, 0], ['ceiling', 2.8, -1]] as const) for (const number of [before, now]) near(inside(number, up, facing), 1, `${what} downstairs`);
  for (const [what, up, facing] of [['floor', 3, 1], ['wall', 4.7, 0], ['ceiling', 5.8, -1]] as const) { near(inside(before, up, facing), 0, `${what} upstairs, by the first ceiling`); near(inside(now, up, facing), 1, `${what} upstairs`); }
  near(inside(now, 6, 1), 0, 'the top of the roof'); near(inside(now, 5.99, 0.7), 0, 'a slope of it'); near(grid([2.8, 3]), -3.5, 'a house of one storey ends at its own top');
  near(inside(grid([2.8, 3, 14.2]), 13, 0), 1, 'the fifth storey, over the height at which roofs are looked for'); assert.deepEqual(seen([12]).slice(0, 2), [0, 0], 'a crown high up is no roof');
});
void test('over a tree beside a house the light from below is that of the open ground; under it, and in the house, as it was', () => {
  const indoors = (inside: number, above: number, open: number) => sum(INDOORS_GLSL, { inside, above, open });
  assert.equal(indoors(1, 1, 1), 0, 'over the tree'); assert.equal(indoors(1, 0, 1), 1, 'under it'); assert.equal(indoors(0, 1, 1), 0, 'on the lawn');
  for (const above of [0, 1]) assert.equal(indoors(1, above, 0), 1, 'in the house, on any floor');
});
void test('the pass with loops in loops names the level of every read, and that is the same picture: what it reads has one level', () => {
  type Inside = Record<'roof' | 'flat' | 'wide', THREE.WebGLRenderTarget> & { tops: THREE.ShaderMaterial }; const light = new GroundLight() as unknown as Inside, { fragmentShader } = light.tops;
  assert.ok(fragmentShader.includes('textureLod( uRoof')); assert.doesNotMatch(fragmentShader, /texture2D\(|texture\(/);
  for (const name of ['roof', 'flat', 'wide'] as const) { assert.equal(light[name].texture.generateMipmaps, false, name); assert.equal(light[name].texture.minFilter, THREE.LinearFilter, name); }
});
void test('rooms wait for a closed hall that is to come: its own roof is none of theirs', () => {
  const light = new GroundLight() as unknown as { hall: { mask: object; seen: boolean } | null; noHall: object | null; rooms(now: unknown): boolean }, mask = {}, now = (more: object) => ({ tuning: { roofs: 1 }, shell: null, noHall: false, ...more });
  assert.equal(light.rooms(now({ noHall: true })), true, 'no hall is named, or it is not there'); assert.equal(light.rooms(now({})), false, 'its walls are still summed up');
  light.hall = { mask, seen: false }; assert.equal(light.rooms(now({ shell: { mask } })), false, 'not looked at all round yet'); light.hall.seen = true; assert.equal(light.rooms(now({ shell: { mask } })), true);
  light.hall = null; light.noHall = mask; assert.equal(light.rooms(now({ shell: { mask } })), true, 'its walls hold no hall'); assert.equal(light.rooms(now({ noHall: true, tuning: { roofs: 0 } })), false, 'nobody asks');
});
void test('without a value for roofs a material is as it was; with one it asks before the light from below is put in', () => {
  const [bounce, roofs] = ['bounce', 'roofs'].map((id) => lookPatches().find((p) => p.id === id)!), m = new THREE.MeshStandardMaterial(), mesh = new THREE.Mesh(new THREE.BufferGeometry(), m);
  const on = (k: object) => roofs.applies(m, mesh, resolveLook('full', { bounce: k }), 'full');
  assert.deepEqual([on({ strength: 1 }), on({ roofs: 0.6 }), on({ strength: 1, roofs: 0.6 })], [false, false, true]);
  for (const look of Object.values(WORLD_LOOKS)) assert.equal(resolveLook('full', look).bounce.roofs, 0);
  installNightLighting();
  const shader = { vertexShader: '', fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as unknown as LookShader; const of = { material: m, record: resolveLook('full', { bounce: { strength: 1, roofs: 0.6 } }), tier: 'full' as const }; assert.ok(roofs.patch!(shader, of) && bounce.patch!(shader, of));
  for (const p of [roofs, bounce]) for (const name of Object.keys(p.uniforms!)) assert.match(shader.fragmentShader, new RegExp(`uniform [^;]*\\b${name}\\b[^;]*;`), `${name} is declared`);
  const at = (t: string) => { const i = shader.fragmentShader.indexOf(t); assert.ok(i > 0, t); return i; };
  assert.ok(at('uniform highp sampler3D uGroundLight') < at('float roofOver(')); assert.ok(at('irradiance *= mix( 1.0, uRoomLight.x') < at('groundLightFor( vEdenNightWorld'));
  assert.ok(at('#define LOOK_ROOMS') < at('float lookRoom = 0.0;') && at('lookRoom = uRoomLight.z') < at('irradiance = mix( irradiance, vec3( dot( irradiance, LOOK_LUMA ) )') && at('vec3( dot( irradiance, LOOK_LUMA ) )') < at('roomLight * dot( iblIrradiance'), 'a room is known, its light loses its colour, and what comes from below takes that');
  const plain = { ...shader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; bounce.patch!(plain, of); assert.ok(!plain.fragmentShader.includes('float lookRoom'), 'without rooms nothing of it is compiled');
});

void test('the outer side of a roofed wall is outside down to its foot, wherever the cells fall, and its inner side inside', () => {
  for (const roofHigh of [3.3, 6.5, 9.6]) for (const across of [128, 256]) for (const slant of [0, 0.3, 0.52, 0.785]) for (let phase = 0; phase < 4; phase += 0.2) for (let along = 0; along < 22; along += 0.7) for (const y of [0.1, 1.3, 2.4]) {
    // a roof that high over the grid's foot on one side of a wall at this slant; what the grid holds of it fades out past its edge as `covered` does
    const cell = across / 96, blur = across / 64, nx = Math.cos(slant), nz = Math.sin(slant), what = `${roofHigh} ${across} ${slant} ${phase} ${along} ${y}`;
    const cellAt = (i: number, j: number) => sum(HIGH_GLSL, { walled: 0, deep: 0, uRoofs: 1, covered: THREE.MathUtils.smoothstep(0.5 + (phase - ((i + 0.5) * nx + (j + 0.5) * nz) * cell) / (2 * blur), 0.2, 0.8), roofHigh });
    const a = (off: number) => { const u = (off * nx - along * nz) / cell - 0.5, v = (off * nz + along * nx) / cell - 0.5, i = Math.floor(u), j = Math.floor(v), f = u - i, g = v - j; return (cellAt(i, j) * (1 - f) + cellAt(i + 1, j) * f) * (1 - g) + (cellAt(i, j + 1) * (1 - f) + cellAt(i + 1, j + 1) * f) * g; };
    const side = (off: number, way: number) => sum(UNDER_GLSL, { number: a(off + way * Math.max(1.5, ASKED * cell)), high: y + 0.5 });
    assert.ok(side(phase, 1) < 0.02, `outer side, ${what}: ${side(phase, 1)}`); assert.ok(side(phase, -1) > 0.85 || y > 2, `inner side, ${what}: ${side(phase, -1)}`);
  }
});

void test('another hall: the light of the last one stays until the new one is looked at all round, and goes over in a second; no hall any more: it goes as softly', () => {
  type Inside = { enter(now: unknown): void; lookRound(now: unknown, h: unknown): void; follow(now: unknown, settling: boolean): void; draw(): void; fill(): void; blend(r: unknown, m: unknown, to: unknown, share: number): void; hall: { mask: unknown; next: number; seen: boolean } | null; coming: { mask: unknown; next: number } | null; walled: number; changing: number; going: boolean; leave(): void };
  const round = () => ({ at: (x: number, y: number, z: number) => Number(Math.hypot(x, y, z) < 20), share: () => 1, fits: () => true, outside: () => false, box: [-24, 0, -24, 24, 24, 24], grid: { nx: 12, ny: 6, nz: 12, dx: 4, dy: 4, dz: 4 } });
  const light = new GroundLight() as unknown as Inside, shares: number[] = []; light.draw = light.fill = () => {}; light.blend = (_r, _m, _to, share) => { shares.push(share); };
  const scene = new THREE.Scene(), sun = new THREE.DirectionalLight(); sun.position.set(0, 5, 1);
  const now = (mask: unknown) => ({ shell: mask ? { mask, is: () => false } : null, tuning: { walls: 1, across: 64 }, shot: false, dt: 1 / 60, scene, renderer: {}, light: { sun, hemi: new THREE.HemisphereLight() } });
  const enter = (mask: unknown, done: () => boolean) => { for (let i = 0; i < 5000 && !done(); i++) light.enter(now(mask)); assert.ok(done()); }, a = round(), b = round();
  enter(a, () => !!light.hall); const first = light.hall!; for (let i = 0; i < 12; i++) light.lookRound(now(a), first); assert.ok(first.seen);
  let frames = 0; while (light.walled < 1 && frames < 500) { light.follow(now(a), false); frames++; } assert.ok(Math.abs(frames - 60 * WALLS_UP) <= 1, `${frames} frames to come up`);
  enter(b, () => !!light.coming); const next = light.coming!; assert.equal(light.hall, first);
  for (let i = 0; i < 12; i++) { assert.equal(light.hall, first); assert.equal(light.walled, 1); light.lookRound(now(b), next); }
  assert.equal(light.hall, next); assert.equal(light.coming, null); assert.equal(light.walled, 1, 'never without'); assert.equal(light.changing, 1);
  shares.length = 0; light.follow(now(b), false); assert.ok(shares[0] > 0 && shares[0] < 0.1, `${shares[0]} in one frame`);
  light.enter(now(null)); assert.equal(light.hall, next); assert.ok(light.going); const was = light.walled; light.follow(now(null), false); assert.ok(was - light.walled > 0 && was - light.walled < 0.02);
  light.leave(); assert.equal(light.hall, null); assert.equal(light.walled, 0);
});

/** A graphics card in numbers: a pass gives a number made of all it is given, blending mixes it with what is there, and what is drawn before the
 *  scene has been seen at all gives none (NaN), which no blending gets rid of. A vector that is missing throws, as in three. */
function reckoner(scene: THREE.Scene, linked: () => boolean) {
  type T = THREE.WebGLRenderTarget; const held = new Map<object, Map<string, number>>(), of = new Map<object, object>(), last = new Map<object, number>(); let target: T | null = null, layer = 0, seen = false, lacking = false, clear = 0;
  const has = (t: T) => { let m = held.get(t); if (!m) { held.set(t, m = new Map()); for (const x of [...t.textures, t.depthTexture]) if (x) of.set(x, t); } return m; };
  const total = (t: object | undefined) => { let n = 0, i = 1; if (t) for (const [k, v] of [...held.get(t) ?? []].sort(([a], [b]) => a < b ? -1 : 1)) n += v * Math.sin(i++ + k.length); return n; };
  const number = (v: unknown): number => v === null || v === undefined ? 0 : typeof v === 'number' ? v : Array.isArray(v) ? v.reduce((n: number, x, i) => n + number(x) * (i + 1), 0) : (v as THREE.Texture).isTexture ? total(of.get(v as object)) : number((v as THREE.Vector3).toArray());
  const text = (t: string) => { let n = 0; for (let i = 0; i < t.length; i++) n = (n * 31 + t.charCodeAt(i)) % 9973; return n / 9973; };
  const renderer = { toneMappingExposure: 1, autoClear: true, shadowMap: { autoUpdate: true, needsUpdate: false }, getPixelRatio: () => 1, getRenderTarget: () => target, getActiveCubeFace: () => layer, getActiveMipmapLevel: () => 0, setRenderTarget: (t: T | null, l = 0) => { target = t; layer = l; if (t) has(t); }, initRenderTarget: has,
    getClearColor: (c: THREE.Color) => c.setHex(clear), getClearAlpha: () => 1, setClearColor: (c: THREE.Color | number) => { clear = typeof c === 'number' ? c : c.getHex(); }, clear: () => { has(target!).set(`${layer}`, clear); }, state: { buffers: { depth: { setClear: () => {} } } },
    render: (what: THREE.Scene, camera: THREE.Camera) => {
      const to = has(target!), { x, y } = target!.viewport;
      if (what === scene) {
        seen = true; let n = 0; scene.traverseVisible((o) => { if ((o as THREE.Mesh).isMesh && o.layers.mask && (!lacking || linked() || !o.userData.late)) n += text(o.name); });
        const value = Math.sin(n + number(camera.matrixWorld.elements) + number(camera.projectionMatrix.elements) + (scene.overrideMaterial ? 1 : 0)); to.set(`at ${x},${y}`, value); last.set(target!, value); return;
      }
      const m = (what.children[0] as THREE.Mesh).material as THREE.ShaderMaterial, u = m.uniforms;
      if (m.name === 'copy with depth') { to.set(`at ${x},${y}`, seen ? last.get(of.get(u.uFrom.value)!)! : NaN); return; }
      for (const [, names] of m.fragmentShader.matchAll(/uniform (?:highp )?(?:vec[234]|mat4) ([^;]+);/g)) for (const name of names.split(',')) if (u[name.trim()]?.value === null) throw new TypeError(`Cannot read properties of null (reading 'x'): ${name}`);
      let n = text(m.fragmentShader); for (const [name, { value }] of Object.entries(u)) n += text(name) * number(value);
      const own = seen ? 0.3 * Math.sin(n) : NaN, share = m.blending === THREE.CustomBlending ? m.blendAlpha : 1, key = `${layer}`; to.set(key, share === 1 && m.blending !== THREE.CustomBlending ? own : own * share + (to.get(key) ?? 0) * (1 - share));
    } };
  return { renderer: renderer as unknown as THREE.WebGLRenderer, rough: (draw: () => void) => { lacking = true; try { draw(); } finally { lacking = false; } return true; }, layers: () => [...held.get(of.get(groundLight.uGroundLight.value as object)!)!].sort(([a], [b]) => Number(a) - Number(b)).map(([, v]) => v) };
}

void test('an error in one of the draws beforehand is said once and costs nothing: the others follow, and the light comes', (t) => {
  const said = t.mock.method(console, 'warn', () => {}), scene = new THREE.Scene(), sun = new THREE.DirectionalLight(), hemi = new THREE.HemisphereLight(); sun.position.set(1, 3, 2); scene.add(sun, hemi, new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())); scene.updateMatrixWorld(true);
  type Inside = { fill(r: unknown, using: unknown, ...to: unknown[]): void; asks: unknown }; const { renderer } = reckoner(scene, () => true), light = new GroundLight(), at = light as unknown as Inside, { fill } = at, tried = new Set<unknown>(); let thrown = 0;
  at.fill = (r, using, ...to) => { tried.add(using); if (using === at.asks && !thrown++) throw new Error('no value yet'); fill.call(light, r, using, ...to); };
  const whole = (draw: () => void) => { draw(); return true; }; assert.equal(light.tried(renderer, whole), true); assert.equal(thrown, 1); assert.ok(tried.size >= 12, `${tried.size}`); assert.equal(said.mock.callCount(), 1);
  const calls = t.mock.method(renderer, 'setRenderTarget'); assert.equal(light.tried(renderer, whole), true); assert.equal(calls.mock.callCount(), 0, 'and it is over once and for all');
  const now = { renderer, scene, eye: new THREE.Vector3(), target: new THREE.Vector3(1, 0, 0), light: { sun, baked: null, hemi }, dt: 0.1, seconds: 0, shot: false, tuning: { strength: 1, lamps: 1, walls: 0, across: 128, cut: 2.4, roof: 6, high: 60, roofs: 0 }, lamps: null, shell: null, groundHeight: () => 0, whole } as unknown as GroundLightNow;
  for (let i = 0; i < 12; i++) light.frame(now); assert.ok(groundLight.uGroundLightOn.value > 0); light.dispose();
});

void test('begun early and in the rough, the light settles to just what it is on a page that waited for every program', (t) => {
  const mask = { at: (x: number, y: number, z: number) => Number(Math.hypot(x, y, z) < 20), share: () => 1, fits: () => true, outside: () => false, box: [-24, 0, -24, 24, 24, 24], grid: { nx: 12, ny: 6, nz: 12, dx: 4, dy: 4, dz: 4 } };
  const now = Object.getOwnPropertyDescriptor(volumeShell, 'now')!; Object.defineProperty(volumeShell, 'now', { configurable: true, get: () => mask }); t.after(() => { Object.defineProperty(volumeShell, 'now', now); });
  const bounce = lookFrames().find((f) => f.id === 'bounce')!, record = resolveLook('full', { bounce: { strength: 1, walls: 1, roofs: 0.6 }, volume: { strength: 1, shell: ['shell'] } });
  const settled = (begunEarly: boolean, all: number) => {
    const scene = new THREE.Scene(), sun = new THREE.DirectionalLight(0xffeecc, 3), hemi = new THREE.HemisphereLight(0x8899ff, 0x554433, 0.7), camera = new THREE.PerspectiveCamera(); sun.position.set(1, 3, 2); scene.add(sun, hemi);
    for (const name of ['floor', 'shell', 'tree', 'house']) { const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ name })); o.name = name; o.userData.late = name === 'tree' || name === 'house'; scene.add(o); } scene.updateMatrixWorld(true);
    let i = 0; const card = reckoner(scene, () => i >= all), values: number[][] = [], on: number[] = [];
    const ctx = { renderer: card.renderer, scene, camera, target: new THREE.Vector3(1, 0, 0), light: { sun, hemi, baked: null }, dt: 1 / 60, seconds: 0, shot: false, changed: false, tier: 'full', daylight: 1, groundHeight: () => -1, record, whole: (draw: () => void) => { draw(); return true; } } as unknown as LookFrameContext;
    const undo = bounce.start!(ctx) as () => void;
    for (; i < 3000; i++) { ctx.seconds = i / 60; ctx.changed = i === 0; ctx.early = !begunEarly && i < all; ctx.roughly = begunEarly && i < all ? card.rough : null; bounce.frame!(ctx); on.push(groundLight.uGroundLightOn.value); if (on[i] > 0 && (i === all - 1 || i === 2999)) values.push(card.layers()); }
    undo(); return { values, first: on.findIndex((v) => v > 0), on };
  };
  const late = settled(false, 480), early = settled(true, 480), last = late.values.at(-1)!;
  assert.ok(late.first >= 480 && early.first < 60, `${late.first}, ${early.first}`); assert.equal(last.length, LAYERS + 1); assert.ok(last.every(Number.isFinite) && new Set(last).size > LAYERS / 2);
  assert.equal(early.values.length, 2); assert.ok(early.values[0].some((v, k) => Math.abs(v - last[k]) > 1e-3), 'in the rough it is another');
  early.values[1].forEach((v, k) => assert.ok(Math.abs(v - last[k]) < 1e-4, `layer ${k}: ${v}, not ${last[k]}`));
  assert.ok(early.on.every((v, k) => k === 0 || v >= early.on[k - 1]), 'never darker on the way');
});

void test('what the lamps give a hall beyond the reach of their grid: with it, a rib high up has what lamps without an end would give it', () => {
  // lamps every 9 m over a floor 171 m wide, and a side that looks down on its middle
  const reach = 28, lamps = Array.from({ length: 19 * 19 }, (_, i) => ({ x: ((i % 19) - 9) * 9, y: 0, z: (Math.floor(i / 19) - 9) * 9, weight: 1, from: 'subject' as const })), fill = new VolumeFill([-4, 0, -4, 4, 48, 4], lamps, { cell: 1, reach, soft: 0, limit: 1e6 }), floor = (19 * 9) ** 2;
  assert.ok(fill.step()); const { nx, ny, dy } = fill.grid, all = 0.75 * 2 * Math.PI * lamps.length / floor;
  for (const up of [8, 14, 20, 26, 34, 44]) {
    const j = Math.floor(up / dy), y = (j + 0.5) * dy, at = ((4 * ny + j) * nx + 4) * 4, shown = Math.max(0, 0.25 * fill.cells[at + 3] - 0.5 * fill.cells[at + 1]), whole = lamps.reduce((s, l) => { const d2 = l.x * l.x + y * y + l.z * l.z; return s + 0.75 * y / d2 ** 1.5; }, 0);
    const both = shown + all * wideAt({ floor }, y) * lostAt(y, reach); assert.ok(both > 0.75 * whole && both < 1.3 * whole, `${up} m up: ${shown.toFixed(4)} shown, ${both.toFixed(4)} with the rest, ${whole.toFixed(4)} in truth`);
  }
  assert.deepEqual([0, 20, 40, -3].map((up) => +leftAt(up, 20).toFixed(3)), [1, 0.5, 0.333, 1]);
  assert.equal(lostAt(0, reach), 0); assert.ok(Math.abs(lostAt(reach, reach) - 1) < 1e-9 && Math.abs(lostAt(99, reach) - 1) < 1e-9);
});

void test('the walls of a hall send each other light in a tone of its own by day, as bright as it was; the floor, the things and the night keep theirs', () => {
  const sun = new THREE.DirectionalLight('#ffffff', 3), up = (y: number) => { sun.position.set(1, y, 0); return sun; }, out = new THREE.Vector4(), tone = { wallsTone: '#ffe6e1', wallsToned: 0.8 };
  toneOf(tone, up(1), out); assert.ok(Math.abs(0.2126 * out.x + 0.7152 * out.y + 0.0722 * out.z - 1) < 1e-6, 'no brighter, no darker'); assert.ok(out.x > out.y && out.y > out.z); assert.equal(out.w, 0.8);
  assert.equal(toneOf(tone, up(-0.1), out).w, 0, 'the lamps keep their colour'); assert.equal(toneOf({}, up(1), out).w, 0, 'nothing unless a world asks'); assert.ok(toneOf({ wallsTone: '#000000', wallsToned: 1 }, up(1), out).toArray().every(Number.isFinite));
  const sums = (new GroundLight() as unknown as { sends: { uniforms: object; fragmentShader?: string; material?: THREE.ShaderMaterial } }).sends, text = sums.fragmentShader ?? sums.material!.fragmentShader;
  const at = text.indexOf('gl_FragCoord.x > 1.0 && gl_FragCoord.x < 2.0'), end = text.indexOf('gl_FragColor', at), line = 'c = mix( c, uTone.rgb * dot( c, luma ), uTone.a );', used = text.indexOf(line); assert.ok(at > 0 && used > at && used < end && text.split('uTone.').length === 3, 'in the light of an upright side of the walls, nowhere else, and as bright as it was');
  // and it reaches the card with every look at the hall
  const light = new GroundLight(), inner = light as unknown as { fill(): void; blend(): void; hall: unknown; grid: object; lit: object; follow(now: object, settling: boolean): void; sends: { uniforms: { uTone: { value: THREE.Vector4 } } } };
  inner.fill = inner.blend = () => {}; inner.grid = { target: null }; inner.lit = { textures: [null, null] };
  inner.hall = { seen: true, lit: true, thick: { through: new THREE.Color(), glow: new THREE.Color() }, mask: { box: [0, 0, 0, 2, 2, 2] }, plan: { floor: 100, high: 10 } };
  const now = (y: number) => ({ renderer: {}, light: { sun: up(y), hemi: new THREE.HemisphereLight() }, tuning: { ...tone, strength: 1, walls: 1, across: 256 }, shot: true, dt: 0.1, scene: new THREE.Scene() });
  inner.follow(now(1), true); assert.deepEqual(inner.sends.uniforms.uTone.value.toArray(), toneOf(tone, up(1), out).toArray()); inner.follow(now(-0.1), true); assert.equal(inner.sends.uniforms.uTone.value.w, 0);
  assert.ok(Object.entries(WORLD_LOOKS).every(([name, w]) => name.startsWith('verdelis') || !JSON.stringify(w).includes('wallsTone')));
});

void test('the floor\'s light goes into the picture the ground shows now, once for each new light and each new picture', () => {
  const light = new GroundLight(), copies: THREE.Texture[] = [], renderer = { getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, setRenderTarget() {}, copyTextureToTexture: (_from: THREE.Texture, into: THREE.Texture) => { copies.push(into); } } as unknown as THREE.WebGLRenderer;
  const inner = light as unknown as { ready: boolean; hall: unknown; walled: number; sentNew: boolean }, [a, b] = [new THREE.Texture(), new THREE.Texture()], bend = floorLight.uGroundBend, sun = new THREE.DirectionalLight('#ffffff', 3); sun.position.set(0, 1, 0);
  const frame = (tuning: object = { wallsDay: 2.5 }) => { light.lightFloor({ renderer, light: { sun } as GroundLightNow['light'], tuning: tuning as GroundLightNow['tuning'] }); return floorLight.uFloorPart.value; };
  assert.equal(frame(), 0, 'no picture yet'); bend.value = a; assert.equal(frame(), 0, 'no hall yet');
  inner.ready = true; inner.walled = 1; inner.hall = { lit: true, mask: { box: [0, 0, 0, 2, 2, 2], grid: { nx: 2, ny: 2, nz: 2, dx: 1, dy: 1, dz: 1 } }, plan: { nx: 2, nz: 2, data: new Float32Array(8).fill(1), middle: new THREE.Vector3(1, 1, 1) } };
  assert.equal(frame(), 1); frame(); assert.deepEqual(copies, [a]);
  inner.sentNew = true; frame(); bend.value = b; assert.equal(frame(), 1); assert.deepEqual(copies, [a, a, b]);
  const part = (degrees: number) => { sun.position.set(Math.cos(degrees * Math.PI / 180), Math.sin(degrees * Math.PI / 180), 0); return frame(); };
  assert.deepEqual([90, 11.8, 0, -5].map(part), [1, 1, 0, 0]); let was = 1; for (let d = 11; d >= 0; d -= 0.5) { const now = part(d); assert.ok(now <= was && was - now < 0.07, `${d}: ${was} to ${now}`); was = now; }
  sun.position.set(0, 1, 0); sun.intensity = 0; assert.equal(frame(), 0, 'at night the floor is lit as the open is'); sun.intensity = 3;
  inner.walled = 0.25; assert.equal(frame(), 0.25, 'comes with the walls\' light'); inner.hall = null; bend.value = a; assert.equal(frame(), 0, 'out of the hall the picture has its own number there'); bend.value = null;
});
