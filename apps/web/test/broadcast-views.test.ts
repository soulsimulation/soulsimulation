import assert from 'node:assert/strict';
import { test } from 'node:test';
import { viewsFor, clusters, aerial, most, worldOrbit, sunInLens, sunClear, nightRank, AERIAL_LOW, AERIAL_HIGH, SUN_CLEAR, type FoundView } from '../src/camera/broadcast-views.ts';
import { liftHorizon } from '../src/camera/broadcast-horizon.ts';
import { viewLeft } from '../src/camera/WorldBroadcast.ts';
import { makeMove, WorldTour, type MoveType } from '../src/camera/WorldTour.ts';
import { WorldDirector, drawLandmark, MEMORY, DULL_HOLD, LANDMARK_HOLD, type DirectorInput, type DirectorChoice, type Landmark } from '../src/camera/WorldDirector.ts';
import { stories, type Story, type StoryActivity } from '../src/camera/broadcast-interest.ts';

// #6511 (live director 6): vistas and aerials in every world (camera/broadcast-views.ts) and the director's use of them.
const body = (id: string, x: number, z: number, activity = 'idle', y = 0) => ({ id, p: [x, y, z], activity });
const three = [body('a', 100, 100), body('b', 104, 101), body('c', 101, 106)];
const hamlet = { named: [], bodies: three, bounds: [60, 60, 160, 160] as [number, number, number, number], built: 14, daylight: .8, sun: null };
const DEG = Math.PI / 180;
const angle = (eye: readonly number[], target: readonly number[], sun: readonly number[]) => {
  const v = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]], l = Math.hypot(...v);
  return Math.acos((v[0] * sun[0] + v[1] * sun[1] + v[2] * sun[2]) / l) / DEG;
};
/** Every pose WorldTour can make of a view, sampled finely. */
const poses = (v: FoundView, types: readonly MoveType[] = ['flyover', 'crane-up', 'crane-down', 'dolly', 'orbit', 'push', 'glide', 'detail']) => types
  .flatMap(t => [1, -1].flatMap(side => { const m = makeMove(v, t, 15, side as 1 | -1); return Array.from({ length: 21 }, (_, i) => m.at(i / 20)); }));

test('#6511 A1: a world with no named thing and three Souls together has at least two views: the world orbit and the area', () => {
  const v = viewsFor(hamlet);
  assert.ok(v.length >= 2, 'views: ' + v.map(x => x.id).join());
  assert.deepEqual(v.map(x => x.kind), ['world', 'area']);
  const area = v[1], [x, y, z] = area.p, t = area.target;
  assert.equal(area.id, 'area:3,3', 'the 30 m cell holding the middle of the three');
  assert.ok(y - t[1] >= AERIAL_LOW && y - t[1] <= AERIAL_HIGH, 'the aerial is 20 to 60 m up: ' + (y - t[1]));
  const down = Math.atan2(y - t[1], Math.hypot(x - t[0], z - t[2])) / DEG;
  assert.ok(Math.abs(down - 40) < 1, 'looking down about 40°: ' + down);
  // (on main, WorldBroadcast.viewsOf answers null for this world: no named thing, no view at all)
  assert.equal(viewsFor({ ...hamlet, bodies: three.slice(0, 2) }).length, 1, 'two Souls are no area: the world orbit alone');
});

test('#6511 clusters: a 30 m grid, neighbours merged; three or more', () => {
  const far = [body('d', 400, 400), body('e', 401, 400)];
  assert.deepEqual(clusters([...three, ...far]).map(c => c.n), [3]);
  // a group across a cell line is one area, not two of one and two
  const across = [body('a', 29, 0), body('b', 31, 0), body('c', 30, 2), body('d', 28, 3)];
  assert.deepEqual(clusters(across).map(c => c.n), [4]);
});

