// Whom Broadcast takes for riding, for swimming and for a Soul: never by how high a body stands. People live on hills, on
// upper floors and in basins; and a world may hold a body that is nobody's, a thing in the shape of a person.
import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';
import { WorldBroadcast, directed, inDeepWater, type WaterAt } from '../src/WorldBroadcast.ts';
import { WorldDirector, candidates, type DirectorBody, type DirectorInput, type Landmark } from '../src/WorldDirector.ts';
import type { Entity } from '../../../mars/viewer/engine/world/types.ts';
import type { SampledEntity } from '../../../mars/viewer/engine/take/replay.ts';
import { fakeStage, loaded } from './broadcast-stage-fake.ts';
import { inFront } from '../src/camera/planner/shots.ts';

// #11223: the page's clock is the film's second, and each film is a new page. By the machine's clock a page counts as arrived once the
// test's process is 20 s old: on a slow machine that fell into the middle of a test here, and the views before and after differ.
let film = 0; const machine = performance.now;
beforeEach(() => { film = 0; performance.now = () => film * 1000; }); afterEach(() => { performance.now = machine; });

type P = [number, number, number];
/** Three worlds as they stood one day: their named views (the first few), where their Souls were, and the bodies that are nobody's. */
const PLACES: Record<string, { views: { id: string; label: string; p: P; target: P }[]; souls: P[]; empty: P[] }> = {
  // six Souls in one hall; a body 575 m away on a hillside, 4.8 m up
  'a hall and a hill': {
    views: [{ id: 'mast', label: 'Mast', p: [226, 8.3, -9.7], target: [228, .1, -22] }, { id: 'habitat', label: 'Habitat', p: [171.9, 4.8, -38.6], target: [181.9, -1.8, -45.6] }],
    souls: [[-20.4, 0, -49.4], [-19.5, 0, -52.4], [-12.3, 0, -51.8], [-16.9, 0, -50.7], [-23.2, 0, -52.3], [-7.6, 0, -53.4]],
    empty: [[249.2, 4.8, 458.7]],
  },
  // five Souls about a town; 22 bodies in its houses and streets, one of them on an upper floor
  'a town': {
    views: [{ id: 'lake', label: 'West lake', p: [-122.9, 28.6, -63.4], target: [-148, -2, 2] }, { id: 'canal', label: 'Canal', p: [106.9, 28.6, 72.6], target: [136.5, -.7, 9.2] }, { id: 'pond', label: 'Commons shore pond', p: [-111.3, 28.6, -52], target: [-64.5, -2, 0] }, { id: 'classroom', label: 'Classroom', p: [27.5, 28.6, -77], target: [42, 1.2, -8.5] }],
    souls: [[1.6, 0, -64.7], [46.3, .2, -92], [-48.2, 0, -51.1], [-21.2, 0, -32], [-20.6, 0, 53.7]],
    empty: [[105.5, 0, -55], [99.7, 0, -67.3], [65.2, 0, -67.8], [97.5, 3.3, -6.4], [-228.2, 0, -61.1], [71.8, 0, 43.4], [94, 3.3, -6.4], [-16.5, 3.8, -125.9], [102.3, 0, -7.4], [144.3, 0, -21], [91.5, 0, -76.3],
      [168.5, 9.3, 124.1], [117.2, 0, -37.4], [141.3, 0, 13], [-168, 0, -76.6], [103.3, 0, -47.4], [143, 0, 147.6], [108.2, 0, -45], [30.4, 3.3, -141.8], [21, 0, -101.6], [85.5, 0, -49.1], [98.9, 0, -76.9]],
  },
  // twelve Souls far apart, no named view; five bodies among them
  'a wide plain': {
    views: [],
    souls: [[288.4, 0, -38.9], [-50.4, 0, -83.5], [22.3, 0, 86.1], [-142, 0, 49.2], [11.9, 0, -110.6], [-129, 0, -121.6], [-82.3, 0, 17.5], [-22.4, 0, -171.1], [-80.4, 0, -31.2], [-30.7, 0, 92.1], [-100.6, 0, 140.8], [-72.7, 0, 133.8]],
    empty: [[-237.2, 0, -184.8], [-81.3, 0, 5.2], [32.6, 0, -72.2], [75.9, 0, 38.9], [64.6, 0, 58.1]],
  },
};
const scene = { bounds: [-500, -500, 500, 500] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] };
const at = (p: P, activity = 'idle'): SampledEntity => ({ p, yaw: 0, pitch: 0, roll: 0, activity, state: {} });
const cast = (souls: P[], empty: P[]) => ({
  frame: Object.fromEntries([...souls.map((p, i) => [`soul${i}`, at(p)]), ...empty.map((p, i) => [`empty${i}`, at(p)])]) as Record<string, SampledEntity>,
  records: Object.fromEntries([...souls.map((_, i) => [`soul${i}`, { kind: 'human', human: { activity: 'idle', level: 0 } }]), ...empty.map((_, i) => [`empty${i}`, { kind: 'human', human: { activity: 'idle', level: 0, empty: true } }])]) as unknown as Record<string, Entity>,
});
/** What Broadcast chooses over `seconds`, each choice once as it begins. */
async function shown(souls: P[], empty: P[], views: (t: number) => typeof PLACES[string]['views'], daylight: number, seed: number, seconds = 40) {
  const c = new WorldBroadcast(fakeStage(), seed), { frame, records } = cast(souls, empty), seen: string[] = []; let t = 0, poses = 0;
  c.hints = () => ({ soulEntity: () => null, eden: false, daylight, views: views(t) }); await loaded();
  (c as unknown as { watchEmpty(): void }).watchEmpty = () => {}; // (its frame time is a real page's)
  for (; t < seconds; t += .25) { film = t;
    const shot = c.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, .25); if (shot?.pose) poses++;
    const k = (c as unknown as { choice: { kind: string; key: string; focus?: string; members?: string[] } | null }).choice;
    const key = !k ? shot ? 'view' : 'none' : k.kind === 'subjects' ? [k.focus, ...k.members!].join() : 'view'; if (seen.at(-1) !== key) seen.push(key);
  }
  return { seen, poses };
}

