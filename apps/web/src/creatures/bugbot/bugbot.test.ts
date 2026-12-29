import assert from 'node:assert/strict';
import test from 'node:test';
import * as THREE from 'three';
import { loadLook, type State } from '../looks.ts';
import { at as put, deg, undo } from './math.ts';
import { ANTENNA_BONES, LEGS, SOLE, TARSUS } from './rig.ts';
import { level, RIG, type Level } from './shape.ts';
import { Walk } from './walk.ts';

/** A way with a rest, a turn on the spot, a sudden start at a run, a curve and a stop, in the form of the engine's rows. */
function way() {
  const rows: State[] = []; let x = 0, z = 0, h = 0, went = 0;
  for (let t = 0; t <= 14000; t += 20) {
    const s = t / 1000, doing = s < 1 ? 'looks' : s < 2 ? 'turns' : s < 5 ? 'hurries' : s < 10 ? 'walks' : 'waits';
    const speed = doing === 'hurries' ? Math.min(600, (s - 2) * 1100) : doing === 'walks' ? Math.max(250, 600 - (s - 5) * 900) * Math.min(1, (10 - s) * 3) : 0;
    h += doing === 'turns' ? 135 * 0.02 : doing === 'walks' ? 25 * 0.02 : 0; went += speed * 0.02; x += speed * 0.02 * Math.sin(h * deg); z += speed * 0.02 * Math.cos(h * deg);
    rows.push({ t, x, y: 0, z, heading: (h * 1000) % 360000, speed, went, doing, sees: doing === 'waits' ? 90000 : null, fresh: t === 0 });
  }
  const mid = (a: number, b: number, u: number) => a + (b - a) * u;
  return (t: number): State | null => {
    const f = t / 20, i = Math.floor(f), a = rows[i], b = rows[i + 1]; if (!a || !b) return null; const u = f - i;
    return { ...a, t, x: mid(a.x, b.x, u), z: mid(a.z, b.z, u), heading: a.heading + ((b.heading - a.heading + 540000) % 360000 - 180000) * u, speed: mid(a.speed, b.speed, u), went: mid(a.went, b.went, u) };
  };
}

for (const size of [1, 0.7]) for (const fps of [60, 30, 24]) test(`feet hold the ground, size ${size}, ${fps} frames a second`, () => {
  const at = way(), walk = new Walk(RIG, 7, size), held: ({ tip: number[]; k: number } | null)[] = LEGS.map(() => null); let steps = 0;
  for (let t = 0; t < 13900; t += 1000 / fps) {
    const pose = walk.step(at(t)!, 1 / fps, at), g = walk.place, c = Math.cos(g.yaw), s = Math.sin(g.yaw);
    assert.ok(pose.every((m) => m.every(Number.isFinite)), `numbers at ${t}`);
    assert.ok(walk.stretch < 0.99, `a leg drawn out to ${walk.stretch} at ${t}`); assert.ok(pose[1][13] > 0.15, `the body sinks to ${pose[1][13]} at ${t}`);
    assert.ok(walk.feet.filter((f) => !f.up).length >= 3, `three feet down at ${t}`);
    LEGS.forEach((leg, i) => {
      const p = put(pose[RIG.findIndex((b) => b.name === `${leg.id}-tarsus`)], [TARSUS * leg.long, 0, 0]), tip = [g.x + (p[0] * c + p[2] * s) * size, (p[1] + SOLE) * size, g.z + (-p[0] * s + p[2] * c) * size], { up, k } = walk.feet[i];
      assert.ok(tip[1] > -1e-5, `${leg.id} under the ground at ${t}`);
      if (up) { held[i] = null; return; }
      if (held[i]?.k !== k) { steps++; held[i] = { tip, k }; }
      assert.ok(Math.hypot(...tip.map((v, n) => v - held[i]!.tip[n])) < 1e-5, `${leg.id} slides at ${t}`);
    });
  }
  assert.ok(steps > 60, `it walks: ${steps} steps`);
});

