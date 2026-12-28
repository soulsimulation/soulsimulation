// #10950: a double click lands at a person's height, looking ahead. The page's own parts (WorldNavigation, OrbitControls,
// WorldRtsCamera, the ground clamp) in LiveWorld's order of a frame; the drawn world is boxes and a land.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import type { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { createWorldOrbitControls, WorldNavigation } from '../WorldNavigation.ts';
import { ALONE } from '../app-cdn.ts';
import { loadLanding, WorldRtsCamera } from '../WorldRtsCamera.ts';
import { cameraGround } from '../WorldCameraGround.ts';
import { freeLens } from './free-lens.ts';
import { flightSeconds } from './landing-way.ts';
import { choosing, landing, LANDING, type Body, type Click, type LandingWorld } from './landing.ts';

type Ground = (x: number, z: number) => number | null;
/** x, underside, z (its middle), width, height, depth. */
type Box = readonly [x: number, y: number, z: number, w: number, h: number, d: number];
const DESK = [1600, 900] as const, PHONE = [390, 844] as const, DEG = Math.PI / 180, FRAME = 1 / 60, SPAN = 300;
const flat: Ground = (x, z) => (Math.abs(x) <= SPAN && Math.abs(z) <= SPAN ? 0 : null);
type Page = { ground?: Ground; boxes?: Box[]; bodies?: Body[]; size?: readonly [number, number]; eye: readonly number[]; at: readonly number[]; reduced?: boolean; focus?: () => ReturnType<NonNullable<ConstructorParameters<typeof WorldRtsCamera>[2]['focusAt']>> };
function page({ ground = flat, boxes = [], bodies = [], size = DESK, eye, at, reduced = false, focus }: Page) {
  const [W, H] = size; cameraGround.bindGround(ground, ground);
  const doc = Object.assign(new EventTarget(), { defaultView: new EventTarget(), activeElement: null as unknown, hidden: false, querySelector: () => null });
  const canvas: any = Object.assign(new EventTarget(), { ownerDocument: doc, style: {} as Record<string, string>, dataset: {}, clientWidth: W, clientHeight: H, getRootNode: () => doc, focus() {}, blur() { canvas.dispatchEvent(new Event('blur')); },
    setPointerCapture() {}, releasePointerCapture() {}, hasPointerCapture: () => false, getBoundingClientRect: () => ({ left: 0, top: 0, width: W, height: H }) });
  const scene = new THREE.Scene(), things = new THREE.Group(), land = new THREE.PlaneGeometry(2 * SPAN, 2 * SPAN, 300, 300).rotateX(-Math.PI / 2), p = land.attributes.position; scene.add(things);
  for (let i = 0; i < p.count; i++) p.setY(i, ground(p.getX(i), p.getZ(i)) ?? -40); land.computeVertexNormals(); things.add(new THREE.Mesh(land, new THREE.MeshBasicMaterial()));
  for (const [x, y, z, w, h, d] of boxes) { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshBasicMaterial()); m.position.set(x, y + h / 2, z); things.add(m); }
  scene.updateMatrixWorld(true);
  const camera = new THREE.PerspectiveCamera(45, W / H, 0.1, 2400); camera.position.fromArray(eye as number[]); camera.lookAt(new THREE.Vector3().fromArray(at as number[])); camera.updateMatrixWorld();
  let controls: OrbitControls, chosen = ''; const make = (t: THREE.Vector3) => createWorldOrbitControls(camera, canvas, t, { mode: 'manual', navigation: 'orbit', lifecycle: '' });
  const rts = new WorldRtsCamera(canvas, camera, { controls: () => controls, mode: () => 'manual', takeOver() {}, scene: () => scene, pickRoots: () => [things], extent: () => [-SPAN, -SPAN, SPAN, SPAN], bodies: () => bodies, reducedMotion: () => reduced, focusAt: () => focus?.() ?? null });
  controls = make(new THREE.Vector3().fromArray(at as number[]));
  const navigation = new WorldNavigation(canvas, camera, () => controls.target, () => ({ mode: 'manual', navigation: 'orbit', lifecycle: chosen }), () => { const t = controls.target.clone(); controls.dispose(); controls = make(t); });
  const send = (type: string, x: number, y: number, o: object = {}) => { for (const to of type === 'dblclick' ? [canvas] : [canvas, doc]) to.dispatchEvent(Object.assign(new Event(type, { cancelable: true }), { clientX: x, clientY: y, pageX: x, pageY: y, pointerId: 1, pointerType: 'mouse', button: 0, buttons: 0, ...o })); };
  const f = {
    camera, rts, canvas, W, H, send, boxes, controls: () => controls, choose(s: string) { chosen = s; },
    frame(n = 1) { for (let i = 0; i < n; i++) { navigation.update(FRAME); rts.update(FRAME); controls.update(); rts.afterControls(); const raised = cameraGround.apply(camera, scene); if (raised > 0 && !rts.raised(raised)) camera.lookAt(controls.target); camera.updateMatrixWorld(); } },
    click(x: number, y: number) { send('pointerdown', x, y); send('pointerup', x, y); rts.clickPivot({ clientX: x, clientY: y, pointerType: 'mouse' }); },
    /** Two clicks and the browser's own dblclick, the mouse still. */
    twice(x: number, y: number) { f.click(x, y); f.frame(2); f.click(x, y); send('dblclick', x, y); },
    under(x: number, y: number) { camera.updateMatrixWorld(); const r = new THREE.Raycaster(); r.setFromCamera(new THREE.Vector2((x / W) * 2 - 1, 1 - (y / H) * 2), camera); return r.intersectObjects(things.children, false)[0]?.point ?? null; },
    ray(from: THREE.Vector3, d: THREE.Vector3, far: number) { const r = new THREE.Raycaster(from, d, 0, far); return r.intersectObjects(things.children, false)[0]?.distance ?? null; },
    px(v: THREE.Vector3) { const q = v.clone().project(camera); return [((q.x + 1) / 2) * W, ((1 - q.y) / 2) * H, q.z] as const; },
    inPicture(v: THREE.Vector3) { const [x, y, z] = f.px(v); return z < 1 && x >= 0 && x <= W && y >= 0 && y <= H; },
    view() { const d = camera.getWorldDirection(new THREE.Vector3()); return { p: camera.position.clone(), yaw: Math.atan2(d.x, -d.z) / DEG, pitch: Math.asin(d.y) / DEG }; },
    /** The share of the picture over the horizon. */
    sky() { return 0.5 - Math.tan(-f.view().pitch * DEG) / (2 * Math.tan((camera.fov * DEG) / 2)); },
    done() { rts.dispose(); navigation.dispose(); controls.dispose(); cameraGround.bindGround(undefined); },
  };
  f.frame(2); return f;
}
type F = ReturnType<typeof page>;
const land = (f: F) => { for (let i = 0; i < 200 && f.rts.landing; i++) f.frame(); assert.ok(!f.rts.landing, 'landed'); f.frame(5); };
/** Inside a box, or nearer to it than `near`. */
const within = (boxes: readonly Box[], p: { x: number; y: number; z: number }, near = 0) => boxes.some(([x, y, z, w, h, d]) => Math.abs(p.x - x) < w / 2 + near && Math.abs(p.z - z) < d / 2 + near && p.y > y - near && p.y < y + h + near);
/** The acceptance of #10950, wherever one lands. */
function good(f: F, what: string, floor: number, open = 3) {
  const v = f.view(), over = v.p.y - floor; assert.ok(over >= 1.5 && over <= 2, `${what}: ${over.toFixed(2)} m over the floor`); assert.ok(v.pitch >= -8.01 && v.pitch <= 0.01, `${what}: pitch ${v.pitch.toFixed(1)}`);
  assert.ok(Math.abs(new THREE.Vector3().setFromMatrixColumn(f.camera.matrixWorld, 0).y) < 1e-9, `${what}: level`);
  assert.ok(!within(f.boxes, v.p, 0.3), `${what}: inside something solid`);
  for (const dy of [-10, 0, 10]) for (const dp of [0, 8]) { const a = (v.yaw + dy) * DEG, b = (v.pitch + dp) * DEG, d = f.ray(v.p, new THREE.Vector3(Math.sin(a) * Math.cos(b), Math.sin(b), -Math.cos(a) * Math.cos(b)), open); assert.equal(d, null, `${what}: something ${d?.toFixed(2)} m ahead (${dy}, ${dp})`); }
  return v;
}

