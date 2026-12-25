import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { arrivalMark } from '../../arrival-marks.ts';
import { answered, beside, type Ask } from './ceramic/beside.ts';
import { bends, packed, sliced } from './ceramic/curvature.ts';
import { CeramicShapes, type Drawn } from './ceramic/shapes.ts';
import { LookNext, type LookValues } from './index.ts';
import { installNightLighting } from '../../WorldNightLights.ts';

const bend = (g: THREE.BufferGeometry, reach: number) => { const { position } = g.attributes, { index } = g, step = sliced(bends({ vertices: position.count, triangles: (index ?? position).count / 3, corner: (i) => index ? index.getX(i) : i, at: (i, out) => { out[0] = position.getX(i); out[1] = position.getY(i); out[2] = position.getZ(i); } }, [reach])); while (!step(1)); return step.value!; };
const mean = (a: ArrayLike<number>) => Array.from(a).reduce((s, v) => s + v, 0) / a.length;

void test('a ball of radius r bends 1/r everywhere, whatever its triangles and seams; its inside bends the other way', () => {
  for (const [radius, parts] of [[2, 24], [2, 64], [0.5, 32]] as const) {
    const g = new THREE.SphereGeometry(radius, parts, parts / 2), v = bend(g, radius / 4);
    assert.ok(Math.abs(mean(v) * radius - 1) < 0.05, `${mean(v) * radius}`); assert.ok(Math.max(...v) - Math.min(...v) < 0.25 / radius);
    const soup = bend(g.toNonIndexed(), radius / 4); assert.ok(Math.abs(mean(soup) * radius - 1) < 0.05, 'the same with every corner a vertex of its own');
  }
  assert.ok(mean(bend(new THREE.SphereGeometry(2, 32, 16).scale(-1, 1, 1), 0.5)) < -0.45);
});
void test('flat is 0, a box stands out at its edges', () => {
  assert.ok(Math.max(...bend(new THREE.PlaneGeometry(4, 4, 8, 8), 1).map(Math.abs)) < 1e-6);
  const box = new THREE.BoxGeometry(4, 4, 4, 16, 16, 16), v = bend(box, 0.25), { position } = box.attributes;
  for (let i = 0; i < position.count; i++) { const on = [position.getX(i), position.getY(i), position.getZ(i)].filter((c) => Math.abs(c) > 1.99).length, middle = [position.getX(i), position.getY(i), position.getZ(i)].every((c) => Math.abs(c) > 1.99 || Math.abs(c) < 1); if (on >= 2) assert.ok(v[i] > 0.5, `${v[i]}`); else if (middle) assert.ok(Math.abs(v[i]) < 0.05); }
});
void test('water carries rust down from a rim, less with every metre, and never up', () => {
  const box = new THREE.BoxGeometry(6, 4, 6, 30, 20, 30), { position } = box.attributes, step = sliced(bends({ vertices: position.count, triangles: box.index!.count / 3, corner: (i) => box.index!.getX(i), at: (i, out) => { out[0] = position.getX(i); out[1] = position.getY(i); out[2] = position.getZ(i); } }, [0.2], { source: (bend) => bend > 0.5 ? 1 : 0, metres: 0.5 })); while (!step(1));
  const at = (y: number) => { for (let i = 0; i < position.count; i++) if (Math.hypot(position.getX(i), position.getY(i) - y, position.getZ(i) - 3) < 1e-6) return step.value![2 * i + 1]; throw Error('no vertex'); };
  assert.equal(at(2), 1); assert.ok(at(1.4) < at(1.8) && at(1.4) > 0.1); assert.ok(at(-1) < 0.05); assert.ok(at(-1.4) < 0.05, 'a rim below sends nothing up');
});
void test('a large shape is worked out in small pieces: no piece goes through all of it, sorting and writing out included', () => {
  const g = new THREE.TorusKnotGeometry(8, 2, 1500, 19), { position } = g.attributes, corners = g.index!.array, places = g.attributes.position.array;
  // every array the work makes counts what is done to it; what the language does to a whole array in one go counts in full
  const kinds = ['Int8Array', 'Int32Array', 'Uint32Array', 'Float32Array', 'Float64Array'] as const, real = kinds.map((k) => globalThis[k]); let touched = 0;
  const counted = (Kind: Float32ArrayConstructor) => new Proxy(Kind, { construct(_, args) {
    const a = new Kind(...args as [number]); if (typeof args[0] !== 'number') touched += a.length;
    return new Proxy(a, { get(_t, key) { if (key === 'length') return a.length; const v = Reflect.get(a, key); if (typeof v !== 'function') { touched++; return v; } return (...rest: unknown[]) => { touched += a.length; return (v as (...r: unknown[]) => unknown).apply(a, rest); }; }, set(_t, key, value) { touched++; return Reflect.set(a, key, value); } });
  } });
  const pieces: number[] = [];
  try {
    kinds.forEach((k, i) => { Object.assign(globalThis, { [k]: counted(real[i] as unknown as Float32ArrayConstructor) }); });
    const work = packed({ vertices: position.count, triangles: corners.length / 3, corner: (i) => { touched++; return corners[i]; }, at: (i, out) => { out[0] = places[3 * i]; out[1] = places[3 * i + 1]; out[2] = places[3 * i + 2]; } }, [0.05, 0.1], { source: (b) => Math.min(1, Math.max(0, b)), metres: 0.5 });
    for (;;) { touched = 0; const { done } = work.next(); pieces.push(touched); if (done) break; }
  } finally { kinds.forEach((k, i) => { Object.assign(globalThis, { [k]: real[i] }); }); }
  assert.ok(position.count >= 30_000 && pieces.reduce((a, b) => a + b, 0) > 100 * position.count, 'the work was counted');
  assert.ok(Math.max(...pieces) < 0.9 * position.count, `one piece touches ${Math.max(...pieces)} numbers`);
});