for (const [name, w] of Object.entries(PLACES)) test(`${name}: Broadcast opens on its Souls or on a view with them, never on a body that is nobody's`, async () => {
  for (const daylight of [.8, 0]) for (const late of [0, 1]) for (let seed = 1; seed <= 25; seed++) {
    const { seen, poses } = await shown(w.souls, w.empty, (t) => t < late ? [] : w.views, daylight, seed), say = `daylight ${daylight}, views ${late} s late, seed ${seed}: ${seen.join(' | ')}`;
    assert.ok(poses > 0, say); assert.ok(!seen.some((k) => k.includes('empty')), say);
    if (daylight) assert.match(seen[0], /^soul/, say); else assert.ok(seen.every((k) => k === 'view' || k.startsWith('soul')), say);
  }
});

test('a world with bodies and no Soul shows a view: a named one, else the world itself', async () => {
  const { views, empty } = PLACES['a town'];
  for (let seed = 1; seed <= 10; seed++) assert.deepEqual((await shown([], empty, () => views, .8, seed)).seen, ['view']);
  const bare = await shown([], empty, () => [], .8, 1); assert.deepEqual(bare.seen, ['view']); assert.ok(bare.poses > 0);
});

const body = (id: string, x: number, y: number, activity = 'idle', more: Partial<DirectorBody> = {}): DirectorBody => ({ id, p: [x, y, 0], activity, ...more });
const one = (b: DirectorBody) => { const [c] = candidates({ bodies: [b], speaking: new Map(), now: 0, landmarks: [] }); return [c.label, c.score]; };
test('a Soul counts for the same on a hill, on a roof, in a basin and on level ground', () => {
  for (const activity of ['idle', 'walk', 'read', 'sit', 'sleep']) for (const y of [-40, -2.2, 4.8, 9.3, 120]) assert.deepEqual(one(body('a', 0, y, activity)), one(body('a', 0, 0, activity)), `${activity} at ${y} m`);
  assert.deepEqual(one(body('a', 0, 0, 'ride')), ['riding', 8]); assert.equal(one(body('a', 0, 30, 'idle', { riding: true }))[0], 'riding'); assert.equal(one(body('a', 0, 0, 'swim'))[0], 'swimming');
  assert.deepEqual(one(body('a', 0, 3, 'dance', { inWater: true })), one(body('a', 0, 0, 'swim')), 'in a lake up in the hills');
  // who works on level ground, or in a basin, is shown before who only stands on a hill
  const L: Landmark[] = [{ id: 'v', label: 'V', p: [35, 20, 35], target: [8, 1, 0] }, { id: 'w', label: 'W', p: [83, 12, 42], target: [70, 1, 29] }];
  for (const y of [0, -2.2]) for (let seed = 1; seed <= 20; seed++) {
    const d = new WorldDirector(seed, { cast: true }), input = (now: number): DirectorInput => ({ bodies: [body('hill', 300, 6), body('works', -200, y, 'paint')], speaking: new Map(), now, landmarks: L, daylight: .8 }), air: Record<string, number> = {};
    for (let t = 0; t < 120; t += .25) { const c = d.choose(input(t)); const k = c?.kind === 'subjects' ? c.focus : 'view'; air[k] = (air[k] ?? 0) + 1; }
    assert.ok(air.works > 0 && !air.hill, `seed ${seed}: ${JSON.stringify(air)}`);
  }
});