test('#6511 A2: the sun is never within 25° of the lens on any move of an aerial or the world orbit', () => {
  // (#12020: a tight group is seen from under 30 m, a wide one from above it: each with the moves the tour makes there)
  const wide = [body('a', 100, 100), body('b', 128, 100), body('c', 114, 128)]; let low = 0, high = 0;
  for (const cl of [clusters(three)[0], clusters(wide)[0]]) for (let a = 0; a < 360; a += 15) for (const el of [5, 20, 35, 50]) {
    const sun = [Math.cos(el * DEG) * Math.cos(a * DEG), Math.sin(el * DEG), Math.cos(el * DEG) * Math.sin(a * DEG)];
    const v = aerial(cl, .35, sun);
    const up = v ? v.p[1] - v.target[1] > 30 : false; if (v) up ? high++ : low++;
    if (v) for (const q of up ? poses(v).filter(q => q.position[1] - v.target[1] > 30) : poses(v, ['orbit', 'crane-up', 'crane-down', 'dolly', 'push', 'detail'])) assert.ok(angle(q.position, q.target, sun) >= SUN_CLEAR - 1e-6, `sun ${a}°/${el}°`);
    assert.ok(sunClear(v ?? worldOrbit(hamlet.bounds, 14, () => 0, sun), sun) || !v, 'a view is offered only with the sun clear');
  }
  assert.ok(low > 40 && high > 40, `views looked at: ${low} low, ${high} high`);
  // the sun straight down the arrival side's sightline: that side is refused, another taken
  const cl = clusters(three)[0];
  const first = aerial(cl, .8, null)!, d = [first.target[0] - first.p[0], first.target[1] - first.p[1], first.target[2] - first.p[2]], n = Math.hypot(...d);
  const sun = d.map(x => x / n), turned = aerial(cl, .8, sun)!;
  assert.ok(sunInLens(first.p, first.target, sun) && !sunInLens(turned.p, turned.target, sun), 'turned away from the sun');
});

test('#6511 A2: the night order: views with a Soul near (as #5182), then those with a light that is on by what they look at (#12119), the overview last', () => {
  // (by the lights the world has, whatever a place is called: a lamp by the plaza, one in a hand by the hill)
  const lights = [[-204, 0, 5, 'lamp', 1], [500, 0, 2, 'portable', 1]] as unknown as number[][], rank = (x: number) => nightRank({ target: [x, 0, 0] }, lights);
  const L: Landmark[] = [
    { id: 'lake', label: 'Lake', p: [0, 20, 40], target: [0, 0, 0], rank: rank(0) },
    { id: 'world:overview', label: 'Overview', p: [300, 40, 300], target: [260, 0, 260], rank: 2 },
    { id: 'plaza', label: 'Plaza', p: [-200, 20, 40], target: [-200, 0, 0], rank: rank(-200) },
    { id: 'hill', label: 'Hill', p: [500, 20, 40], target: [500, 0, 0], rank: rank(500) }];
  assert.deepEqual(L.map(l => l.rank), [1, 2, 0, 1]);
  assert.equal(nightRank({ target: [-200, 0, 0] }), 1, 'no lights known: none is lit');
  const input = (bodies: DirectorInput['bodies']): DirectorInput => ({ bodies, speaking: new Map(), now: 0, landmarks: L, daylight: .1 });
  for (let s = 0; s < 20; s++) assert.equal(drawLandmark(input([body('a', 1000, 1000)]), [], () => s / 20)?.id, 'plaza', 'nobody near a view: the lit one');
  const noLit = { ...input([body('a', 1000, 1000)]), landmarks: L.filter(l => l.id !== 'plaza' && l.id !== 'lake') };
  for (let s = 0; s < 20; s++) assert.equal(drawLandmark(noLit, [], () => s / 20)?.id, 'hill', 'then the rest, the overview last');
  assert.equal(drawLandmark(input([body('a', 2, 2)]), [], () => .5)?.id, 'lake', 'a Soul near the lake: #5182 keeps it first');
  const day = { ...input([body('a', 1000, 1000)]), daylight: .8 };
  assert.equal(new Set(Array.from({ length: 40 }, (_, s) => drawLandmark(day, [], () => s / 40)?.id)).size, 4, 'by day, all');
});