for (const [slope, over] of [[10, 0.08], [20, 0.07], [30, 0.04]]) test(`on a slope of ${slope} degrees no leg is drawn out past its length`, () => {
  // `over`: what is left at least between the ground and the lowest part of the body, metres at size 1.
  const shape = level('far'), under: number[][] = [], bone = undo(RIG[1].bind); for (let i = 0; i < shape.position.length / 3; i++) if (shape.joint[4 * i] === 1 && shape.weight[4 * i] > 0.9 && shape.position[3 * i + 1] < 0.15) under.push(put(bone, Array.from(shape.position.slice(3 * i, 3 * i + 3))));
  for (const size of [1, 0.7]) for (const to of [0, 60, 120, 180, 240, 300]) {
    const tan = Math.tan(slope * deg), g = (x: number, z: number) => tan * (x * Math.cos(to * deg) + z * Math.sin(to * deg)), flat = way(), at = (t: number) => { const s = flat(t); return s && { ...s, y: g(s.x / 1000, s.z / 1000) * 1000 }; };
    const walk = new Walk(RIG, 7, size, g), held: ({ at: number[]; k: number } | null)[] = LEGS.map(() => null), says = (t: number) => `size ${size}, uphill to ${to}, at ${t.toFixed(0)} ms`;
    for (let t = 0; t < 13900; t += 1000 / 30) {
      const pose = walk.step(at(t)!, 1 / 30, at), p = walk.place, c = Math.cos(p.yaw), s = Math.sin(p.yaw);
      assert.ok(walk.stretch <= 1, `a leg drawn out to ${walk.stretch}, ${says(t)}`); assert.ok(walk.feet.filter((f) => !f.up).length >= 3, `three feet down, ${says(t)}`);
      walk.feet.forEach((f, i) => { if (f.up) { held[i] = null; return; } assert.ok(Math.abs(f.at[1] - g(f.at[0], f.at[2])) < 1e-9, `a foot off the ground, ${says(t)}`); if (held[i]?.k !== f.k) held[i] = { at: f.at, k: f.k }; assert.ok(Math.hypot(...f.at.map((v, n) => v - held[i]!.at[n])) < 1e-9, `a foot slides, ${says(t)}`); });
      for (const v of under) { const [x, y, z] = put(pose[1], v), up = y - (g(p.x + (x * c + z * s) * size, p.z + (-x * s + z * c) * size) - p.y) / size; assert.ok(up > over, `the body ${up} m over the ground, ${says(t)}`); }
    }
  }
});

test('on level ground, and on a gentle slope, it walks as it always did', () => {
  for (const slope of [0, 5]) { const tan = Math.tan(slope * deg), at = way(), walk = new Walk(RIG, 7, 1, (x) => tan * x); for (let t = 0; t < 13900; t += 1000 / 60) { walk.step(at(t)!, 1 / 60, at); assert.equal((walk as unknown as { care: number }).care, 0, `${slope} degrees at ${t}`); } }
});

test('a page that hangs, sleeps or sets its clock right leaves no foot behind', () => {
  for (const [gap, p] of [[200, 1.2], [300, 0], [5000, 0], [-20, 0], [-3000, 0]]) for (let from = 3000; from < 8000; from += 230) {
    const at = way(), walk = new Walk(RIG, 7, 0.7); let t = from - 1500; for (; t < from; t += 1000 / 60) walk.step({ ...at(t)!, fresh: t === from - 1500 }, 1 / 60, at);
    const went = () => (walk as unknown as { p: number }).p, before = went(), x = walk.place.x, z = walk.place.z; t += gap; walk.step(at(t)!, 1 / 60, at); assert.ok(went() - before <= p + 0.5, `${gap} ms at ${from}: ${went() - before} cycles at once`);
    if (gap === -20) assert.deepEqual([walk.place.x, walk.place.z], [x, z]);
    for (let i = 0; i < 40; i++, t += 1000 / 60) { assert.ok(walk.stretch < 1, `${gap} ms at ${from}: a leg of ${walk.stretch}`); walk.step(at(t)!, 1 / 60, at); }
  }
});

test('a heading that passes north turns the short way', () => {
  const at = (t: number): State => ({ t, x: 0, y: 0, z: 0, heading: ((350 + t * 0.02) % 360) * 1000, speed: 0, went: 0, doing: 'turns', sees: null }), walk = new Walk(RIG, 7, 1); let last = 0;
  for (let t = 0; t < 1500; t += 1000 / 30) { walk.step({ ...at(t), fresh: t === 0 }, 1 / 30, at); if (t) assert.ok(Math.abs(walk.place.yaw - last - 20 / 30 * deg) < 1e-9, `turned ${walk.place.yaw - last} at ${t}`); last = walk.place.yaw; assert.ok(walk.stretch < 1); }
});