test('in deep water is told by the water over the ground there; where the page cannot say, nobody is', () => {
  const lake: WaterAt = (x) => x < 0 ? null : x < 10 ? { level: 12, ground: 11.8 } : { level: 12, ground: 9 };
  assert.equal(inDeepWater([20, 12, 0], 'idle', lake), true, 'afloat'); assert.equal(inDeepWater([20, 10, 0], 'walk', lake), true, 'under its face');
  assert.equal(inDeepWater([5, 11.8, 0], 'walk', lake), false, 'wading'); assert.equal(inDeepWater([-5, -30, 0], 'idle', lake), false, 'a dry basin');
  assert.equal(inDeepWater([20, 12.4, 0], 'walk', lake), false, 'on a pier over it'); assert.equal(inDeepWater([20, 11.9, 0], 'sit', lake), false, 'in a boat');
  assert.equal(inDeepWater([20, 12, 0], 'idle', undefined), false); assert.equal(inDeepWater([20, 12, 0], 'idle', () => null), false);
});

test('who sits in a boat is no swimmer, whatever it does there; a swimmer stays one', () => {
  const lake: WaterAt = () => ({ level: 12, ground: 9 }), of = (activity: string, base?: string) => directed('a', { ...at([20, 11.7, 0], activity), state: base ? { baseActivity: base } : {} }, { kind: 'human', human: {} } as unknown as Entity, [], lake);
  for (const a of ['read', 'eat', 'wave', 'row', 'idle']) { assert.equal(of(a, 'sit').inWater, false, a); assert.equal(of(a).inWater, true, `${a}, with no seat`); }
  assert.deepEqual(one(of('read', 'sit')), ['busy', 6]); for (const base of [undefined, 'sit']) for (const a of ['swim', 'tread']) assert.equal(of(a, base).inWater, true, `${a} ${base}`);
});

test('a body that is nobody\'s beside a Soul is no company of it: the planner films neither a scene with it nor it alone, whichever director chooses', async () => {
  // the real stage (camera/broadcast-page.ts), whose finder makes a group of bodies that stand together
  const g = globalThis as unknown as { Worker?: unknown; location?: unknown; window?: unknown }, was = g.location; g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} }; g.window ??= globalThis;
  const url = (search: string) => { g.location = { search, pathname: '/w/test/', href: `http://127.0.0.1/w/test/${search}` }; };
  try {
    url(''); const page = await import('../src/camera/broadcast-page.ts');
    for (const search of ['', '?director=stories']) for (const beside of ['a Soul', 'nobody\'s']) {
      url(search);
      const frame = { v2_b_1: at([0, 0, 0], 'paint'), v2_b_2: at([60, 0, 0], 'read'), v2_b_3: at([2.2, 0, 0]), v2_b_4: at([0, 0, 2.2]) } as Record<string, SampledEntity>;
      const records = Object.fromEntries(Object.keys(frame).map((id) => [id, { kind: 'human', human: { activity: 'idle', level: 0, ...(beside !== 'a Soul' && /[34]$/.test(id) ? { empty: true } : {}) } }])) as unknown as Record<string, Entity>;
      class Stage extends page.BroadcastStage { constructor(seed: number) { super(seed); for (const id in frame) this.follow.world.nodeOf.set(id, `b.${id.slice(5)}`); } }
      const c = new WorldBroadcast({ load: async () => ({ ...page, BroadcastStage: Stage }) as never, retryMs: 0 }, 1), filmed = new Set<string>();
      c.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views: [] }); await loaded(); await loaded();
      (c as unknown as { watchEmpty(): void }).watchEmpty = () => {};
      for (let t = 0; t < 90; t += .1) { film = t; c.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, .1); for (const id of (c as unknown as { framing: { souls: string[] } | null }).framing?.souls ?? []) filmed.add(id); }
      const say = `${beside} beside, ${search || 'the director as it is'}: ${[...filmed].join()}`;
      assert.ok(filmed.has('v2_b_1'), say); assert.equal(filmed.has('v2_b_3') || filmed.has('v2_b_4'), beside === 'a Soul', say);
    }
  } finally { g.location = was; }
});