// ---- #11039: the choice of the place is a part of its own; these three run before it is there
const AIR = { eye: [0, 30, 40], at: [0, 0, 0] } as const, spot = (f: F) => f.under(800, 450)!;
test('the part does not come: the camera glides toward the place, and the next double click asks for it again', async () => {
  const alive = setInterval(() => {}, 100), f = page(AIR); let asked = 0; try {
    const error = new Error('offline'), load = loadLanding(async () => { asked++; throw error; }), place = spot(f), was = f.camera.position.distanceTo(place); f.twice(800, 450); f.frame(30);
    assert.ok(f.rts.landing && Math.abs(f.camera.position.distanceTo(place) - was) < 1e-6, 'it waits'); await load; assert.ok((globalThis as unknown as Record<string, WeakSet<object>>)[ALONE].has(error), 'the page is not loaded anew for it'); f.frame(90);
    assert.equal(asked, 2, 'tried once more'); assert.ok(!f.rts.landing); const now = f.camera.position.distanceTo(place); assert.ok(now >= 5 && now < 17, `${now.toFixed(1)} m from it`); assert.ok(f.view().pitch < -20, 'the old glide, from above');
  } finally { clearInterval(alive); f.done(); }
});
test('the part takes long: after three seconds the camera glides; the wheel before that ends the wait, and nothing moves later', async () => {
  const real = performance.now, f = page(AIR), g = page(AIR); let give = (_: typeof import('./landing.ts')) => {}, shift = 0; const load = loadLanding(() => new Promise((r) => { give = r; })); try {
    performance.now = () => real.call(performance) + shift; const place = spot(f); f.twice(800, 450); g.twice(800, 450); f.frame(5); g.frame(5); g.send('wheel', 500, 500, { deltaY: 100, deltaMode: 0 }); assert.ok(!g.rts.landing, 'let go'); g.frame(90);
    shift = 2500; f.frame(5); assert.ok(f.rts.landing, 'it waits still'); shift = 3500; f.frame(90); assert.ok(!f.rts.landing && f.camera.position.distanceTo(place) < 17);
    const stands = g.camera.position.clone(); give(await import('./landing.ts')); await load; g.frame(60); assert.ok(g.camera.position.distanceTo(stands) < 1e-6);
  } finally { performance.now = real; give(await import('./landing.ts')); f.done(); g.done(); }
});
test('once it is there: a double click lands at once', async () => { await loadLanding(); const f = page(AIR); try { f.twice(800, 450); land(f); good(f, 'from the air', 0); } finally { f.done(); } });