test('the body goes over the edge of a lawn or a bed without a jump', () => {
  for (const [high, most] of [[0.02, 0.012], [0.05, 0.016]]) for (const size of [1, 0.7]) for (const up of [0, 1]) {
    const at = way(), edge = at(6500)!.x / 1000, walk = new Walk(RIG, 7, size, (x) => (x > edge) === (up === 1) ? high : 0); let last: number | null = null, met = false;
    for (let t = 0; t < 13900; t += 1000 / 60) {
      const pose = walk.step(at(t)!, 1 / 60, at), y = walk.place.y + pose[1][13] * size; if (last !== null) assert.ok(Math.abs(y - last) < most, `${high} m, size ${size}: ${y - last} m at ${t}`);
      last = y; met ||= walk.place.y === high; assert.ok(walk.stretch < 1, `${high} m, size ${size}: a leg of ${walk.stretch} at ${t}`);
    }
    assert.ok(met);
  }
});

test('each level is whole and within its count', () => {
  for (const [name, most] of [['near', 44000], ['middle', 10500], ['far', 2100]] as [Level, number][]) {
    const m = level(name), n = m.position.length / 3;
    assert.ok(m.index.length / 3 <= most && n < 65536, `${name}: ${m.index.length / 3} triangles, ${n} points`);
    assert.ok([m.position, m.normal, m.uv, m.weight].every((a) => a.every(Number.isFinite)) && m.index.every((i) => i < n) && m.joint.every((j) => j < RIG.length));
    for (let i = 0; i < n; i++) assert.ok(Math.abs(m.weight[4 * i] + m.weight[4 * i + 1] + m.weight[4 * i + 2] + m.weight[4 * i + 3] - 1) < 1e-6);
  }
});

test('the look is found by its name and makes a body for the page', async () => {
  assert.equal(await loadLook('look:nothing'), null); assert.equal(await loadLook('toString'), null);
  const look = (await loadLook('look:bugbot'))!, a = look.make(1, { colouring: 'amber' }), b = look.make(2, { size: 0.8, colouring: 'amber' }), at = way();
  assert.ok(a.size >= 0.7 && a.size <= 1); assert.equal(b.size, 0.8);
  await Promise.all([a.ready, b.ready]); assert.equal(a.object.visible, false);
  a.step({ ...at(5000)!, fresh: true }, 1 / 60, at); assert.equal(a.object.visible, true);
  const meshes = (a.object as THREE.LOD).levels.map((l) => l.object as THREE.SkinnedMesh); assert.equal(meshes.length, 3);
  const cast = (m: THREE.Mesh) => { let n = 0; m.traverse((o) => { if (o.castShadow) n += (o as THREE.Mesh).geometry.index!.count / 3; }); return n; }, drawn = (m: THREE.Mesh) => m.geometry.index!.count / 3;
  assert.deepEqual(meshes.map(cast), [drawn(meshes[1]), drawn(meshes[1]), drawn(meshes[2])], 'the nearest lets the middle one cast');
  a.object.updateMatrixWorld(true); meshes[0].skeleton.update();
  const box = new THREE.Box3(), v = new THREE.Vector3(); for (let i = 0; i < meshes[0].geometry.attributes.position.count; i += 3) { meshes[0].getVertexPosition(i, v); assert.ok(meshes[0].boundingSphere!.containsPoint(v), 'inside its bounds'); box.expandByPoint(v.applyMatrix4(a.object.matrixWorld)); }
  const s = box.getSize(v); assert.ok(s.x < 0.5 && s.z < 0.5 && s.y > 0.25 && s.y < 0.46 && Math.abs(box.min.y) < 0.003, `drawn ${s.toArray()} from ${box.min.y}`);
  a.dispose(); b.dispose();
});