test('a body that is nobody\'s is kept from in front of a Soul, and is never named, framed as a partner or followed', async () => {
  const g = globalThis as unknown as { Worker?: unknown; location?: unknown; window?: unknown }, was = g.location; g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} }; g.window ??= globalThis;
  g.location = { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
  try {
    const page = await import('../src/camera/broadcast-page.ts'), share: Record<string, number> = {};
    // a Soul paints; the body stands 1 m from it, at eight places round it, one run each. The control: a planner not told of it
    for (const told of [true, false]) {
      let frames = 0, front = 0;
      for (let k = 0; k < 8; k++) {
        const body: P = [Math.cos(k * Math.PI / 4), 0, Math.sin(k * Math.PI / 4)], frame = { v2_b_1: at([0, 0, 0], 'paint'), v2_b_3: at(body) } as Record<string, SampledEntity>;
        const records = { v2_b_1: { kind: 'human', human: {} }, v2_b_3: { kind: 'human', human: { empty: true } } } as unknown as Record<string, Entity>;
        class Stage extends page.BroadcastStage {
          constructor(seed: number) { super(seed); for (const id in frame) this.follow.world.nodeOf.set(id, `b.${id.slice(5)}`);
            const subject = this.follow.subject.bind(this.follow);
            this.follow.subject = (f) => { const s = subject(told ? f : { ...f, nearby: undefined }); assert.deepEqual([...s!.members, ...s!.company ?? []].map((m) => m.id), ['v2_b_1']); return s; }; }
        }
        const c = new WorldBroadcast({ load: async () => ({ ...page, BroadcastStage: Stage }) as never, retryMs: 0 }, 1);
        c.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views: [] }); await loaded(); await loaded();
        (c as unknown as { watchEmpty(): void }).watchEmpty = () => {};
        for (let t = 0; t < 40; t += 1 / 20) { film = t;
          const shot = c.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, 1 / 20), f = (c as unknown as { framing: { path: string; souls: string[] } | null }).framing;
          if (!shot?.pose || f?.path !== 'planner') continue;
          const [x, y, z] = shot.pose.position; frames++; if (inFront({ others: body }, x, y, z, 0, .87, 0) || inFront({ others: body }, x, y, z, 0, 1.55, 0)) front++;
          assert.deepEqual(f.souls, ['v2_b_1']);
        }
      }
      assert.ok(frames > 1000, `${frames} frames`); share[told ? 'told' : 'not told'] = front / frames;
    }
    assert.ok(share.told < .03 && share['not told'] > .05, JSON.stringify(share));
  } finally { g.location = was; }
});

/** Ten minutes of a night in which nobody does anything: each choice, whom it is of (null: a view), and its seconds on screen. */
async function idleNight(souls: P[], empty: P[], views: typeof PLACES[string]['views'], seed: number, search = '') {
  const g = globalThis as unknown as { location?: unknown }, was = g.location; g.location = { search, pathname: '/w/test/', href: `http://127.0.0.1/w/test/${search}` };
  try {
    const c = new WorldBroadcast(fakeStage(), seed), { frame, records } = cast(souls, empty), out: { key: string; of: string | null; s: number }[] = [];
    c.hints = () => ({ soulEntity: () => null, eden: false, daylight: 0, views }); await loaded(); (c as unknown as { watchEmpty(): void }).watchEmpty = () => {};
    for (let t = 0; t < 600; t += .25) { film = t;
      const shot = c.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, .25), k = (c as unknown as { choice: { kind: string; key: string; focus?: string } | null }).choice;
      const key = k?.key ?? shot?.shot ?? 'nothing'; if (out.at(-1)?.key !== key) out.push({ key, of: k?.kind === 'subjects' ? k.focus! : null, s: 0 }); out.at(-1)!.s += .25;
    }
    return out;
  } finally { g.location = was; }
}
for (const search of ['', '?director=stories']) test(`a night with everybody idle${search}: views and Souls take turns, and no view follows itself`, async () => {
  for (const [name, w] of Object.entries(PLACES)) for (let seed = 1; seed <= 5; seed++) {
    const seen = await idleNight(w.souls, w.empty, w.views, seed, search), of = seen.flatMap((x) => x.of ?? []), say = `${name}, seed ${seed}: ${seen.map((x) => `${x.of ?? x.key} ${x.s}`).join(' | ')}`;
    assert.ok(seen.every((x) => x.s <= 24), say); assert.ok(new Set(of).size >= 3, say); assert.ok(of.every((x, i) => x !== of[i - 1]), say); assert.ok(!of.some((x) => x.startsWith('empty')), say);
  }
  // three who stand together, each in the others' shot: each has a turn of its own
  const close = (await idleNight([[0, 0, 0], [2, 0, 0], [1, 0, 2]], [], [], 1, search)).flatMap((x) => x.of ?? []);
  assert.equal(new Set(close).size, 3, close.join()); assert.ok(close.every((x, i) => x !== close[i - 1]), close.join());
  // one alone: it and the views in turn
  const { views, empty } = PLACES['a town'], alone = await idleNight([[-100, 0, 0]], empty, views, 1, search), say = alone.map((x) => `${x.of ?? x.key} ${x.s}`).join(' | ');
  assert.ok(alone.length > 20 && alone.every((x, i) => x.s <= 24 && (x.of === null || (x.of === 'soul0' && alone[i - 1]?.of !== 'soul0'))), say); assert.ok(alone.some((x) => x.of), say);
});