test('#6511 A2: the bridge picks the view nearest the next story; the 5-minute rule keeps a shown view out while others exist', () => {
  const L: Landmark[] = [{ id: 'a', label: 'A', p: [0, 20, 40], target: [0, 0, 0] }, { id: 'b', label: 'B', p: [100, 20, 40], target: [100, 0, 0] }, { id: 'c', label: 'C', p: [200, 20, 40], target: [200, 0, 0] }];
  const input: DirectorInput = { bodies: [body('x', 90, 5)], speaking: new Map(), now: 0, landmarks: L };
  for (let s = 0; s < 10; s++) assert.equal(drawLandmark(input, [], () => s / 10, new Set(), [190, 10])?.id, 'c');
  assert.equal(drawLandmark(input, [], () => 0, new Set(['c']), [190, 10])?.id, 'b', 'shown in the last five minutes: the next nearest');
  assert.equal(drawLandmark(input, [], () => 0, new Set(['a', 'b', 'c']), [190, 10])?.id, 'c', 'all shown: the nearest still');
  // the director: an area view shown is not drawn again within MEMORY (300 s) while another view exists
  const d = new WorldDirector(1, { cast: true }), V: Landmark[] = [{ id: 'world:overview', label: 'Overview', p: [0, 40, 60], target: [0, 0, 0] }, { id: 'area:3,3', label: 'Where 3 Souls are', p: [100, 40, 140], target: [100, 0, 100] }];
  d.remember({ key: 'view:area:3,3', souls: [], t0: 0, t1: 20, scale: null, move: 'flyover', view: 'area:3,3', place: null, tier: null });
  const seen = new Set<string>();
  for (let t = 20; t < 20 + MEMORY - 30; t += .25) { const c = d.choose({ bodies: three, speaking: new Map(), now: t, landmarks: V }); if (c?.kind === 'landmark' && t > 30) seen.add(c.landmark.id); }
  assert.deepEqual([...seen], ['world:overview']);
});

// The director over a scene every 0.25 s, the stories made as the stage makes them.
type Scene = (t: number) => { input: Omit<DirectorInput, 'stories'>; activities: StoryActivity[] };
function film(d: WorldDirector, scene: Scene, from: number, to: number) {
  let before: Story[] | null = null; const out: { t: number; c: DirectorChoice | null }[] = [];
  for (let t = from; t < to; t += .25) { const { input, activities } = scene(t); before = stories({ activities, bodies: input.bodies, speaking: input.speaking, now: t, before }); out.push({ t, c: d.choose({ ...input, stories: before }) }); }
  return out;
}
const L3: Landmark[] = [{ id: 'commons', label: 'Commons', p: [35, 20, 35], target: [8, 1, 0] }, { id: 'market', label: 'Market', p: [83, 12, 42], target: [70, 1, 29] }, { id: 'farm', label: 'Farm', p: [-40, 15, 10], target: [-30, 1, 0] }];

test('#6513 (the owner\'s pick): with a story live, no town view after the opening while Souls act, a walker or not', () => {
  const scene: Scene = t => ({ input: { bodies: [body('a', 70, 30, 'sit'), body('b', 71, 30, 'sit'), body('c', 70, 31, 'sit'), body('w', -30 + (t % 20), 0, 'walk')], speaking: new Map(), now: t, landmarks: L3 },
    activities: [{ id: 'table', started: true, members: [{ body: 'a' }, { body: 'b' }, { body: 'c' }] }] });
  const shot = film(new WorldDirector(5, { cast: true, stories: true }), scene, 0, 400).filter(x => x.t >= 30);
  assert.deepEqual(shot.filter(x => x.c?.kind === 'landmark').map(x => x.t), [], 'no view while the table is on');
});