for (const [shape, size] of [['a desktop', DESK], ['a phone held upright', PHONE]] as const)
  test(`from 5 to 300 m up, at every angle, on ${shape}: eye height, nearly level, 35 to 50 % sky, the place in the picture, no step back`, () => {
    let landings = 0;
    for (const up of [5, 12, 30, 80, 160, 300]) for (const down of [4, 12, 25, 45, 70, 89]) for (const [kx, ky] of [[0.5, 0.5], [0.2, 0.7], [0.85, 0.9]]) {
      const on = up / Math.tan(down * DEG); if (on > 280) continue;
      const f = page({ size, eye: [0, up, Math.min(on, 250)], at: [0, 0, Math.min(on, 250) - on] }); try {
        const x = size[0] * kx, y = size[1] * ky, place = f.under(x, y); if (!place || Math.abs(place.x) > 280 || Math.abs(place.z) > 280 || place.y < -1) continue;
        const before = f.view(), what = `${up} m up, ${down} degrees down, at ${kx}, ${ky}`, was = before.p.distanceTo(place); f.twice(x, y);
        let last = f.view(), turned = 0; for (let i = 0; i < 1.7 / FRAME; i++) { f.frame(); const v = f.view(); turned = Math.max(turned, Math.abs(v.pitch - last.pitch) + Math.abs(((v.yaw - last.yaw + 540) % 360) - 180)); last = v; }
        const v = good(f, what, 0), sky = f.sky(); landings++;
        assert.ok(sky >= 0.35 && sky <= 0.5, `${what}: ${(sky * 100).toFixed(0)} % sky`); assert.ok(turned < 6, `${what}: a turn of ${turned.toFixed(1)} degrees in a frame`);
        assert.ok(v.p.distanceTo(place) <= was + 1e-6, `${what}: farther from the place than before`); assert.ok(Math.abs(((v.yaw - before.yaw + 540) % 360) - 180) < 0.01, `${what}: the visitor's own heading`);
        assert.ok(f.rts.pivot.distanceTo(place) < 0.05, `${what}: the pressed place is the pivot`); assert.ok(f.inPicture(place), `${what}: and in the picture`);
        assert.ok(Math.abs(Math.hypot(v.p.x - place.x, v.p.z - place.z) - LANDING.before) < 0.01 || was < 16, `${what}: 8 m before it`);
        f.frame(60); const after = f.view(); assert.ok(after.p.distanceTo(v.p) < 1e-6 && Math.abs(after.pitch - v.pitch) < 1e-3, `${what}: it stays`);
      } finally { f.done(); }
    }
    assert.ok(landings > 70, `${landings} landings`);
  });

for (const [shape, size] of [['a desktop', DESK], ['a phone held upright', PHONE]] as const)
  test(`#11104: out of Broadcast's 58 degrees on ${shape}: the place is in the picture one lands with, which has 45`, () => {
    for (const eye of [[0, 1.7, 8], [0, 2.2, 9], [0, 6, 14], [0, 20, 30]]) for (const kx of [0.1, 0.5, 0.9]) for (const ky of [0.55, 0.75, 0.95]) {
      const f = page({ size, eye, at: [0, 1, 0] }), back = freeLens(), lens = (v: number) => { f.camera.fov = v; f.camera.updateProjectionMatrix(); }; try {
        lens(58); const place = f.under(size[0] * kx, size[1] * ky)!; f.twice(size[0] * kx, size[1] * ky);
        for (let i = 0; i < 200; i++) { lens(back(f.camera.fov, 'manual', FRAME)); f.frame(); }
        assert.equal(f.camera.fov, 45); assert.ok(f.inPicture(place), `from ${eye}, clicked at ${kx}, ${ky}`);
      } finally { f.done(); }
    }
  });

test('standing already: a double click walks nearer, never past half the way, never back', () => {
  for (const far of [3, 5, 9, 14, 30, 120]) { const f = page({ eye: [0, 1.7, 0], at: [0, 1.6, -10] }); try {
    const place = new THREE.Vector3(0, 0, -far), [x, y] = f.px(place); if (y > f.H) { f.done(); continue; }
    f.twice(x, y); land(f); const v = good(f, `${far} m ahead`, 0), on = -v.p.z; assert.ok(on >= -1e-6, `${far} m: a step back of ${-on}`); assert.ok(far - on >= Math.min(4, far) - 0.01 && far - on <= Math.max(8, far / 2) + 0.01, `${far} m: ${far - on} m before it`); assert.ok(f.inPicture(place));
  } finally { f.done(); } }
});

