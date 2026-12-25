import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { HALL_DEEP, hallPlan } from './hall-light.ts';
import { VolumeFill, volumeGrid, type VolumeBox } from './light-volume.ts';
import { ShellMask, type ShellPart } from './shell-mask.ts';
import { commonLevel, FADED, floorLight, GROUND_LIGHT_GLSL, GroundLight, groundAhead, groundLight, type GroundLightNow, AHEAD, WALLS_UP, groundMiddle, IN_THE_HALL, LAYERS, layerHeight, sortScene, lightChanged, leftAt, lostAt, wideAt } from './ground-light.ts';
import './index.ts';
import { lookPatches, type LookShader } from './registry.ts';
import { resolveLook } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { installNightLighting } from '../../WorldNightLights.ts';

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
    assert.equal(shader.fragmentShader.split('textureLod( uGroundLight').length, 3); assert.match(shader.fragmentShader, /c\.a > 0\.0 && c\.a < 11\.99 \? textureLod/, 'the second only near a hall\'s walls');
  }
  assert.equal(groundLight.uGroundLightOn.value, 0);
});

void test('a new map is drawn over a dozen frames, in one even light, and the page finds everything as it left it', async () => {
  const scene = new THREE.Scene(), box = new THREE.BoxGeometry(), floor = new THREE.Mesh(box, new THREE.MeshStandardMaterial()), body = new THREE.SkinnedMesh(box, new THREE.MeshStandardMaterial());
  const sun = new THREE.DirectionalLight(0xffeecc, 3), hemi = new THREE.HemisphereLight(0x8899ff, 0x554433, 0.7), hook = () => {};
  scene.add(floor, body, sun, hemi); scene.fog = new THREE.FogExp2(0x999999, 0.01); scene.background = new THREE.Color(0x123456); scene.environmentIntensity = 0.7; floor.onBeforeRender = hook; scene.updateMatrixWorld(true);
  let target: unknown = null, clear = 0x777777, depth = 1; const drawn: string[] = [];
  const renderer = { toneMappingExposure: 1.3, autoClear: true, shadowMap: { autoUpdate: true, needsUpdate: false }, getRenderTarget: () => target, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, setRenderTarget: (t: unknown) => { target = t; }, initRenderTarget: () => {},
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

void test('an upright side in a hall gets the mean of what is over and under it, not the open sky\'s horizon; without wallsSky, and outside, all is as it was', () => {
  // one colour channel of the shader's own lines: what is added to the sky map's light, and what the grid's last layer holds of the walls
  const sum = GROUND_LIGHT_GLSL.match(/if \( hasSkyMap && hall[\s\S]*?return ([\s\S]*?);\n/)![0].replace(/texelFetch\([^;]*?\)\.rgb/g, 'under').replace(/c\.rgb/g, 'c').replace(/vec3\( 0\.0 \)/g, '0').replace(/n\.y/g, 'ny').replace(/uGroundLightSky/g, 'keeps');
  const added = new Function('c', 'granted', 'under', 'walls', 'hall', 'ny', 'keeps', 'has', 'hasSkyMap', 'near', 'uGroundLightOn', sum) as (...of: (number | boolean)[]) => number;
  const notes = (new GroundLight() as unknown as { notes: THREE.ShaderMaterial }).notes.fragmentShader.match(/uWalls > 0\.0 \) c = ([^;]*);/)![1].replace(/texelFetch\( uSent[^)]*\)[^)]*\)\.rgb/, 'sent').replace(/texelFetch\( uFacts[^)]*\)[^)]*\)\.rgb/, 'over').replace('uPlainSky', 'plain').replace('uWalls', '1').replace('uKeeps', 'keeps');
  const walls = new Function('sent', 'over', 'plain', 'keeps', `return ${notes};`) as (...of: number[]) => number;
  const over = 0.56, under = 0.3, plain = 0.13, sent = 0.25, floor = -0.2;   // `floor`: what the grid knows of the ground, less what is taken for granted
  const light = (ny: number, hall: number, keeps: number, has: number) => has + plain * (0.5 + 0.5 * ny) + added(floor, 0, under, walls(sent, over, plain, keeps), hall, ny, keeps, has, true, 1, 1);
  const horizon = 0.62;   // an upright side's light from the map: more than the mean, 0.43
  assert.ok(Math.abs(light(0, 1, 0, horizon) - (sent + under + floor) / 2) < 1e-12, 'in the hall the mean of its light and the floor\'s');
  assert.ok(Math.abs(light(0, 1, 1, horizon) - light(0, 1, 0, horizon) - (horizon - (over + under) / 2)) < 1e-12, 'what went is the horizon alone');
  for (const [ny, has] of [[1, over], [-1, under]] as const) assert.ok(Math.abs(light(ny, 1, 0, has) - light(ny, 1, 1, has)) < 1e-12, 'what looks straight up or down has no horizon to lose');
  for (const ny of [-1, -0.3, 0, 0.7, 1]) {
    assert.ok(added(floor, 0, under, walls(sent, over, plain, 0), 0, ny, 0, horizon, true, 1, 1) === added(floor, 0, under, walls(sent, over, plain, 1), 0, ny, 1, horizon, true, 1, 1), 'outside not a bit of difference');
    assert.ok(added(floor, 0, under, walls(sent, over, plain, 1), 1, ny, 1, horizon, true, 1, 1) === floor * (0.5 - 0.5 * ny) + (sent - over - plain) * (0.5 + 0.5 * ny), 'with 1 as before');
  }
  assert.ok(Math.abs(plain / 2 + added(floor, under, under, walls(sent, over, plain, 0), 1, 0, 0, 0, false, 1, 1) - (sent + under + floor) / 2) < 1e-12, 'a material without the sky\'s map gets the same');
  assert.equal(resolveLook('full', {}).bounce.wallsSky, 1);
});