test('a night with nobody there: views only, and they change', async () => {
  const { views, empty } = PLACES['a town'], c = new WorldBroadcast(fakeStage(), 1), { frame, records } = cast([], empty), targets = new Set<string>();
  c.hints = () => ({ soulEntity: () => null, eden: false, daylight: 0, views }); await loaded();
  for (let t = 0; t < 600; t += .25) { film = t; const shot = c.sample(frame, records, scene, 100 + t * 20, .05, 16 / 9, t, .25); assert.equal((c as unknown as { choice: unknown }).choice, null); if (shot?.pose) targets.add(shot.pose.target.map((v) => Math.round(v / 20)).join()); }
  assert.ok(targets.size > 1, [...targets].join(' | '));
});

test('an idle Soul\'s turn is for a world with nobody doing anything: by night, and by day with one view (#11185); not beside one who acts or walks, and never a swimmer', () => {
  const L: Landmark[] = [{ id: 'v', label: 'V', p: [35, 20, 35], target: [0, 1, 0] }];
  const turns = (bodies: DirectorBody[], daylight: number, walk = 0, views = L) => { const d = new WorldDirector(1, { cast: true }), of: string[] = [];
    for (let t = 0; t < 180; t += .25) { const c = d.choose({ bodies: bodies.map((b) => b.activity === 'walk' ? { ...b, p: [b.p[0] + t * walk, 0, 0] } : b), speaking: new Map(), now: t, landmarks: views, daylight }), k = c?.kind === 'subjects' ? c.focus : 'view'; if (of.at(-1) !== k) of.push(k); } return of; };
  const idle = [body('a', 5, 0), body('b', 15, 0)];
  for (const daylight of [0, .8]) {
    assert.deepEqual(turns(idle, daylight).slice(0, 5), ['view', 'a', 'view', 'b', 'view']);
    assert.ok(!turns([...idle, body('c', -20, 0, 'paint')], daylight).some((k) => k === 'a' || k === 'b'), 'one paints');
    assert.ok(!turns([...idle, body('c', -20, 0, 'walk')], daylight, 1).some((k) => k === 'a' || k === 'b'), 'one walks');
    assert.deepEqual(turns([body('s', 5, 0, 'idle', { inWater: true })], daylight), ['view']);
  }
  assert.ok(!turns(idle, .8, 0, [...L, { id: 'w', label: 'W', p: [0, 20, 40], target: [10, 1, 0] }]).includes('b'), 'by day with two views: the views in turn, as before');
});

test('#11185: a small world with one view, by day: the Soul who stands or sits there alone has every other shot, two together in turn', () => {
  const L: Landmark[] = [{ id: 'world:overview', label: 'The world', p: [14, 9, 14], target: [0, 1, 0] }];
  for (const [name, bodies] of [['one idle', [body('a', 0, 0)]], ['one sitting', [body('a', 0, 0, 'sit')]], ['two idle together', [body('a', 0, 0), body('b', 1.5, 0)]]] as const) for (let seed = 1; seed <= 5; seed++) {
    const d = new WorldDirector(seed, { cast: true }), seen = new Set<string>(); let first = NaN, on = 0, without = 0, longest = 0;
    for (let t = 0; t < 600; t += .25) { const c = d.choose({ bodies: [...bodies], speaking: new Map(), now: t, landmarks: L, daylight: .8 }), soul = c?.kind === 'subjects';
      if (soul) { first = Number.isNaN(first) ? t : first; on += .25; without = 0; c.members.forEach((m) => seen.add(m)); } else longest = Math.max(longest, without += .25); }
    assert.ok(first <= 45 && on / 600 >= .4 && longest <= 45 && seen.size === bodies.length, `${name}, seed ${seed}: first at ${first} s, ${(on / 6).toFixed(0)} % of ten minutes, ${longest} s without, ${[...seen]}`);
  }
});