test('the height goes first and the pitch comes up late; a far flight takes longer; the picture never goes dark on a free way', () => {
  const f = page({ eye: [0, 60, 60], at: [0, 0, 0] }); try {
    f.twice(800, 450); const v0 = f.view(), n = Math.round(flightSeconds(v0.p.distanceTo(new THREE.Vector3(0, 1.7, 8))) / FRAME); f.frame(Math.round(n * 0.4)); const mid = f.view();
    assert.ok(mid.pitch - v0.pitch < 3, `still looking down: ${mid.pitch.toFixed(0)}`); assert.ok((v0.p.y - mid.p.y) / (60 - 1.7) > (v0.p.z - mid.p.z) / (60 - 8), 'the height is ahead'); assert.ok(!f.canvas.style.filter);
    f.frame(Math.round(n * 0.6) + 1); good(f, 'landed', 0); assert.ok(flightSeconds(5) === 0.8 && flightSeconds(300) === 1.6);
  } finally { f.done(); }
});

const person = (x: number, z: number, face: number, y = 0): Body => ({ at: [x, y, z], face: [Math.sin(face * DEG), 0, -Math.cos(face * DEG)] });
const chest = (b: Body) => new THREE.Vector3(b.at[0], b.at[1] + 1.2, b.at[2]);
test('Souls near the place are in the picture, unless a house hides them or they stand behind the visitor', () => {
  const two = [person(14, -6, 0), person(16, -8, 180)];
  for (const [what, bodies, boxes, seen] of [['two talking to the right', two, [], true], ['behind a house', two, [[8, 0, -5, 4, 6, 24]], false], ['behind the visitor', [person(0, 24, 0)], [], false]] as [string, Body[], Box[], boolean][]) {
    const f = page({ eye: [0, 50, 45], at: [0, 0, 0], bodies, boxes }); try {
      f.twice(800, 450); land(f); const v = good(f, what, 0); assert.equal(bodies.every((b) => f.inPicture(chest(b))), seen, what); assert.ok(f.inPicture(new THREE.Vector3(0, 0, 0)), `${what}: the place too`);
      if (!seen) assert.ok(Math.abs(v.yaw) < 0.01 || what === 'behind a house', `${what}: the visitor's own heading`);
      for (const b of bodies) assert.ok(Math.hypot(b.at[0] - v.p.x, b.at[2] - v.p.z) >= LANDING.body);
    } finally { f.done(); }
  }
});

test('a crowd on the very spot: never inside a body, nor a back at the nose', () => {
  const bodies = [...Array(60)].map((_, i) => person((i % 10) * 1.2 - 5.4, Math.floor(i / 10) * 1.6 + 4, i * 40)), f = page({ eye: [0, 40, 40], at: [0, 0, 0], bodies }); try {
    f.twice(800, 450); land(f); const v = good(f, 'crowd', 0), near = Math.min(...bodies.map((b) => Math.hypot(b.at[0] - v.p.x, b.at[2] - v.p.z))); assert.ok(near >= LANDING.body, `${near} m from a body`);
  } finally { f.done(); }
});

test('a Soul: 4 to 5 m from it, from its face side; from another side when a wall stands before its face', () => {
  const soul = person(3, -2, 90), look = (boxes: Box[]) => { const f = page({ eye: [0, 40, 30], at: [3, 1, -2], bodies: [soul], boxes, focus: () => ({ soul }) }); f.twice(800, 450); land(f); return f; };
  for (const [boxes, face] of [[[], true], [[[4.4, 0, -2, 0.3, 3, 8]], false]] as [Box[], boolean][]) { const f = look(boxes); try {
    const v = good(f, 'a Soul', 0, 2), d = Math.hypot(v.p.x - 3, v.p.z + 2), front = ((v.p.x - 3) * soul.face[0] + (v.p.z + 2) * soul.face[2]) / d; assert.ok(d >= 3.3 && d <= 5, `${d} m`); assert.equal(front > 0.4, face, `front ${front}`); assert.ok(f.inPicture(chest(soul)) && f.inPicture(new THREE.Vector3(3, 0, -2)));
  } finally { f.done(); } }
});

test('a thing: from its front, farther off the larger it is', () => {
  const far: number[] = []; for (const r of [0.6, 1.4, 2.8]) { const s = (r * 2) / Math.sqrt(3), f = page({ eye: [0, 30, 30], at: [0, 0, 0], boxes: [[0, 0, 0, s, s, s]], focus: () => ({ center: [0, s / 2, 0], radius: r, front: [1, 0, 0] }) }); try {
    f.twice(800, 450); land(f); const v = good(f, `thing ${r}`, 0, 0.8); far.push(Math.hypot(v.p.x, v.p.z)); assert.ok(v.p.x > Math.abs(v.p.z), 'its front'); assert.ok(f.inPicture(new THREE.Vector3(0, s / 2, 0)));
  } finally { f.done(); } }
  assert.ok(far[0] >= 2.5 && far[0] < far[1] && far[1] < far[2], far.join(', '));
});

