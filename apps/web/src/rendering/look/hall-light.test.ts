import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { floorSeen, HALL_GLSL, hallPlan, onDome, onWalls, outline, SEEN, SUM_SHELL_GLSL, thickPanes, WALL_GLSL, WAYS } from './hall-light.ts';

const colour = (r: number, g = r, b = r) => new THREE.Color(r, g, b);
/** A function of numbers out of a shader's text, to be run here. */
const fromShader = (text: string, name: string) => { const [, args, body] = text.match(new RegExp(`float ${name}\\(([^)]*)\\) \\{([\\s\\S]*?)\\n?\\}`))!; return new Function(...args.split(',').map((a) => a.trim().split(' ')[1]), body.replace(/\bfloat (\w+) =/g, 'let $1 =').replace(/\bpow\b/g, 'Math.pow')) as (...a: number[]) => number; };
const lit = fromShader(HALL_GLSL, 'hallLit'), sunShare = fromShader(HALL_GLSL, 'sunShare'), weight = fromShader(SUM_SHELL_GLSL, 'shellWeight');
/** The light in a hall of this frame (its own colour) and these panes, a channel at a time. */
const hall = ({ frame, share, pane, glow = colour(0) }: { frame: THREE.Color; share: number; pane: THREE.Color; glow?: THREE.Color }, sees: number, now: { ground?: THREE.Color; lamps?: THREE.Color; sky: THREE.Color; sun?: number }) => new THREE.Color(...(['r', 'g', 'b'] as const)
  .map((c) => lit(share * frame[c], share, (1 - share) * ((pane[c] + glow[c]) * now.sky[c] + glow[c] * (now.sun ?? 0)), now.ground?.[c] ?? 0, now.lamps?.[c] ?? 0, sees)) as [number, number, number]);
void test('the plan says where the hall is, how high it is there, and a place to stand in it', () => {
  const inside = (x: number, y: number, z: number) => (Math.hypot(x, z) < 20 && y > 0 && y < 12 - Math.hypot(x, z) / 4 ? 1 : 0);
  const plan = hallPlan({ at: inside, fits: () => false, outside: () => false, box: [-32, -2, -32, 32, 14, 32], grid: { nx: 32, ny: 8, nz: 32, dx: 2, dy: 2, dz: 2 } })!;
  const at = (x: number, z: number) => plan.data.slice((Math.floor((z + 32) / 2) * 32 + Math.floor((x + 32) / 2)) * 2).slice(0, 2);
  assert.deepEqual([...at(1, 1)], [1, 14]); assert.equal(at(15, 1)[1], 10); assert.deepEqual([...at(25, 1)], [0, 0]);
  assert.equal(inside(...(plan.middle.toArray() as [number, number, number])), 1); assert.ok(Math.abs(plan.floor - Math.PI * 400) < 60, String(plan.floor));
  assert.equal(hallPlan({ at: () => 0, fits: () => false, outside: () => true, box: [0, 0, 0, 4, 4, 4], grid: { nx: 2, ny: 2, nz: 2, dx: 2, dy: 2, dz: 2 } }), null);
});