/** Two idle Souls and one view by day; `who` walks from `from` on for `long` seconds. Each shot: when it begins, and whom it is of. */
const walking = (who: 'a' | 'b', from: number, seed = 1, long = 60) => {
  const L: Landmark[] = [{ id: 'world:overview', label: 'The world', p: [14, 9, 14], target: [0, 1, 0] }], d = new WorldDirector(seed, { cast: true }), out: [number, string][] = [];
  for (let t = 0; t < 120; t += .25) { const gone = 1.3 * Math.max(0, Math.min(t - from, long)), at = (id: string, z: number) => body(id, id === who ? gone : 0, z, id === who && t >= from && t < from + long ? 'walk' : 'idle');
    const c = d.choose({ bodies: [at('a', 0), at('b', 9)], speaking: new Map(), now: t, landmarks: L, daylight: .8 }), k = c?.kind === 'subjects' ? c.focus : 'view'; if (out.at(-1)?.[1] !== k) out.push([t, k]); }
  return out;
};

test('#11185: by day another Soul who begins to walk during an idle Soul\'s turn is filmed: early in the turn as soon as a cut may come, later after one view at most', () => {
  for (let from = 14.25; from < 28; from += .25) { const seen = walking('b', from), i = seen.findIndex(([, k]) => k === 'b'), at = seen[i]?.[0] ?? Infinity, say = `walks at ${from}: ${seen.slice(0, 5).join(' | ')}`;
    assert.deepEqual(seen[1], [14, 'a'], say); assert.ok(at <= (from < 22 - .5 ? Math.max(20, from) + .5 : from + 14.25), say); assert.ok(seen[i + 1][0] - at >= 18, say); }
});

test('#11185: by day the idle Soul who begins to walk during its own turn stays on screen', () => {
  for (let from = 14.25; from < 28; from += .25) { const seen = walking('a', from), say = `walks at ${from}: ${seen.slice(0, 5).join(' | ')}`;
    assert.deepEqual(seen[1], [14, 'a'], say); assert.ok(seen[2][0] - from >= 18, say); }
});

for (const daylight of [0, .8]) for (const stories of [false, true]) test(`an idle Soul's turn ${daylight ? 'by day' : 'at night'}${stories ? ', ?director=stories' : ''}: short while it stands idle, its whole beginning once it begins something, and a line heard at once`, () => {
  const L: Landmark[] = [{ id: 'v', label: 'V', p: [35, 20, 35], target: [0, 1, 0] }];
  /** Each shot: when it begins, and whom it is of (a line that is spoken: 'line'). */
  const film = (act: (t: number) => string[], line: [number, number] | null = null, end = 120) => { const d = new WorldDirector(1, { cast: true, stories }), out: [number, string][] = [];
    for (let t = 0; t < end; t += .25) {
      const c = d.choose({ bodies: act(t).map((a, i) => body(`s${i}`, 3 + i * 12, 0, a)), speaking: new Map(line && t >= line[0] && t < line[1] ? [['s1', { thread: 'talk', at: t }]] : []), now: t, landmarks: L, daylight, ...(stories ? { stories: [] } : {}) });
      const k = !c ? 'nothing' : c.kind !== 'subjects' ? 'view' : c.key.startsWith('conversation:') ? `line ${c.focus}` : c.focus; if (out.at(-1)?.[1] !== k) out.push([t, k]);
    } return out; };
  const paints = (from: number, to: number) => (t: number) => [t >= from && t < to ? 'paint' : 'idle', 'idle'];
  assert.deepEqual(film(() => ['idle', 'idle']).slice(0, 6), [[0, 'view'], [14, 's0'], [28, 'view'], [42, 's1'], [56, 'view'], [70, 's0']]);
  // the one filmed since 14 s begins to paint, early or late in its turn: it is on screen for at least a full hold from there
  for (const from of [16, 22, 27]) { const seen = film(paints(from, 60)), [at, k] = seen[2]; assert.deepEqual(seen[1], [14, 's0']); assert.ok(at >= from + 24 && at <= from + 28, `paints at ${from}, left at ${at} for ${k}`); }
  // it begins just after its turn, during a view: back as soon as a cut may come. During another's turn: that ends early
  assert.deepEqual(film(paints(29, 60)).slice(2, 4), [[28, 'view'], [34, 's0']]); assert.deepEqual(film(paints(43, 80)).slice(3, 5), [[42, 's1'], [48, 's0']]);
  // sleepers: never while somebody is awake; alone there, in turn
  assert.deepEqual([...new Set(film(() => ['sleep', 'idle', 'sleep', 'sleep']).map((x) => x[1]))], ['view', 's1']); assert.deepEqual([...new Set(film(() => ['sleep', 'sleep', 'sleep']).map((x) => x[1]))], ['view', 's0', 's1', 's2']);
  // a line begins during a view's hold: at once; during another Soul's turn: as soon as a cut may come
  assert.deepEqual(film(() => ['idle', 'idle'], [35, 45])[3], [35, 'line s1']); assert.deepEqual(film(() => ['idle', 'idle'], [18, 28]).slice(1, 3), [[14, 's0'], [20, 'line s1']]);
});