test('a wall and a roof: on the ground before the house, facing it, never in it', () => {
  const house: Box = [0, 0, -10, 12, 7, 10];
  const t = page({ eye: [10, 40, 60], at: [0, 9, 4], boxes: [[0, 0, 0, 12, 12, 8]] }); try {  // high up on a wall: from far enough to see it
    const high = t.under(800, 450); assert.ok(high && high.y > 7 && high.y < 11.9, `${high?.y}`); t.twice(800, 450); land(t); good(t, 'high on a wall', 0, 6);
    assert.ok(t.inPicture(high!), 'the pressed place is in the picture');
  } finally { t.done(); }
  const mill: Box = [7, 0, 4, 6, 12, 6], g = page({ eye: [2, 40, 40], at: [0, 5, -5], boxes: [house, mill] }); try {
    g.twice(800, 450); land(g); const v = good(g, 'a mill in the front yard', 0, 4), side = [0.35, 0.6, 0.85].flatMap((k) => [-k, k]).filter((k) => { const a = v.yaw * DEG + Math.atan((k * 0.4142 * 16) / 9); return g.ray(v.p, new THREE.Vector3(Math.sin(a), 0, -Math.cos(a)), 6) !== null; });
    assert.ok(side.length <= 1, `it fills ${side.length} of 6 looks to the sides`); assert.ok(g.inPicture(new THREE.Vector3(0, 2, -5)));
  } finally { g.done(); }
  for (const [what, eye, at] of [['its wall', [6, 14, 40], [2, 4, -5]], ['its roof', [0, 60, 20], [0, 7, -10]], ['its roof, straight down', [0, 80, -9.9], [0, 7, -10]]] as const) { const f = page({ eye, at, boxes: [house] }); try {
    f.twice(800, 450); land(f); const v = good(f, what, 0, 4), d = Math.max(Math.abs(v.p.x) - 6, v.p.z + 5, -v.p.z - 15); assert.ok(d >= 4 && d <= 23, `${what}: ${d.toFixed(1)} m before it`); assert.ok(f.inPicture(new THREE.Vector3(0, 2, v.p.z > -5 ? -5 : -10)), `${what}: facing it`);
  } finally { f.done(); } }
});

test('among walls the view turns to the nearest open way, and no landing looks at a wall', () => {
  const lane: Box[] = [[-5, 0, 0, 1, 6, 60], [5, 0, 0, 1, 6, 60], [0, 0, -4, 9, 6, 1]], f = page({ eye: [0, 60, 10], at: [0, 0, 0], boxes: lane }); try { f.twice(800, 450); land(f); good(f, 'the end of a lane', 0); } finally { f.done(); }
  const yard: Box[] = [[-4, 0, 0, 0.4, 4, 8.4], [4, 0, 0, 0.4, 4, 8.4], [0, 0, -4, 8, 4, 0.4], [0, 0, 4, 8, 4, 0.4]], g = page({ eye: [0, 40, 3], at: [0, 0, 0], boxes: yard }); try { g.twice(800, 450); land(g); const v = good(g, 'a small yard', 0); assert.ok(Math.abs(v.p.x) < 3.3 && Math.abs(v.p.z) < 3.3, 'in the yard'); } finally { g.done(); }
});

test('a deck, a bridge, a crown, a slope, water and the edge of the land', () => {
  const run = (what: string, p: Page, floor: (v: THREE.Vector3) => number, more: (f: F, v: ReturnType<F['view']>) => void = () => {}) => { const f = page(p); try { f.twice(f.W / 2, f.H / 2); land(f); const v = good(f, what, floor(f.camera.position)); more(f, v); } finally { f.done(); } };
  run('a wide deck', { eye: [0, 40, 30], at: [0, 5, 0], boxes: [[0, 4.6, 0, 30, 0.4, 30]] }, () => 5);
  run('a bridge, across', { eye: [30, 30, 0], at: [0, 5, 0], boxes: [[0, 4.6, 0, 4, 0.4, 60]] }, () => 5, (_, v) => assert.ok(Math.abs(v.p.x) < 2, 'on it, looking along it'));
  run('a tree', { eye: [0, 40, 30], at: [0, 8, 0], boxes: [[0, 0, 0, 0.6, 5, 0.6], [0, 5, 0, 7, 1.5, 7], [0, 6.5, 0, 4, 1.5, 4], [0, 8, 0, 2, 1, 2]] }, () => 0, (f) => assert.ok(f.inPicture(new THREE.Vector3(0, 1.5, 0))));
  run('under a crown', { eye: [0, 8, 26], at: [0, 0, 0], boxes: [[1.5, 0, 0, 0.6, 5, 0.6], [0, 3.4, 4, 14, 4, 14]] }, () => 0);
  for (const [a, b] of [[0, 40], [40, 0], [0, -40]]) { const slope: Ground = (x, z) => (Math.abs(x) <= SPAN && Math.abs(z) <= SPAN ? 0.6 * z : null), at = [0, 0, 0]; run(`a steep slope from ${a}, ${b}`, { ground: slope, eye: [a, 40 + 0.6 * b, b], at }, (p) => 0.6 * p.z, (f) => assert.ok(f.inPicture(new THREE.Vector3(0, 0, 0)))); }
  run('water', { ground: (x, z) => (flat(x, z) === null ? null : x > -20 ? 1.4 : 3), eye: [0, 40, 30], at: [0, 1.4, 0] }, () => 1.4);
  run('the edge of the land', { eye: [0, 40, -SPAN + 40], at: [0, 0, -SPAN + 5] }, () => 0, (f, v) => { const a = v.yaw * DEG; assert.notEqual(flat(v.p.x + 15 * Math.sin(a), v.p.z - 15 * Math.cos(a)), null, 'it looks over land'); });
});