void test('under a wall that leans out is the open, at its foot inside the hall, and at a door one fades into the other', () => {
  // a hall 40 m wide and 14 high; its wall stands at 20 m, 2 m thick, and leans out over 6 m that the mask takes for inside; a door 6 m wide at +x
  const far = (x: number, z: number) => Math.hypot(x, z), door = (x: number, z: number) => x > 0 && Math.abs(z) < 3, wall = (x: number, y: number, z: number) => far(x, z) >= 20 && far(x, z) < 22 && !(door(x, z) && y < 5);
  const at = (x: number, y: number, z: number) => (!wall(x, y, z) && (far(x, z) < 20 ? y < 14 : far(x, z) < 28 && y < 5) ? 1 : 0), outside = (x: number, y: number, z: number) => !at(x, y, z) && !wall(x, y, z);
  const plan = hallPlan({ at, fits: (x, y, z) => !!at(x, y, z) && far(x, z) < 15, outside, box: [-40, 0, -40, 40, 16, 40], grid: { nx: 80, ny: 8, nz: 80, dx: 1, dy: 2, dz: 1 } })!, share = (x: number, z: number) => plan.data[(Math.floor(z + 40) * 80 + Math.floor(x + 40)) * 2];
  for (const [x, z] of [[-1, 0], [0, 1], [0, -1]]) { assert.ok(share(18.9 * x, 18.9 * z) > 0.95, 'a metre inside'); assert.ok(share(23.1 * x, 23.1 * z) < 0.05, 'a metre outside'); }
  assert.ok(share(5.5, 0.5) > 0.9 && share(35.5, 0.5) < 0.1 && Math.abs(share(21.5, 0.5) - 0.5) < 0.3, 'through the door');
  // and the same out of the outline's few numbers
  const sides = outline(plan, { box: [-40, 0, -40, 40, 16, 40], grid: { nx: 80, ny: 8, nz: 80, dx: 1, dy: 2, dz: 1 } }), of = (x: number, z: number) => {
    const dx = x - plan.middle.x, dz = z - plan.middle.z, way = ((Math.atan2(dz, dx) / (2 * Math.PI) + 1) % 1) * WAYS, n = Math.floor(way) % WAYS, m = (n + 1) % WAYS, t = way % 1, [r, w] = [0, 1].map((i) => sides[n * 2 + i] * (1 - t) + sides[m * 2 + i] * t);
    return 1 - THREE.MathUtils.smoothstep(Math.hypot(dx, dz), r - w, r + w);
  };
  for (let a = 0.6; a < 5.7; a += 0.1) { assert.ok(of(18 * Math.cos(a), 18 * Math.sin(a)) > 0.9, `inside at ${a.toFixed(1)}`); assert.ok(of(24 * Math.cos(a), 24 * Math.sin(a)) < 0.1, `outside at ${a.toFixed(1)}`); }
  for (const x of [5.5, 12.5, 18.5, 21.5, 26.5, 35.5]) assert.ok(Math.abs(of(x, 0.5) - share(x, 0.5)) < 0.15, `through the door at ${x}: ${of(x, 0.5).toFixed(2)}, ${share(x, 0.5).toFixed(2)}`);
  let most = 0; for (let z = -39.5; z < 39; z++) for (let x = -39.5; x < 39; x++) for (const [a, b] of [[1, 0], [0, 1]]) if (!wall(x, 1, z) && !wall(x + a, 1, z + b)) most = Math.max(most, Math.abs(share(x, z) - share(x + a, z + b)));
  assert.ok(most <= 0.1 + 1e-6, `from one metre to the next ${most}`);
});

void test('the pictures of a shell count by how much of its view each pixel is, without the floor', () => {
  let all = 0; for (let n = 0; n < 6; n++) for (let j = 0; j < SEEN; j++) for (let i = 0; i < SEEN; i++) all += weight(n, (i + 0.5) / SEEN * 2 - 1, (j + 0.5) / SEEN * 2 - 1);
  assert.ok(Math.abs(all * 4 / SEEN ** 2 / (2 * Math.PI) - 1) < 2e-3, 'half a sphere'); assert.equal(weight(0, 0.1, -0.2), 0); assert.equal(weight(5, 0, 0), 0); assert.ok(weight(4, 0.1, -0.2) > 0);
});

void test('a pale frame passes the floor\'s light on, paler than a dark one, and no hall gives out more than comes in', () => {
  const sees = floorSeen({ floor: Math.PI * 1600, high: 30 }), now = { ground: colour(1, 0.4, 0.2), sky: colour(1) }, of = (frame: THREE.Color, pane = colour(1)) => hall({ frame, share: 0.5, pane }, sees, now);
  assert.ok(Math.abs(sees - 0.64) < 0.01);
  const pale = of(colour(0.8)), dark = of(colour(0.1));
  assert.ok(pale.r > dark.r && pale.r > pale.b, 'the red floor shows in it'); assert.ok(pale.r < 1 && pale.b > 0.2);
  const teal = of(colour(0.8), colour(0.3, 0.9, 0.8)); assert.ok(teal.g > teal.r, 'and so do the panes');
  const nothing = hall({ frame: colour(0), share: 0, pane: colour(1) }, sees, { sky: colour(0.7) }); assert.ok(Math.abs(nothing.g - 0.7) < 0.07, 'no shell to speak of: the open sky');
});

void test('white panes over half a shell of half-grey clay: the clay is a quarter to a bit over a third as bright as they are', () => {
  const sky = Math.PI, one = lit(0.25, 0.5, 0.5 * sky, 0, 0, 1) * 0.5 / Math.PI, all = lit(0.25, 0.5, 0.5 * sky, 0, 0, 0) * 0.5 / Math.PI;
  assert.ok(Math.abs(one - 0.25) < 0.001, `once ${one}`); assert.ok(all > 1 / 3 && all < 0.36, `to and fro ${all}`); // the glass throws a little back, too
});