test('a Soul who begins something late in its turn at night stays, but not on one framing past 28 s after the last cut', async () => {
  // it stands idle on screen from 14 s, is shown from another side at 26 s (STILL_HOLD) and paints from 27.5 s: shown to 51.5 s, 37.5 s in all
  const g = globalThis as unknown as { Worker?: unknown; location?: unknown; window?: unknown }, was = g.location; g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} }; g.window ??= globalThis;
  g.location = { search: '?shots=timetable', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
  const { PROGRAMME } = await import('../src/camera/broadcast-programme.ts'), hold = PROGRAMME.hold;
  try {
    const page = await import('../src/camera/broadcast-page.ts');
    // (the director looks a few times a second.) The camera's own fresh angle comes 25 s after a cut; were there none (the control), the director asks for one
    for (const own of [true, false]) { (PROGRAMME as { hold: number }).hold = own ? hold : Infinity;
      const asked: number[] = []; let now = 0, from = NaN, to = NaN, side = NaN, turned = 0;
      class Stage extends page.BroadcastStage { constructor(seed: number) { super(seed); this.follow.world.nodeOf.set('v2_b_1', 'b.1');
        const plan = this.follow.plan.bind(this.follow); this.follow.plan = (f, input, eye, look) => { if (input.fresh) asked.push(now); return plan(f, input, eye, look); }; } }
      const c = new WorldBroadcast({ load: async () => ({ ...page, BroadcastStage: Stage }) as never, retryMs: 0 }, 1), records = { v2_b_1: { kind: 'human', human: {} } } as unknown as Record<string, Entity>;
      c.hints = () => ({ soulEntity: () => null, eden: false, daylight: 0, views: [{ id: 'v', label: 'V', p: [35, 20, 35], target: [0, 1, 0] }] }); await loaded(); await loaded(); (c as unknown as { watchEmpty(): void }).watchEmpty = () => {};
      for (; now < 60; now += .1) { film = now;
        const shot = c.sample({ v2_b_1: at([0, 0, 0], now >= 27.5 ? 'paint' : 'idle') }, records, scene, 100 + now * 20, .05, 16 / 9, now, .1), k = (c as unknown as { choice: { kind: string } | null }).choice;
        if (k?.kind !== 'subjects' || !shot?.pose) { if (from > 0 && !(to > 0)) to = now; continue; } if (!(from > 0)) from = now; if (to > 0) continue;
        // (how far it turns at a cut)
        const a = Math.atan2(shot.pose.position[2], shot.pose.position[0]); if (side === side) turned = Math.max(turned, Math.abs(Math.atan2(Math.sin(a - side), Math.cos(a - side)))); side = a;
      }
      const say = `${own ? 'as it is' : 'no angle of its own'}: on screen ${from.toFixed(1)} to ${to.toFixed(1)} s, fresh angles asked at ${asked.map((t) => t.toFixed(1))}, turned ${turned.toFixed(2)}`;
      assert.ok(from < 14.3 && to > 51 && to < 52, say); const cuts = [from, ...asked.filter((t) => t < to), to]; // (the view after it is short, and they are back within the minute)
      assert.ok(cuts.every((t, i) => !i || t - cuts[i - 1] <= 28.4), say); assert.ok(asked.length && turned > .3, say);
    }
  } finally { (PROGRAMME as { hold: number }).hold = hold; g.location = was; }
});