test('#6511 A4 the quiet world: each view once in the five minutes, run on, walkers in turn between; nobody standing idle while a view exists', () => {
  const scene: Scene = t => ({ input: { bodies: [body('i', -80, -80, 'idle'), body('j', -76, -80, 'idle'), body('w', -30 + (t % 30) * 1.2, 0, 'walk'), body('v', 60, -10 + (t % 30) * 1.2, 'walk')], speaking: new Map(), now: t, landmarks: L3 }, activities: [] });
  const all = film(new WorldDirector(7, { cast: true, stories: true }), scene, 0, 300), shot = all.filter(x => x.t >= 30);
  const starts = all.filter((x, i, a) => x.c?.kind === 'landmark' && a[i - 1]?.c?.key !== x.c.key).map(x => x.c?.kind === 'landmark' ? x.c.landmark.id : '');
  assert.deepEqual([...starts].sort(), ['commons', 'farm', 'market'], 'each view once: ' + starts.join());
  const views = shot.filter(x => x.c?.kind === 'landmark').length / shot.length;
  assert.ok(views > .1 && views <= .6, 'views ' + (100 * views).toFixed(0) + '% of air time (three views, each once)');
  assert.ok(!shot.some(x => x.c?.kind === 'subjects' && x.c.members.some(m => m === 'i' || m === 'j')), 'an idle Soul never chosen');
  assert.ok(shot.some(x => x.c?.kind === 'subjects' && x.c.focus === 'w') && shot.some(x => x.c?.kind === 'subjects' && x.c.focus === 'v'), 'walkers in turn');
});

test('#6513: while Souls act, no view at all after the opening, wides of the planner\'s or not', () => {
  const scene: Scene = t => ({ input: { bodies: [body('a', 70, 30, 'sit'), body('b', 71, 30, 'sit'), body('c', 70, 31, 'sit')], speaking: new Map(), now: t, landmarks: L3 },
    activities: [{ id: 'table', started: true, members: [{ body: 'a' }, { body: 'b' }, { body: 'c' }] }] });
  // a W shot every 40 s (as the planner frames an activity starting), remembered as the rundown closes it
  const d = new WorldDirector(9, { cast: true, stories: true }), wides = [50, 90, 130, 170];
  let before: Story[] | null = null; const views: number[] = [];
  for (let t = 0; t < 300; t += .25) {
    for (const w of wides) if (t === w) d.remember({ key: 'activity:table', souls: ['a', 'b', 'c'], t0: w - 6, t1: w, scale: 'W', move: 'still', view: null, place: null, tier: 1 });
    const { input, activities } = scene(t); before = stories({ activities, bodies: input.bodies, speaking: input.speaking, now: t, before });
    const c = d.choose({ ...input, stories: before }); if (c?.kind === 'landmark' && t >= 30 && !views.includes(c.since)) views.push(c.since);
  }
  assert.deepEqual(views, [], 'views at ' + views.join());
});

test('#11980: a dull view is left after DULL_HOLD s and does not run on', () => {
  const views = L3.slice(0, 2).map((l, k) => k ? l : { ...l, dull: true as const }), scene: Scene = t => ({ input: { bodies: [body('i', -900, -900, 'idle')], speaking: new Map(), now: t, landmarks: views }, activities: [] });
  const all = film(new WorldDirector(3, { cast: true, stories: true }), scene, 0, 300), longest = (id: string) => { let on = 0, most = 0; for (const x of all) { on = x.c?.key === 'landmark:' + id ? on + .25 : 0; most = Math.max(most, on); } return most; };
  const dull = longest(views[0].id), other = longest(views[1].id);
  assert.ok(dull > 0 && dull <= DULL_HOLD + 1, `dull ${dull} s`); assert.ok(other >= LANDMARK_HOLD - 1, `the other ${other} s`);
});

test('#6511 the quiet world with every view shown and nobody walking: a view again, never a Soul standing idle', () => {
  const scene: Scene = t => ({ input: { bodies: [body('i', -80, -80, 'idle'), body('j', -76, -80, 'idle')], speaking: new Map(), now: t, landmarks: L3.slice(0, 2) }, activities: [] });
  // (#7048: near no view, the first choice is one of them; then views only)
  const first = film(new WorldDirector(3, { cast: true, stories: true }), scene, 0, 300), lead = first.findIndex(x => x.c?.kind === 'landmark');
  assert.ok(lead > 0 && first.slice(0, lead).every(x => x.c?.kind === 'subjects' && x.c.key === first[0].c?.key), 'a Soul first: ' + first[0].c?.key);
  const all = first.slice(lead);
  assert.ok(all.every(x => x.c?.kind === 'landmark'), 'views only: ' + [...new Set(all.map(x => x.c?.key))].join());
  const starts = all.filter((x, i, a) => a[i - 1]?.c?.key !== x.c?.key).map(x => x.c?.key);
  assert.ok(starts.length >= 3 && new Set(starts).size === 2, 'both views, each again: ' + starts.join());
});