test('a standing foot has a dark spot under it, a lifted one none; what is mirrored is asked by place', async () => {
  const map = new THREE.CubeTexture(), at = way(), look = (await loadLook('look:bugbot'))!;
  const a = look.make(3, { colouring: 'amber', mirror: () => ({ map, strength: 1.5 }) }), b = look.make(4, { colouring: 'amber', mirror: () => null }); await Promise.all([a.ready, b.ready]);
  let least = 1, most = 0;
  for (let t = 5000; t < 8000; t += 1000 / 60) {
    a.step({ ...at(t)!, fresh: t === 5000 }, 1 / 60, at); const spots = a.object.getObjectByName('bugbot-contact') as THREE.Mesh, k = spots.geometry.attributes.color, p = spots.geometry.attributes.position;
    for (let f = 0; f < 6; f++) { least = Math.min(least, k.getW(f * 4)); most = Math.max(most, k.getW(f * 4)); }
    for (let i = 0; i < p.count; i++) assert.ok(Math.abs(p.getY(i)) < 0.004, 'the spots lie on the ground');
  }
  assert.ok(most > 0.6 && least < 0.05, `from ${least} to ${most}`);
  const worn = (c: typeof a) => ((c.object as THREE.LOD).levels[0].object as THREE.SkinnedMesh).material as THREE.MeshStandardMaterial;
  b.step({ ...at(5000)!, fresh: true }, 1 / 60, at); assert.equal(worn(a).envMap, map); assert.equal(worn(a).envMapIntensity, 1.5); assert.equal(worn(b).envMap, null);
  a.dispose(); b.dispose();
});

test('where nothing says how it walks, it stands: at its place, on six feet, alive in the head and feelers', async () => {
  // A world whose own copy of the rules cannot say yet where such a body goes: the page knows its place and its heading, no more.
  const look = await loadLook('look:bugbot'); assert.ok(look);
  for (const seed of [1, 7, 23]) for (const size of [1, 0.7]) for (const ahead of ['nothing', 'the same']) {
    const here = (t: number): State => ({ t, x: 2300, y: 40, z: -1700, heading: 130000, speed: 0, went: 0, doing: 'stands', sees: null });
    const at = (t: number) => (ahead === 'nothing' ? null : here(t)), walk = new Walk(RIG, seed, size); let first: number[][] | null = null, head = 0, low = Infinity, high = 0; const tips: number[][] = [];
    for (let i = 0; i < 1800; i++) {
      const pose = walk.step({ ...here(1e6 + i * 1000 / 30), fresh: i === 0 }, i ? 1 / 30 : 0, at), feet = walk.feet.map((f) => [...f.at]); first ??= feet;
      assert.ok(pose.every((m) => m.every(Number.isFinite)), `numbers at ${i}`); assert.ok(walk.feet.every((f) => !f.up), `a foot lifted at ${i}`); assert.deepEqual(feet, first, `a foot moved at ${i}`);
      assert.deepEqual([walk.place.x, walk.place.y, walk.place.z], [2.3, 0.04, -1.7]); assert.ok(walk.stretch < 0.99);
      low = Math.min(low, pose[1][13]); high = Math.max(high, pose[1][13]); head = Math.max(head, Math.abs(pose[2][8]));
      tips.push([1, 2].flatMap((s) => put(undo(pose[2]), pose[2 + s * ANTENNA_BONES].slice(12, 15)))); // each feeler's last joint, as the head sees it
    }
    assert.ok(low > 0.15 && high - low < 0.02, `the body stays up: ${low} to ${high}`); assert.ok(head > 0.03, `the head looks about: ${head}`);
    for (const n of [0, 3]) { const far = Math.max(...tips.map((v) => Math.hypot(...[0, 1, 2].map((k) => v[n + k] - tips[0][n + k])))); assert.ok(far > 0.005, `a feeler feels about: ${far}`); }
  }
});

test('it stands on a boat or a lift that goes: its feet go along, each at its place', () => {
  // Metres a second along x, y and z, and degrees a second it turns: along its own way, in a curve; about a place 1 m aside.
  for (const size of [1, 0.7]) for (const [x, y, z, turn, aside] of [[2, 0, 0, 0, 0], [-0.6, 0, 1.9, 0, 0], [0, 1, 0, 0, 0], [0, 0, 0, 20, 2 / (20 * deg)], [0, 0, 0, -20, 1]]) {
    const at = (t: number): State => { const s = Math.max(0, t - 1000), h = 30 + turn * s / 1000; return { t, x: x * s - 1000 * aside * Math.cos(h * deg), y: 40 + y * s, z: z * s + 1000 * aside * Math.sin(h * deg), heading: h * 1000, speed: 0, went: 0, doing: 'stands', sees: null }; }, walk = new Walk(RIG, 7, size); let first: number[][] | null = null;
    for (let t = 0; t < 11000; t += 1000 / 30) {
      const pose = walk.step({ ...at(t), fresh: t === 0 }, 1 / 30, at), feet = walk.soles().at; first ??= feet;
      const off = Math.max(...feet.flatMap((f, i) => f.map((v, k) => Math.abs(v - first![i][k])))); assert.ok(off < 1e-6, `a foot is ${off} m from its place at ${t}`);
      assert.ok(walk.feet.every((f) => !f.up) && walk.stretch < 0.99 && pose[1][13] > 0.15, `it stands as it stood at ${t}`);
    }
  }
});