void test('a wall under deep green panes has the light of the red floor and the clay around it, not of panes it does not see', () => {
  // a hall at noon: clay a little olive, a third of what the middle sees; deep green panes; a pale sky; a red floor, half of it in the sun
  const [, args, body] = WALL_GLSL.match(/float wallLit\(([^)]*)\) \{([\s\S]*?)\n\}/)!, wall = new Function('hallLit', 'max', ...args.split(',').map((a) => a.trim().split(' ')[1]), body.replace('float clay', 'let clay')) as (...n: unknown[]) => number;
  const clay = [0.4, 0.41, 0.32], share = 0.37, pane = [0.32, 0.56, 0.54], sky = [0.7, 0.66, 0.6], ground = [0.83, 0.41, 0.23], each = (of: (i: number) => number) => [0, 1, 2].map(of), luma = (c: number[]) => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
  const middle = each((i) => lit(share * clay[i], share, (1 - share) * pane[i] * sky[i], ground[i], 0, 0.67)), side = each((i) => wall(lit, Math.max, share * clay[i], share, (1 - share) * pane[i] * sky[i], ground[i], 0, 0.67));
  assert.ok(middle[0] * clay[0] < middle[1] * clay[1], 'with the light of the middle the clay is green'); assert.ok(side[0] * clay[0] > 1.2 * side[1] * clay[1] && side[1] > side[2], `warm: ${side}`);
  assert.ok(luma(side) < luma(middle), 'and by itself less of it: the hall gives it no more than now');
  // clear air in place of panes: the wall still has less of the sky than the middle, and no shell at all is no division by nothing
  assert.ok(Number.isFinite(wall(lit, Math.max, 0, 0, 0.7, 0.4, 0, 0.67)));
});

void test('thick panes let in what their glass leaves, and glow in the sun by the colour that is in them', () => {
  const pane = (r: number, g: number, b: number, metres = 0.1) => { const m = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial()); m.geometry.setAttribute('color', new THREE.Float32BufferAttribute([r, g, b], 3)); m.geometry.setAttribute('_pane', new THREE.Float32BufferAttribute([metres, 1, 1], 3)); return m; };
  assert.equal(thickPanes([pane(0.1, 0.3, 0.3)], {}), null, 'a look without thick glass'); assert.equal(thickPanes([new THREE.Mesh()], { thickness: 0.2 }), null, 'panes without numbers');
  const teal = thickPanes([pane(0.09, 0.36, 0.36)], { thickness: 0.2, body: 0.8 })!; assert.ok(Math.abs(teal.through.r - 0.92 * 0.3) < 1e-6 && Math.abs(teal.through.g - 0.92 * 0.6) < 1e-6, 'half the thickness, the root of the colour');
  assert.ok(teal.glow.g > 2 * teal.glow.r); assert.ok(thickPanes([pane(0.5, 0.5, 0.5)], { thickness: 0.2, body: 0.8 })!.glow.g < 1e-9, 'clear glass does not glow');
  const sees = floorSeen({ floor: Math.PI * 1600, high: 30 }), light = (sun: number) => hall({ frame: colour(0.4), share: 0.5, pane: teal.through, glow: teal.glow }, sees, { sky: colour(0.7), sun });
  assert.ok(light(0).r < light(0).g && light(1).g > light(0).g); assert.ok(light(1).g < 0.5 * 0.7 + 0.2, 'no more than came');
  assert.equal(onDome(1), 0.5); assert.equal(onDome(-1), 0);
  assert.equal(onWalls(1), 0); assert.equal(onWalls(0), 0.25); assert.ok(onWalls(0.2) > onWalls(0.9));
});

void test('how much of the light on the floor is the sun\'s: most at noon, far less at low sun, none at night, and never a jump', () => {
  const share = (up: number, sun = 4, sky = 1) => sunShare(sun * up, sky);
  assert.ok(share(0.95) > 0.75 && share(0.2) < 0.6 * share(0.95), `${share(0.95)} ${share(0.2)}`); assert.equal(share(0), 0); assert.equal(share(0.9, 0), 0); assert.equal(sunShare(0, 0), 0);
  for (let up = 0.02, was = 0; up < 1; up += 0.02) { assert.ok(share(up) > was && share(up) - was < 0.08, `at ${up}`); was = share(up); }
});