test('#6511 A4: two Souls apart in a world with nothing named: the world orbit and a view of each of its largest built places', () => {
  const house = (x: number, z: number) => Array.from({ length: 5 }, (_, i) => ({ p: [x + i * 2, 0, z + (i % 2) * 3], top: 4 }));
  const things = [...house(0, 0), ...house(90, 40), ...house(-120, 80), ...house(200, -150), { p: [400, 0, 400], top: 1 }];
  const v = viewsFor({ ...hamlet, bodies: [body('a', 0, 0), body('b', 90, 40)], things });
  assert.equal(v[0].id, 'world:overview');
  assert.deepEqual(v.slice(1).map(x => x.id).sort(), ['built:-10,6', 'built:0,0', 'built:17,-13'], 'then the three largest places (of four alike, three; a lone shed is none)');
  assert.deepEqual(viewsFor({ ...hamlet, bodies: [], things: [...house(0, 0), ...house(24, 0)] }).slice(1).map(x => x.id).sort(), ['built:0,0', 'built:2,0'], 'two houses 24 m apart are two places');
  for (const x of v.slice(1)) { const d = Math.hypot(x.p[0] - x.target[0], x.p[2] - x.target[2]); assert.ok(d >= 10 && d <= 70 && x.p[1] > x.target[1] + 2, x.id); }
  assert.equal(viewsFor({ ...hamlet, named: [{ id: 'god:a', label: 'Cottage', p: [0, 10, 30], target: [0, 0, 0] }], bodies: [], things }).length, 1, 'with something named: the named views alone');
});

test('#6511 built places from the space map: 8 m blocks of hard cover standing 1.5 m or more; soft cover and low things are none', async () => {
  const { builtFromMap } = await import('../src/camera/broadcast-views.ts');
  const tile = (tx: number, tz: number, fill: (i: number, j: number) => [number, number, number] | null) => {
    const n = 64 * 64, t = { tx, tz, base: 0, ground: new Int16Array(n), bottom: new Int16Array(n).fill(1), top: new Int16Array(n), flags: new Uint8Array(n) };
    for (let j = 0; j < 64; j++) for (let i = 0; i < 64; i++) { const f = fill(i, j); if (f) { const c = j * 64 + i; t.bottom[c] = 0; t.top[c] = f[0]; t.flags[c] = f[1]; t.ground[c] = f[2]; } }
    return t;
  };
  // a 4 m × 4 m house (8 × 8 cells, 3 m) in the first block; a tree canopy (soft) and a low wall elsewhere
  const things = builtFromMap([tile(1, 0, (i, j) => i < 8 && j < 8 ? [300, 0, 0] : i >= 16 && i < 24 && j < 8 ? [500, 2, 0] : i >= 32 && j < 2 ? [80, 0, 0] : null)]);
  assert.deepEqual(things, [{ p: [36, 0, 4], top: 3 }]);
});

test('#6513: with a story live and nobody else to turn to, the floor\'s turn away is never a view', () => {
  const scene: Scene = t => ({ input: { bodies: [body('a', 70, 30, 'sit'), body('b', 71, 30, 'sit'), body('c', 70, 31, 'sit')], speaking: new Map(), now: t, landmarks: L3 },
    activities: [{ id: 'table', started: true, members: [{ body: 'a' }, { body: 'b' }, { body: 'c' }] }] });
  const shot = film(new WorldDirector(9, { cast: true, stories: true }), scene, 0, 400);
  assert.deepEqual(shot.filter(x => x.t >= 30 && x.c?.kind === 'landmark').map(x => x.t), []);
  assert.ok(shot.filter(x => x.t >= 30).every(x => x.c?.kind === 'subjects'), 'the Souls, throughout');
});