test('it turns by itself on a boat under way, straight on or in a curve: its feet are left behind no more than on still ground', () => {
  // The boat sets out at 1 s; the bugbot turns by 90 degrees of its own from 4 s to 6 s. The farthest a foot that is down is from its place.
  const farthest = (size: number, fast: number, turn: number) => {
    const at = (t: number): State => {
      const s = Math.max(0, t / 1000 - 1), h = turn * s * deg, own = Math.min(1, Math.max(0, t / 1000 - 4) / 2), r = turn ? fast / (turn * deg) : 0;
      return { t, x: 1000 * r * (1 - Math.cos(h)), y: 40, z: 1000 * (r ? r * Math.sin(h) : fast * s), heading: turn * s * 1000 + 90000 * own, speed: 0, went: 0, doing: t >= 4000 && t < 6000 ? 'turns' : 'stands', sees: null };
    }, walk = new Walk(RIG, 7, size); let lifted = 0, most = 0, first: number[][] | null = null;
    for (let t = 0; t < 9000; t += 1000 / 60) {
      walk.step({ ...at(t), fresh: t === 0 }, 1 / 60, at); const feet = walk.soles(); first ??= feet.at; lifted += feet.up.filter(Boolean).length;
      most = Math.max(most, ...feet.at.map((f, i) => (feet.up[i] ? 0 : Math.hypot(...f.map((v, k) => v - first![i][k])) * size))); assert.ok(walk.stretch < 0.99);
    }
    assert.ok(lifted > 0, 'it turns by steps of its own'); return most;
  };
  for (const size of [1, 0.7]) {
    const still = farthest(size, 0, 0), straight = farthest(size, 2, 0), curve = farthest(size, 2, 20);
    assert.ok(Math.abs(straight - still) < 1e-6, `size ${size}, straight on: ${straight} m, on still ground ${still}`); assert.ok(curve < still + 0.01, `size ${size}, in a curve: ${curve} m, on still ground ${still}`);
  }
});

test('a yard is raised under it on a page with ground of its own: it stands there and does not hop', () => {
  const at = (t: number): State => ({ t, x: 0, y: t < 1000 ? 0 : 1000, z: 0, heading: 0, speed: 0, went: 0, doing: 'stands', sees: null }), walk = new Walk(RIG, 7, 1, () => 0); let low = Infinity, high = -Infinity;
  for (let t = 0; t < 3000; t += 1000 / 60) { const y = walk.place.y + walk.step({ ...at(t), fresh: t === 0 }, 1 / 60, at)[1][13]; low = Math.min(low, y); high = Math.max(high, y); assert.ok(walk.feet.every((f) => !f.up && Math.abs(f.at[1]) < 1e-9)); }
  assert.ok(high - low < 0.01, `from ${low} to ${high}`);
});

test('what casts is drawn into the sun\'s map as much nearer to it as surfaces ask from; nothing else moves', async () => {
  const body = (await loadLook('look:bugbot'))!.make(5, { size: 0.7, colouring: 'amber' }), sun = new THREE.OrthographicCamera(); await body.ready; const moved: number[] = [];
  body.object.traverse((o) => { if (!(o as THREE.Mesh).isMesh) return; for (const nearer of [0.08, undefined]) { sun.userData.nearer = nearer; o.modelViewMatrix.makeTranslation(1, 2, -3); (o.onBeforeShadow as (...a: unknown[]) => void)(null, o, null, sun); const [x, y, z] = o.modelViewMatrix.elements.slice(12); assert.deepEqual([x, y], [1, 2]); if (nearer) { if (o.castShadow) moved.push(z + 3); else if (o.name === 'bugbot-contact') assert.equal(z, -3); } else assert.equal(z, -3); } });
  assert.equal(moved.length, 3); for (const by of moved) assert.ok(Math.abs(by - 0.08) < 1e-9); body.dispose();
});