test('a way that crosses a solid is a short dip to dark, nothing in between; with reduced motion the view is there at once', () => {
  // clicked past the eaves of a wide roof: down there the straight way goes through it
  const boxes: Box[] = [[0, 6, 15.6, 60, 0.5, 20]], p = { eye: [0, 40, 30], at: [0, 0, 0], boxes } as const, f = page({ ...p, boxes }); try {
    assert.ok(f.under(800, 450)!.y < 0.01, 'the ground is hit'); f.twice(800, 450); const from = f.view().p, seen = new Set<string>(); let dark = 1, end = 0;
    for (let i = 0; i < 100; i++) { f.frame(); const v = f.view().p, filter = f.canvas.style.filter; if (filter) dark = Math.min(dark, Number(/[\d.]+/.exec(filter)![0])); if (filter) end = i; seen.add(v.toArray().map((n) => n.toFixed(3)).join()); }
    good(f, 'after the dip', 0); assert.ok(seen.size === 2 && seen.has(from.toArray().map((n) => n.toFixed(3)).join()), `${seen.size} places`); assert.ok(dark < 0.15 && end * FRAME < 0.4, `dark ${dark}, ${end} frames`); assert.equal(f.canvas.style.filter, '');
  } finally { f.done(); }
  const g = page({ eye: [0, 60, 60], at: [0, 0, 0], reduced: true }); try { g.twice(800, 450); g.frame(); good(g, 'at once', 0); } finally { g.done(); }
});

test('in the air: a click lets it go on, choosing a Soul too, a second double click goes to the new place, a drag, a key and the wheel stop it', () => {
  const start = () => { const f = page({ eye: [0, 80, 60], at: [0, 0, 0] }); f.twice(800, 450); f.frame(20); return f; };
  for (const [what, act, lands] of [['a click', (f: F) => f.click(500, 500), true], ['a Soul is chosen', (f: F) => f.choose('s_a'), true], ['a right press', (f: F) => { f.send('pointerdown', 500, 500, { button: 2 }); f.send('pointerup', 500, 500, { button: 2 }); }, false],
    ['a drag', (f: F) => { f.send('pointerdown', 500, 500); f.send('pointermove', 540, 500, { buttons: 1 }); f.send('pointerup', 540, 500); }, false], ['the wheel', (f: F) => f.send('wheel', 500, 500, { deltaY: 100, deltaMode: 0 }), false]] as [string, (f: F) => void, boolean][]) {
    const f = start(); try { act(f); land(f); if (lands) { const v = good(f, what, 0); assert.ok(Math.abs(v.p.z - 8) < 0.01 && Math.abs(v.p.x) < 0.01, what); } else assert.ok(f.view().p.y > 10, `${what}: ${f.view().p.y}`); } finally { f.done(); }
  }
  const f = start(); try { const place = f.under(1100, 500)!; f.twice(1100, 500); land(f); good(f, 'a second double click', 0); assert.ok(f.inPicture(place) && f.rts.pivot.distanceTo(place) < 3, `${f.rts.pivot.distanceTo(place)}`); } finally { f.done(); }
});

test('after a landing the next drag turns round the pressed place, and the wheel and a double tap work from there', () => {
  const f = page({ eye: [0, 60, 60], at: [0, 0, 0] }); try {
    const place = f.under(700, 400)!; f.rts.touchFly(700, 400); land(f); const v = good(f, 'a double tap', 0); assert.ok(f.rts.pivot.distanceTo(place) < 0.05);
    const [x, y] = f.px(place); f.send('pointerdown', x, y); f.frame(); assert.ok(f.view().p.distanceTo(v.p) < 1e-6 && Math.abs(f.view().yaw - v.yaw) < 1e-3, 'a press moves nothing'); f.send('pointermove', x + 200, y, { buttons: 1 }); f.frame(2); f.send('pointerup', x + 200, y); f.frame(30); assert.ok(Math.hypot(...f.px(place).slice(0, 2).map((n, i) => n - [x, y][i])) < 2 && f.view().p.distanceTo(v.p) > 1);
  } finally { f.done(); }
});