test('#12020: a view of where Souls are stands as near as most of them allow, and one who is off alone does not send it away', () => {
  const area = (bodies: ReturnType<typeof body>[]) => viewsFor({ ...hamlet, bodies }).filter(v => v.kind === 'area');
  const tall = (v: FoundView, b: { p: number[] }) => { const d = Math.hypot(v.p[0] - b.p[0], v.p[1] - b.p[1], v.p[2] - b.p[2]); return 1.75 / (2 * Math.tan(22.5 * DEG) * d); };
  const inPicture = (v: FoundView, b: { p: number[] }) => { const f = [0, 1, 2].map(i => v.target[i] - v.p[i]), d = [0, 1, 2].map(i => b.p[i] - v.p[i]), l = Math.hypot(...f), flat = Math.hypot(f[0], f[2]);
    const z = d.reduce((a, x, i) => a + x * f[i], 0) / l, across = (-f[2] * d[0] + f[0] * d[2]) / flat, k = Math.tan(22.5 * DEG); return z > 0 && Math.abs(across) < z * k * 16 / 9 && Math.sqrt(Math.max(0, d.reduce((a, x) => a + x * x, 0) - z * z - across * across)) < z * k; };
  // six at work within a few metres, a seventh twenty-eight metres off
  const six = [0, 1, 2, 3, 4, 5].map(i => body('w' + i, 100 + 3 * (i % 3), 100 + 4 * Math.floor(i / 3))), seventh = body('off', 128, 100), [v, ...more] = area([...six, seventh]);
  assert.equal(more.length, 0); assert.equal(v.id, 'area:3,3'); assert.equal(v.label, 'Where 7 Souls are');
  for (const b of six) { assert.ok(tall(v, b) > .05, `${b.id} can be told: ${(100 * tall(v, b)).toFixed(1)} % of the picture`); assert.ok(inPicture(v, b), b.id + ' is in the picture'); }
  // the wider they stand, the higher; and all it is about are in the picture
  let last = 0;
  for (const w of [4, 12, 20, 28]) { const bodies = [body('a', 100, 100), body('b', 100 + w, 100), body('c', 100 + w / 2, 100 + w)], [q] = area(bodies), h = q.p[1] - q.target[1]; assert.ok(h >= last, `${w} m apart: ${h} m up after ${last}`); last = h; for (const b of bodies) assert.ok(inPicture(q, b), `${w} m apart: ${b.id} is in the picture`); }
  assert.ok(last > AERIAL_LOW + 10, 'far apart is still seen from high up: ' + last);
  // no move ends close to the middle, where somebody may stand or nobody: a ring of eight, by night too
  const ring = Array.from({ length: 8 }, (_, i) => body('r' + i, 114 + 12 * Math.cos(i * 45 * DEG), 114 + 12 * Math.sin(i * 45 * DEG))), [of] = area(ring);
  for (let seed = 1; seed <= 60; seed++) { const tour = new WorldTour([of], seed), daylight = seed % 2 ? .8 : .1; tour.pose(0, { daylight }); assert.notEqual(tour.current!.type, 'detail', `seed ${seed}`); }
  // four hundred Souls: the tight ones among them
  const many = Array.from({ length: 400 }, (_, i) => body('m' + i, i < 280 ? 100 + i % 17 : 100 + (i * 7) % 90, i < 280 ? 100 + i % 13 : 100 + (i * 11) % 90)), all = clusters(many)[0]; most(all, many);
  assert.ok(most(all, many).r < 12, 'the 280 who are together: ' + most(all, many).r);
  // (nobody left out of so few)
  const c = clusters(three)[0]; assert.deepEqual(most(c, three), c);
});