const VALUES: LookValues = { ceramic: { of: ['pot'] } };
const run = (tier: 'full' | 'phone', worlds: LookValues, before = (_stone: THREE.Object3D) => {}) => {
  const scene = new THREE.Scene(), add = (name: string) => { const o = new THREE.Mesh(new THREE.SphereGeometry(1), new THREE.MeshStandardMaterial({ name })); scene.add(o); return o; }, pot = add('pot'), stone = add('stone');
  scene.updateMatrixWorld(true); before(stone);
  const drawn = [pot, stone].map((object) => ({ object, material: object.material, geometry: object.geometry }));
  const targets: unknown[] = [], renderer = { capabilities: { getMaxAnisotropy: () => 16 }, shadowMap: {}, autoClear: true, getRenderTarget: () => null, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, setRenderTarget: (t: unknown) => { if (t) targets.push(t); }, render() {}, renderLists: { get: () => ({ opaque: drawn, transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: worlds } });
  look.scan(scene); look.frame({ camera: new THREE.PerspectiveCamera(), light: { setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: null as never, shot: true, groundHeight: () => null });
  const text = (m: THREE.Material) => { const { vertexShader, fragmentShader } = THREE.ShaderLib.standard, shader = { vertexShader, fragmentShader, uniforms: {} } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0]; m.onBeforeCompile(shader, renderer); return shader; };
  return { look, pot, stone, targets, text };
};
void test('only what the record names is glazed, on full only, and the shape learns how it bends; off, nothing of it is left', () => {
  installNightLighting();
  for (const [tier, worlds] of [['phone', VALUES], ['full', {}]] as const) { const r = run(tier, worlds); assert.equal(r.targets.length, 0); assert.ok(!r.text(r.pot.material).fragmentShader.includes('uCeramic')); assert.ok(!r.pot.geometry.attributes._curvature); r.look.dispose(); }
  const { look, pot, stone, targets, text } = run('full', VALUES), shader = text(pot.material);
  assert.equal(targets.length, 2, 'the near marks, the slow waves'); assert.ok(shader.fragmentShader.includes('uCeramicFine') && shader.vertexShader.includes('_curvature'));
  assert.ok(shader.uniforms.uCeramicFine.value && shader.uniforms.uCeramicBroad.value);
  assert.ok(!text(stone.material).fragmentShader.includes('uCeramic')); assert.ok(!stone.geometry.attributes._curvature);
  const a = pot.geometry.attributes._curvature; assert.equal(a.count, pot.geometry.attributes.position.count); assert.ok(Math.abs(a.getX(40) - 1 / 3) < 0.03 && Math.abs(a.getY(40) - 1 / 1.6) < 0.05, `${a.getX(40)} ${a.getY(40)}`);
  look.set(false); assert.ok(!pot.geometry.attributes._curvature); assert.ok(!text(pot.material).fragmentShader.includes('uCeramic')); look.dispose();
});
void test('a scanned head named one by one gets a clear coat over the artist\'s own surface, and none while its share is 0', () => {
  installNightLighting();
  const at = (share: number, model = 'kalama') => { const r = run('full', { ceramic: { of: ['pot'], scans: { of: ['body:kalama'], share, rough: 0.28, matt: [0.65, 0.9] } } }, (stone) => { stone.userData.bodyModel = model; }), out = r.text(r.stone.material).fragmentShader; const m = r.stone.material; assert.ok(m.roughness === 1 && !r.stone.geometry.attributes._curvature); r.look.dispose(); return out; };
  const on = at(0.5); assert.ok(on.includes('#define USE_CLEARCOAT') && on.includes('uCeramicScan') && on.includes('uCeramicInside') && !on.includes('uCeramicFine'));
  for (const off of [at(0), at(0.5, 'kalama-2')]) assert.ok(!off.includes('uCeramic'));
});
void test('seals and bars take the record\'s stuff and give the asset\'s back; ceramic is never taken for one', () => {
  installNightLighting();
  const { look, pot, stone, text } = run('full', { ceramic: { of: ['pot'], trim: [{ of: 'stone', colour: '#102030', rough: 0.3, metal: 0.9 }, { of: '*', colour: '#ffffff', rough: 1, metal: 0 }] } });
  assert.equal(stone.material.color.getHexString(), '102030'); assert.equal(stone.material.metalness, 0.9); assert.ok(text(stone.material).fragmentShader.includes('uCeramicTrim'));
  assert.equal(pot.material.metalness, 0); assert.ok(!text(pot.material).fragmentShader.includes('uCeramicTrim'));
  look.set(false); assert.equal(stone.material.color.getHexString(), 'ffffff'); assert.equal(stone.material.roughness, 1); assert.equal(stone.material.metalness, 0); look.dispose();
});
void test('each vertex finds the nearest place of what holds the panes, whatever cell of the search it falls in', () => {
  const row = (count: number, x: (i: number) => number) => ({ count, at: (i: number, out: Float64Array) => { out[0] = x(i); out[1] = -3; out[2] = 7; } });
  const near = (others: ReturnType<typeof row>[]) => { const step = sliced(beside(row(100, (i) => -2 + 0.04 * i), others, 0.35)); assert.ok(step()); return step.value!; };
  assert.ok(near([]).every((v) => v === 0));
  const found = near([row(1, () => 0.5), row(1, () => -1.02)]);
  for (let i = 0; i < 100; i++) { const x = -2 + 0.04 * i, to = Math.abs(x - 0.5) < Math.abs(x + 1.02) ? 0.5 : -1.02, far = Math.abs(to - x); assert.ok(Math.abs(found[4 * i + 3] - Math.max(0, 1 - far / 0.35)) < 1e-5, `${x}`); assert.ok(Math.abs(found[4 * i] - (far < 0.35 ? to - x : 0)) < 1e-5); }
});
void test('whatever the size of its triangles, one that comes close to the seal has all its corners pointing at it; fine ones farther off are spared', () => {
  // strips across a seal along z at x = 0: narrow ones by far, and one of a metre
  const xs = [...Array.from({ length: 40 }, (_, i) => -4.95 + 0.1 * i), 0.1, 1.05, 1.15, 1.25, 2.2], place = (i: number) => [xs[i >> 1], (i & 1) * 0.1], index: number[] = []; for (let i = 0; i + 3 < 2 * xs.length; i += 2) index.push(i, i + 1, i + 2, i + 1, i + 3, i + 2);
  const strip = { count: 2 * xs.length, corners: index.length, corner: (i: number) => index[i], at: (i: number, out: Float64Array) => { const [x, z] = place(i); out[0] = x; out[1] = 0; out[2] = z; } }, seal = { count: 21, at: (i: number, out: Float64Array) => { out[0] = 0; out[1] = 0; out[2] = 0.01 * i - 0.05; } };
  const step = sliced(beside(strip, [seal], 1.2)); assert.ok(step()); const got = step.value!; let met = 0;
  for (let c = 0; c < index.length; c += 3) { const at = index.slice(c, c + 3), x = at.map((i) => place(i)[0]); if (Math.min(...x) < 0.18 && Math.max(...x) > -0.18) { met++; for (const i of at) assert.ok(Math.abs(got[4 * i] + place(i)[0]) < 1e-6 && got[4 * i + 3] > 0, `${place(i)}`); } }
  assert.ok(met >= 4, `${met}`); assert.ok(xs.every((_, i) => i >= 39 || got[8 * i + 3] === 0));
});
void test('a seal with a metre between its rings is as near in the middle as at a ring', () => {
  const ends = [[0, 0, 0], [0, 0.01, 0], [1.2, 0, 0], [1.2, 0.01, 0]], seal = { count: 4, at: (i: number, out: Float64Array) => out.set(ends[i]), corners: 6, corner: (i: number) => [0, 2, 1, 1, 2, 3][i] };
  const step = sliced(beside({ count: 13, at: (i, out) => out.set([0.1 * i, -0.2, 0]) }, [seal], 0.8)); assert.ok(step());
  for (let i = 0; i < 13; i++) { assert.ok(Math.abs(step.value![4 * i + 3] - (1 - 0.2 / 0.8)) < 1e-5, `${step.value![4 * i + 3]}`); assert.ok(Math.abs(step.value![4 * i]) < 1e-5 && Math.abs(step.value![4 * i + 1] - 0.2) < 1e-5); }
});
void test('glaze gathers beside nothing where every face of what holds the panes is too long to look at', () => {
  const far = [[-500, 0, 0], [500, 0, 0], [0, 0, 900]], long = { count: 3, at: (i: number, out: Float64Array) => out.set(far[i]), corners: 3, corner: (i: number) => i };
  const step = sliced(beside({ count: 9, at: (i, out) => out.set([0.02 * i, 0.01, 0]) }, [long], 1.2)); assert.ok(step()); assert.ok(step.value!.every((x) => x === 0));
});

void test('the nearest place is the one that a look at every face finds, short faces and long ones, on both sides of nought', () => {
  let n = 7; const dice = () => (n = (n * 16807) % 2147483647) / 2147483647, faces: number[][][] = Array.from({ length: 240 }, (_, i) => { const at = [dice() * 12 - 6, dice() * 8 - 4, dice() * 12 - 6], size = i % 12 ? 0.6 : 7; return [0, 1, 2].map(() => at.map((x) => x + (dice() - 0.5) * size)); });
  const flat = faces.flat(), other = { count: flat.length, at: (i: number, out: Float64Array) => out.set(flat[i]), corners: flat.length, corner: (i: number) => i }, own = Array.from({ length: 1500 }, () => [dice() * 14 - 7, dice() * 10 - 5, dice() * 14 - 7]), reach = 0.9;
  const step = sliced(beside({ count: own.length, at: (i, out) => out.set(own[i]) }, [other], reach)); assert.ok(step()); const got = step.value!, p = new THREE.Vector3(), q = new THREE.Vector3(), t = new THREE.Triangle(); let met = 0;
  own.forEach((at, i) => {
    p.fromArray(at); let least = Infinity; for (const [a, b, c] of faces) { t.a.fromArray(a); t.b.fromArray(b); t.c.fromArray(c); least = Math.min(least, t.closestPointToPoint(p, q).distanceTo(p)); }
    const way = Math.hypot(got[4 * i], got[4 * i + 1], got[4 * i + 2]); if (least < reach - 1e-6) { met++; assert.ok(Math.abs(way - least) < 1e-5, `${way} ${least}`); assert.ok(Math.abs(got[4 * i + 3] - (1 - least / reach)) < 1e-5); } else if (least > reach + 1e-6) assert.equal(way, 0);
  });
  assert.ok(met > 500 && met < 1400, String(met));
});
void test('the line beside a strip that dips under a fine ceramic has no bites: a pixel reads its distance to a centimetre', () => {
  // points 5 cm apart; under them a strip 5 cm wide with a metre between its rings, 1 cm above the ceramic at one end and 6 cm below it at the other
  const n = 25, at = (i: number, o: Float64Array) => { o.set([0.05 * (i % n) + 0.013 * (Math.floor(i / n) % 2), 0, 0.05 * Math.floor(i / n)]); }, tris = Array.from({ length: (n - 1) ** 2 }, (_, k) => { const i = k + Math.floor(k / (n - 1)); return [i, i + n, i + 1, i + 1, i + n, i + n + 1]; }).flat();
  const rings = [-0.5, 0.5, 1.5], down = (z: number) => 0.01 - 0.07 * (z + 0.5) / 2, corners = [0, 2, 1, 1, 2, 3, 2, 4, 3, 3, 4, 5], strip = { count: 6, corners: 12, corner: (i: number) => corners[i], at: (i: number, o: Float64Array) => { o.set([0.575 + 0.05 * (i % 2), down(rings[i >> 1]), rings[i >> 1]]); } };
  const step = sliced(beside({ count: n * n, at, corners: tris.length, corner: (i) => tris[i] }, [strip], 1.2)); assert.ok(step()); const got = step.value!, p = new Float64Array(3); let worst = 0, read = 0;
  for (let c = 0; c < tris.length; c += 3) for (const b of [[1 / 3, 1 / 3, 1 / 3], [0.6, 0.2, 0.2], [0.2, 0.2, 0.6]]) { // as the glaze blends the three corners' places
    const here = [0, 0, 0], place = [0, 0, 0]; let bend = 0; for (let k = 0; k < 3; k++) { const i = tris[c + k]; at(i, p); bend += b[k] * 1.2 * (1 - got[4 * i + 3]); for (let q = 0; q < 3; q++) { here[q] += b[k] * p[q]; place[q] += b[k] * (p[q] + got[4 * i + q]); } }
    const tilt = Math.atan(0.035), across = Math.max(0, Math.abs(here[0] - 0.6) - 0.025), truth = Math.hypot(across, down(here[2]) * Math.cos(tilt)); if (truth > 0.15) continue;
    worst = Math.max(worst, Math.abs(Math.max(Math.hypot(...here.map((x, q) => x - place[q])), bend / 2) - truth)); read++;
  }
  assert.ok(read > 500, `${read}`); assert.ok(worst < 0.01, `${worst}`);
});
/** A pot with a seal beside it, as the page's list of drawn things has them, and how often each geometry's points were asked for. */
const VALUES_READ = { rims: 0.25, hollows: 1.6, drawn: 0.5, beside: 0.5 };
const wall = (make: () => Worker | null = () => null) => {
  const scene = new THREE.Scene(), asked = new Map<THREE.BufferGeometry, number>(), clay = new THREE.MeshStandardMaterial({ name: 'pot' }), rubber = new THREE.MeshStandardMaterial({ name: 'seal' });
  const mesh = (geometry: THREE.BufferGeometry, material: THREE.Material, x = 0) => {
    const at = geometry.attributes.position as THREE.BufferAttribute, get = at.getX.bind(at); asked.set(geometry, 0); at.getX = (i) => { if (i === 0) asked.set(geometry, asked.get(geometry)! + 1); return get(i); };
    const m = new THREE.Mesh(geometry, material); m.position.x = x; scene.add(m); return m; };
  const pot = (parts: number) => mesh(new THREE.SphereGeometry(1, parts, parts), clay), seal = (parts: number, x = 1.2) => mesh(new THREE.TorusGeometry(0.1, 0.02, parts, parts), rubber, x);
  const shapes = new CeramicShapes((m) => m.name === 'pot', (m) => m.name === 'seal', make);
  const read = () => { scene.updateMatrixWorld(true); const drawn: Drawn[] = scene.children.map((o) => ({ object: o, material: (o as THREE.Mesh).material as THREE.Material, geometry: (o as THREE.Mesh).geometry })); while (shapes.read(scene, drawn, VALUES_READ, Infinity)); };
  const near = (m: THREE.Mesh) => { const a = m.geometry.attributes._beside; let most = 0; for (let i = 0; i < a.count; i++) most = Math.max(most, a.getW(i)); return most; };
  return { scene, shapes, pot, seal, read, near, asked };
};
void test('a seal is let go when it leaves the scene or is disposed of; the glaze beside it stays as it was', () => {
  const { scene, shapes, pot, seal, read, near } = wall(), p = pot(24), a = seal(8), b = seal(9, -1.2);
  read(); assert.equal(shapes.held, 2); const was = near(p); assert.ok(was > 0.5, `${was}`);
  scene.remove(a); read(); assert.equal(shapes.held, 1);
  b.geometry.dispose(); assert.equal(shapes.held, 0, 'at once, without waiting for a frame');
  scene.remove(b); read(); assert.equal(shapes.held, 0); assert.equal(near(p), was);
  shapes.forget(); assert.ok(!p.geometry.attributes._curvature && !p.geometry.attributes._beside);
});
void test('levels of detail that take turns are read once each; a new seal costs its neighbours the nearness alone, and others nothing', () => {
  const { scene, shapes, pot, seal, read, near, asked } = wall(), fine = pot(24), fineSeal = seal(8), far = pot(20); far.position.x = 40; read();
  const coarse = pot(12), coarseSeal = seal(6), n = (m: THREE.Mesh) => asked.get(m.geometry)!, bend = fine.geometry.attributes._curvature, was = fine.geometry.attributes._beside.array.slice();
  scene.remove(fine, fineSeal); read(); assert.equal(shapes.held, 1); assert.ok(near(coarse) > 0.5);
  const read1 = [fine, coarse, far, fineSeal, coarseSeal].map(n);
  for (let turn = 0; turn < 6; turn++) { scene.remove(turn % 2 ? fine : coarse, turn % 2 ? fineSeal : coarseSeal); scene.add(turn % 2 ? coarse : fine, turn % 2 ? coarseSeal : fineSeal); read(); assert.equal(shapes.held, 1); }
  assert.deepEqual([fine, coarse, far, fineSeal, coarseSeal].map(n), read1, 'nothing was read again');
  scene.remove(coarse, coarseSeal); scene.add(fine, fineSeal); const other = seal(8, -1.2); read();
  assert.equal(n(far), read1[2], 'a seal elsewhere does not concern it'); assert.ok(n(other) > 0); assert.equal(n(fineSeal), read1[3]);
  const now = fine.geometry.attributes._beside.array; let grown = 0; assert.equal(fine.geometry.attributes._curvature, bend, 'its bend is not worked out again');
  for (let i = 0; i < now.length; i += 4) { if (now[i + 3] > was[i + 3]) grown++; else for (let k = 0; k < 4; k++) assert.equal(now[i + k], was[i + k]); }
  assert.ok(grown > 0, 'the glaze gathers beside the new one as well');
});
void test('the way to the seal is kept in the shape\'s own axes, so it turns and grows with it; a bend the asset brings is left alone', () => {
  const { pot, seal, read } = wall(), p = pot(12); p.rotation.y = Math.PI / 2; p.scale.setScalar(0.5); seal(6, 0.7);
  const brought = new THREE.BufferAttribute(new Int8Array(4 * p.geometry.attributes.position.count), 4, true); p.geometry.setAttribute('_curvature', brought); read();
  const { _beside: way, _curvature, position } = p.geometry.attributes, at = new THREE.Vector3(), to = new THREE.Vector3(); let best = 0; for (let i = 0; i < way.count; i++) if (way.getW(i) > way.getW(best)) best = i;
  assert.equal(_curvature, brought); at.fromBufferAttribute(position, best).applyMatrix4(p.matrixWorld); to.fromBufferAttribute(way, best).multiplyScalar(VALUES_READ.beside / 0.5).applyMatrix3(new THREE.Matrix3().setFromMatrix4(p.matrixWorld)).add(at);
  assert.ok(Math.abs(Math.hypot(to.x - 0.7, to.y) - 0.1) < 0.03 && Math.abs(to.z) < 0.03, to.toArray().join(' ')); assert.ok(to.distanceTo(at) < 0.12);
});
void test('in a shape stretched along one axis every vertex still points at the seal, however far it is', () => {
  const { pot, seal, read } = wall(), p = pot(40); p.scale.set(1, 2, 1); seal(24, 1.4); read();
  const { _beside: way, position } = p.geometry.attributes, at = new THREE.Vector3(), to = new THREE.Vector3(), turn = new THREE.Matrix3().setFromMatrix4(p.matrixWorld); let far = 0, met = 0;
  for (let i = 0; i < way.count; i++) if (way.getW(i) > 0) {
    met++; at.fromBufferAttribute(position, i).applyMatrix4(p.matrixWorld); to.fromBufferAttribute(way, i).multiplyScalar(VALUES_READ.beside).applyMatrix3(turn); far = Math.max(far, Math.abs(to.x)); to.add(at);
    assert.ok(Math.hypot(Math.hypot(to.x - 1.4, to.y) - 0.1, to.z) < 0.03, to.toArray().join(' '));
  }
  assert.ok(met > 0 && far > 0.27, `${met} ${far}`);
});
void test('a worker brings the same as the page works out itself; the page waits without working, and does it itself when the worker fails', async () => {
  const asks: Ask[] = [], made: { onmessage: ((e: unknown) => void) | null; onerror: (() => void) | null; ended: number }[] = [], make = () => { const w = { onmessage: null, onerror: null, ended: 0, postMessage: (a: Ask, move: ArrayBuffer[]) => { asks.push(structuredClone(a, { transfer: move })); }, terminate() { w.ended++; } }; made.push(w); return w as unknown as Worker; };
  const go = (w: ReturnType<typeof wall>, ms: number) => { w.scene.updateMatrixWorld(true); const drawn: Drawn[] = w.scene.children.map((o) => ({ object: o, material: (o as THREE.Mesh).material as THREE.Material, geometry: (o as THREE.Mesh).geometry })); return () => w.shapes.read(w.scene, drawn, VALUES_READ, ms, new THREE.Vector3()); };
  const set = (w: ReturnType<typeof wall>) => { const p = w.pot(24); p.rotation.y = 1; p.scale.set(1, 2, 1); w.seal(8); return p; }, plain = wall(), want = set(plain); plain.read();
  for (const how of ['answers', 'breaks', 'still']) {
    asks.length = made.length = 0; const w = wall(make), p = set(w), read = go(w, 5); let n = 0; while (!asks.length) { assert.ok(read()); assert.ok(n++ < 1e5); }
    const t = performance.now(); for (let i = 0; i < 50; i++) assert.ok(read()); assert.ok(performance.now() - t < 50, 'waits without working'); assert.ok(w.shapes.busy && !p.geometry.hasAttribute('_beside'));
    if (how === 'answers') made[0].onmessage!({ data: { id: asks[0].id, out: answered(asks[0]) } }); if (how === 'breaks') made[0].onerror!();
    const on = how === 'still' ? go(w, Infinity) : read; while (on()) assert.ok(n++ < 1e5);
    assert.deepEqual([...p.geometry.attributes._beside.array], [...want.geometry.attributes._beside.array], how); assert.equal(made.length, 1); assert.ok(made[0].ended > 0 && !w.shapes.busy);
  }
});
void test('a level on its way to the graphics card stands nowhere yet, and is not read there', () => {
  const { shapes, pot, seal, read } = wall(), p = pot(12), s = seal(6); p.geometry.setDrawRange(0, 0); s.geometry.setDrawRange(0, 0);
  read(); assert.equal(shapes.held, 0); assert.ok(!p.geometry.attributes._curvature);
  p.geometry.setDrawRange(0, Infinity); s.geometry.setDrawRange(0, Infinity); read(); assert.equal(shapes.held, 1); assert.ok(p.geometry.attributes._curvature);
});
void test('the glaze gathers in its corners behind the arrival card, once the world stands, before any frame; off gives the shapes back', async (t) => {
  const { scene, pot, seal, near } = wall(), p = pot(24); seal(8); t.mock.timers.enable({ apis: ['setTimeout'] }); // turns are counted, not waited for: a busy machine does less in each
  const wait = async () => { t.mock.timers.tick(14); await Promise.resolve(); };
  const values: LookValues = { ceramic: { of: ['pot'], beside: 0.5, trim: [{ of: 'seal', colour: '#888888', rough: 0.5, metal: 0 }] } }, renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: { w: values } });
  for (let i = 0; i < 6; i++) await wait(); assert.ok(!p.geometry.attributes._beside, 'the world does not stand yet');
  arrivalMark('entity-built'); for (let i = 0; i < 5000 && !p.geometry.attributes._beside; i++) await wait();
  assert.ok(near(p) > 0.5); look.dispose(); assert.ok(!p.geometry.attributes._beside && !p.geometry.attributes._curvature);
});