const HOUSE: Box = [0, 0, -10, 12, 7, 10], HOLLOW: Box[] = [[0, 0, -5.125, 12, 3.2, 0.25], [0, 0, -14.875, 12, 3.2, 0.25], [-5.875, 0, -10, 0.25, 3.2, 9.5], [5.875, 0, -10, 0.25, 3.2, 9.5], [0, 3.2, -10, 12, 0.25, 10]];
test('a wall clicked on foot, from 3 to 15 m, and the grass at its foot: one stays before the house', () => {
  for (const [name, boxes] of [['a solid house', [HOUSE]], ['a house with rooms', HOLLOW], ['a hut', [[0, 0, -7.5, 5, 3, 5]]]] as [string, Box[]][]) for (const size of [DESK, PHONE]) for (const from of [3, 5, 7, 15]) for (const y of [0.9, 1.7, 2.6]) {
    const what = `${name}, ${from} m, ${y} m up`, f = page({ size, boxes, eye: [0.5, 1.7, from - 5], at: [1, y, -5] }); try {
      const at = f.under(f.W / 2, f.H / 2)!; f.twice(f.W / 2, f.H / 2); land(f); const v = good(f, what, 0, 2.4);
      assert.ok(v.p.z > -3, `${what}: before the wall`); assert.ok(f.inPicture(at), `${what}: in the picture`); assert.ok(Math.abs(((v.yaw + 540) % 360) - 180) < 45, `${what}: facing it`); assert.ok(v.p.distanceTo(at) < Math.max(from, 3) + 0.7, `${what}: no step back`);
    } finally { f.done(); }
  }
  for (const z of [-4.95, -4.8, -4.6, -4]) for (const eye of [[0, 1.7, 2], [3, 1.7, 0], [0, 30, 20]]) { const f = page({ boxes: [HOUSE], eye, at: [0, 0, z] }); try { f.twice(800, 450); land(f); assert.ok(!within(f.boxes, f.camera.position, 0.3) && f.camera.position.z > -5, `grass ${z} from ${eye}`); } finally { f.done(); } }
});

test('in towns of closed boxes no click lands in one', () => {
  let seed = 11, walls = 0; const rnd = () => (seed = (seed * 1664525 + 1013904223) % 4294967296) / 4294967296;
  for (let i = 0; i < 1500; i++) {
    const street = 7 + rnd() * 14, boxes: Box[] = []; for (let a = -3; a <= 3; a++) for (let b = -3; b <= 3; b++) if (rnd() > 0.15) boxes.push([b * (14 + street / 2), 0, a * (12 + street), 8 + rnd() * 6, 3 + rnd() * 13, 8 + rnd() * 6]);
    // a drawn box: a ray meets it from without only
    const solid = (o: readonly number[], u: readonly number[], far: number) => { let first = Infinity, side = 0; for (const [x, y, z, w, h, d] of boxes) { const lo = [x - w / 2, y, z - d / 2], hi = [x + w / 2, y + h, z + d / 2]; let t0 = -Infinity, t1 = Infinity, k = 0; for (let j = 0; j < 3; j++) { if (Math.abs(u[j]) < 1e-12) { if (o[j] < lo[j] || o[j] > hi[j]) t0 = Infinity; continue; } const p = Math.min((lo[j] - o[j]) / u[j], (hi[j] - o[j]) / u[j]); if (p > t0) { t0 = p; k = j; } t1 = Math.min(t1, Math.max((lo[j] - o[j]) / u[j], (hi[j] - o[j]) / u[j])); } if (t0 <= t1 && t0 >= 0 && t0 < first) { first = t0; side = k; } } return first <= far ? { first, side } : null; };
    const up = rnd() < 0.5 ? 1.7 : 5 + rnd() * 90, eye = [(rnd() - 0.5) * 80, up, (rnd() - 0.5) * 80] as const; if (within(boxes, { x: eye[0], y: up, z: eye[2] }, 0.5)) continue;
    const yaw = rnd() * 2 * Math.PI, pitch = up < 2 ? 0.1 - rnd() * 0.3 : -0.1 - rnd() * 1.4, u = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), -Math.cos(yaw) * Math.cos(pitch)] as const, hit = solid(eye, u, 300); if (!hit) continue; walls++;
    const world: LandingWorld = { bodies: [], ground: (x, z) => (Math.abs(x) < 200 && Math.abs(z) < 200 ? 0 : null), solid: (o, d, far) => solid(o, d, far)?.first ?? null }, normal = [0, 0, 0] as [number, number, number]; normal[hit.side] = -Math.sign(u[hit.side]);
    const to = landing({ eye, yaw, point: [eye[0] + u[0] * hit.first, up + u[1] * hit.first, eye[2] + u[2] * hit.first], normal, half: 0.4142, aspect: 16 / 9 } as Click, world); assert.ok(to, `${i}: a place`); assert.ok(!within(boxes, { x: to.eye[0], y: to.eye[1], z: to.eye[2] }, 0.3), `${i}: in a house`);
  }
  assert.ok(walls > 500, `${walls} walls and roofs`);
});

test('a place in a packed crowd: at eye height beside the crowd, looking at it', () => {
  const crowd = Array.from({ length: 400 }, (_, i) => person((i % 20) - 9.5, Math.floor(i / 20) - 9.5, 0)), f = page({ eye: [0, 40, 30], at: [0, 0, 0], bodies: crowd }); try {
    f.twice(800, 450); land(f); const v = good(f, 'a crowd', 0); assert.ok(f.inPicture(new THREE.Vector3())); assert.ok(crowd.every((b) => Math.hypot(b.at[0] - v.p.x, b.at[2] - v.p.z) > LANDING.body), 'in nobody');
  } finally { f.done(); }
});