test('#12020: small bodies close together are looked at from lower down, people as before', () => {
  const up = (bodies: { p: number[]; tall?: number }[]) => { const v = viewsFor({ ...hamlet, bodies }).find(v => v.kind === 'area')!; return v.p[1] - v.target[1]; };
  const heads = three.map(b => ({ ...b, tall: .7 })), wide = [[100, 100], [128, 100], [114, 128]].map(([x, z]) => ({ p: [x, 0, z], tall: .7 }));
  assert.equal(up(three), AERIAL_LOW); assert.ok(up(heads) < 8 && up(heads) > 3, `${up(heads)} m`);
  assert.equal(up([...heads.slice(1), three[0]]), AERIAL_LOW, 'a person among them: as for people');
  assert.ok(up(wide) > up(heads) + 8, 'far apart: higher, as their places ask');
  // (a head of .7 m is made out from there, .04 of the picture)
  assert.ok(.7 / (2 * Math.tan(22.5 * DEG) * Math.hypot(up(heads), up(heads) / Math.tan(25 * DEG))) > .04);
});

test('#12060: a group of small bodies who float apart is looked at from near and low, the few closest together', () => {
  const area = (bodies: { p: number[]; tall?: number }[]) => viewsFor({ ...hamlet, bodies }).find(v => v.kind === 'area')!, small = (at: number[][]) => at.map(([x, z]) => ({ p: [x, 0, z], tall: .7 }));
  // how much of the picture's height a head has on the view, and whether all of it is in the picture (16:9), at the start of every move the tour makes of it
  const seen = (v: FoundView, b: { p: number[] }, eye: readonly number[] = v.p, at: readonly number[] = v.target) => { const to = liftHorizon(eye, at), f = [0, 1, 2].map(i => to[i] - eye[i]), l = Math.hypot(...f), d = [0, 1, 2].map(i => b.p[i] + (i === 1 ? 1.45 : 0) - eye[i]);
    const z = (d[0] * f[0] + d[1] * f[1] + d[2] * f[2]) / l, flat = Math.hypot(f[0], f[2]), x = (d[0] * f[2] - d[2] * f[0]) / flat, y = d[1] * flat / l - (d[0] * f[0] + d[2] * f[2]) / flat * f[1] / l, k = Math.tan(22.5 * DEG) * z; return { size: .35 / k, in: z > 0 && Math.abs(y) + .35 < k * .95 && Math.abs(x) + .35 < k * 16 / 9 * .95 }; };
  // six who float 7 m and more apart, three of them near each other: those three, each .06 of the picture and more; today's view of the six had .03
  const six = small([[100, 100], [103, 104], [106, 99], [118, 112], [92, 118], [121, 95]]), v = area(six);
  for (const b of six.slice(0, 3)) { const q = seen(v, b); assert.ok(q.in, 'in the picture'); assert.ok(q.size > .06, `${(100 * q.size).toFixed(1)} % of the picture`); }
  assert.ok(Math.atan2(v.p[1] - 1.45, Math.hypot(v.p[0] - 103, v.p[2] - 101)) / DEG < 30, 'their faces, not their crowns');
  // at the start and through every move the tour makes of it (a push goes so near in its second half that of three far apart the nearest leaves the picture; farther apart than 12 m the view itself)
  for (const w of [1, 4, 8, 12, 20, 28]) { const bodies = small([[100, 100], [100 + w, 100], [100 + w / 2, 100 + w]]), q = area(bodies), out: string[] = [];
    for (const b of bodies) assert.ok(seen(q, b).in, `${w} m apart: in the picture`);
    if (w <= 12) for (let seed = 1; seed <= 40; seed++) { const tour = new WorldTour([q], seed); tour.pose(0, { daylight: .8 }); const m = tour.current!; for (const k of w > 8 && m.type === 'push' ? [0, .5] : [0, .5, 1]) { const at = m.at(k); for (const [i, b] of bodies.entries()) if (!seen(q, b, at.position, at.target).in) out.push(`${m.type} ${k} head ${i}`); } }
    assert.deepEqual([...new Set(out)], [], `${w} m apart`); }
  // they float on: the view goes along before they are out of it; one of people, from high up, stays for 15 m as before
  const on = (v: FoundView, m: number) => viewLeft(v.target, { p: [v.p[0] + m, v.p[1], v.p[2]], target: [v.target[0] + m, v.target[1], v.target[2]] });
  assert.ok(on(v, 6) && !on(v, 1), 'small ones 6 m on'); assert.ok(!on(area(three), 14) && on(area(three), 16), 'people');
});