test('a Soul filmed since the day who begins something and is still on screen at dusk has the day\'s hold, not one more', () => {
  // (somebody is near the view by then: one with nobody there is no scene while a Soul does something)
  const L: Landmark[] = [{ id: 'v', label: 'V', p: [35, 20, 35], target: [200, 1, 0] }];
  for (let seed = 1; seed <= 10; seed++) { const d = new WorldDirector(seed, { cast: true }), out: [number, string][] = [];
    for (let t = 0; t < 60; t += .25) { const c = d.choose({ bodies: [body('a', 0, 0, t >= 10 ? 'paint' : 'idle')], speaking: new Map(), now: t, landmarks: t < 15 ? L : L.map(l => ({ ...l, target: [10, 1, 0] as const })), daylight: t < 23 ? .8 : 0 }), k = c?.kind === 'subjects' ? c.focus : 'view'; if (out.at(-1)?.[1] !== k) out.push([t, k]); }
    assert.deepEqual(out.slice(0, 2), [[0, 'a'], [24, 'view']], `seed ${seed}: ${out.join(' | ')}`); }
});

test('#12020: a view on screen while somebody is at work stays there to its end, also when it is offered no more; the tour goes nowhere else', async () => {
  const view = (id: string, x: number, z: number) => ({ id, label: id, p: [x + 25, 20, z + 25] as P, target: [x, 1, z] as P }); let shots = 0;
  for (let seed = 1; seed <= 6; seed++) {
    const b = new WorldBroadcast({ ...fakeStage(), views: () => new Promise(() => {}) } as never, seed), inner = b as unknown as { choice: { kind: string; since: number; landmark?: { id: string } } | null }; let gone = false, last = -1;
    // (its Souls move on a second after it came: the group has another name then)
    b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views: [view('empty-house', 150, 150), view('street', -160, 90), ...(gone ? [view('yard-2', 12, 0)] : [view('yard', 0, 0)])], holding: () => new Set(Math.floor(film) % 35 < 20 ? ['soul0', 'soul1'] : []) }) as never;
    await loaded(); const c = cast([[0, 0, 0], [2, 0, 0], [6, 0, 5]], []);
    for (let t = 0; t < 200; t += .1) { film = t; const s = b.sample(c.frame, c.records, scene as never, 100 + Math.round(t * 20), .05, 16 / 9, t, .016), k = inner.choice, on = k?.kind === 'landmark' ? k : null, m = /tour:[^:]*:(.*)$/.exec(s?.shot ?? '')?.[1];
      gone = !!on && on.landmark!.id === 'yard' && t - on.since > 1; if (!on || t < 40 || !m) continue;
      if (on.since !== last) { last = on.since; shots++; } assert.equal(m, on.landmark!.id, `seed ${seed}, ${t.toFixed(1)} s, ${(t - on.since).toFixed(1)} s into the view`); }
  }
  assert.ok(shots >= 6, 'views looked at: ' + shots);
});

test('#10945: while two carry, a view is the one with Souls near it, whatever the tour would draw next', async () => {
  const view = (id: string, x: number, z: number) => ({ id, label: id, p: [x + 25, 20, z + 25] as P, target: [x, 1, z] as P });
  for (let seed = 1; seed <= 6; seed++) {
    const b = new WorldBroadcast({ ...fakeStage(), views: () => new Promise(() => {}) } as never, seed), seen = new Set<string>(); let near = 0;
    b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views: [view('empty-house', 150, 150), view('yard', 0, 0), view('street', -160, 90)], holding: () => new Set(Math.floor(film) % 35 < 20 ? ['soul0', 'soul1'] : []) }) as never;
    await loaded(); const c = cast([[0, 0, 0], [2, 0, 0], [6, 0, 5]], []);
    for (let t = 0; t < 200; t += .1) { film = t; const s = b.sample(c.frame, c.records, scene as never, 100 + Math.round(t * 20), .05, 16 / 9, t, .016); const m = /tour:.*:(empty-house|yard|street)/.exec(s?.shot ?? ''); if (m && t > 40) { seen.add(m[1]); near++; } }
    assert.ok(near > 0, `seed ${seed}: no view at all`); assert.deepEqual([...seen], ['yard'], `seed ${seed}`);
  }
});