test('a place near one\'s feet: no step back; the view goes down for it, at most 16 degrees, and stays level when that is not enough', () => {
  for (const [z, seen] of [[0.6, false], [1.5, false], [2, false], [2.5, true], [3, true]] as const) { const f = page({ eye: [0, 1.7, z], at: [0, 0, 0] }); try {
    const was = f.camera.position.z;  // OrbitControls keeps 2 m from the point looked at
    f.twice(800, 450); land(f); const v = f.view(); assert.ok(Math.hypot(v.p.x, v.p.z) <= was + 0.01, `${z}: no step back, ${v.p.toArray()}`); assert.ok(seen ? v.pitch >= -16.01 && v.pitch <= -3.99 : Math.abs(v.pitch + 4) < 0.01, `${z}: ${v.pitch}`); assert.equal(f.inPicture(new THREE.Vector3()), seen, `${z}: in the picture`);
  } finally { f.done(); } }
});

test('another view taken during a landing ends it: the overview, a framing', () => {
  const f = page({ eye: [0, 80, 60], at: [0, 0, 0] }); try {
    f.twice(800, 450); f.frame(20); assert.ok(f.rts.landing); f.canvas.dispatchEvent(new Event('blur')); f.camera.position.set(100, 120, 100); f.controls().target.set(0, 0, 0); f.camera.lookAt(0, 0, 0);
    f.frame(100); assert.ok(!f.rts.landing); assert.ok(f.camera.position.distanceTo(new THREE.Vector3(100, 120, 100)) < 0.1, f.camera.position.toArray().join()); assert.equal(f.canvas.style.filter ?? '', '');
  } finally { f.done(); }
});

test('the choice in slices: the same answer as at once, a few rays a frame; a model that is never ready is not waited for', () => {
  const now = performance.now; let t = 0, rays = 0, most = 0; try {
    const world: LandingWorld = { bodies: [], ground: () => 0, solid: (o, d, far) => { rays++; t += 1; return d[1] < 0 && o[1] / -d[1] <= far ? o[1] / -d[1] : null; } }, click: Click = { eye: [0, 40, 40], yaw: 0, point: [0, 0, 0], normal: null, half: 0.4142, aspect: 16 / 9 }, once = landing(click, world);
    performance.now = () => t; const next = choosing(world, (w) => landing(click, w), 5); let found = null, slices = 0; for (; !found && slices < 500; slices++) { rays = 0; found = next(); most = Math.max(most, rays); }
    assert.deepEqual(found!.chosen, once); assert.ok(most <= 7 && slices > 3, `${most} rays in a slice, ${slices} slices`);
  } finally { performance.now = now; }
});

test('a Soul that floats or stands high: its head is well in the picture', () => {
  for (const size of [DESK, PHONE]) for (const up of [0, 1, 2, 3, 5]) for (const eye of [[0, 40, 30], [10, 1.7, 12]]) { const soul = { at: [3, up, -2] as const, face: [0, 0, 1] as const }, f = page({ size, eye, at: [3, up + 1, -2], bodies: [soul], focus: () => ({ soul }) }); try {
    f.twice(f.W / 2, f.H / 2); land(f); const [, y] = f.px(new THREE.Vector3(3, up + LANDING.head, -2)); assert.ok(y >= f.H * 0.12 && y < f.H * 0.6, `${up} m up from ${eye}: the head at ${((y / f.H) * 100).toFixed(0)} %`); assert.ok(f.view().pitch <= 20.01 && f.view().pitch >= -8.01);
  } finally { f.done(); } }
});

test('a choice that takes too long ends with the best stand so far', () => {
  const now = performance.now; let t = 0; try {
    // walls all round, some metres off: no stand is good, so every ray is wanted
    const world: LandingWorld = { bodies: [], ground: () => 0, solid: (o, d, far) => { t += 10; const wall = d[1] === 0 || Math.abs(d[1]) < 0.3 ? 3.1 : Infinity, down = d[1] < 0 ? o[1] / -d[1] : Infinity, v = Math.min(wall, down); return v <= far ? v : null; } };
    const click: Click = { eye: [0, 40, 40], yaw: 0, point: [0, 0, 0], normal: null, half: 0.4142, aspect: 16 / 9 }; performance.now = () => t;
    const run = (limit: number) => { t = 0; const next = choosing(world, (w) => landing(click, w), 8, () => true, limit); let found = null, slices = 0; for (; !found && slices < 5000; slices++) { t += 16; found = next(); } return { found: found!.chosen!, t }; }, whole = run(Infinity), short = run(1500);
    assert.ok(whole.t > 6000, `${whole.t} ms without a limit`); assert.ok(short.t < 2500 && short.t < whole.t, `${short.t} ms`); assert.ok(Math.abs(short.found.eye[1] - LANDING.eye) < 0.01);
  } finally { performance.now = now; }
});
