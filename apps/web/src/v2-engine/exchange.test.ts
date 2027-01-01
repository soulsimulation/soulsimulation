// A rally: what the court's record says becomes each player's exchange (bridge.ts, takes.ts), and the ball is drawn from that alone (WorldGames.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake, type SampledEntity } from '../replay/take/replay.ts';
import type { Take } from '../replay/take/types.ts';
import { ralliesReady, V2Bridge } from './bridge.ts';
import { TICK_US, chunkOf, type Body } from './takes.ts';
import { DT } from './tick.ts';
import { SLOW, WorldGames, flightAt } from '../things/WorldGames.ts';

const CONTACT = 1_000_000_000;
const side = (x: number, yaw: number, exchange: object | undefined) => ({ p: [x, 0, 0], yaw, activity: 'idle', state: exchange ? { exchange } : {} }) as unknown as SampledEntity;
/** Two on a court `seconds` after the first one's hit, `other` changing what the second one's record says. */
function ballAt(seconds: number, other: object = {}, host = 'court') {
  const games = new WorldGames(), hit = side(-6, 0, { host, count: 3, ready: false, contact: CONTACT, arriving: null });
  games.update({ a: hit, b: side(6, Math.PI, { host: 'court', count: 3, ready: true, contact: null, arriving: null, ...other }) }, (CONTACT / 1e6 + seconds) / DT);
  return games.group.children.map((m) => m.position.toArray());
}

test('the turns of a rally are fetched when the world tells of a court: until then nobody plays, and nothing fails', async () => {
  const early = replay();
  assert.equal(early(2).objects.length, 0);
  await ralliesReady();
  const later = replay(); // (the same world, read again)
  assert.ok([1.5, 2, 2.5, 3, 3.5].some((t) => later(t).objects.length === 1), 'a ball flies');
});

const ends = () => [side(-6.25, 0, undefined), side(6.25, Math.PI, undefined)] as const;

test('one ball crosses the middle above the net, bounces on the other side, and with no answer rolls out', () => {
  const [[x, y]] = ballAt(1.2);
  assert.ok(Math.abs(x) < 0.8 && y > 1, `at the net: ${x}, ${y}`);
  const [a, b] = ends();
  assert.ok(Math.abs(flightAt(a, b, 1.5)![1] - 0.075) < 1e-3, 'it bounces');
  assert.equal(flightAt(a, b, -0.01), null);
  assert.ok(ballAt(3.7)[0][0] > 5, 'nobody answers: it rolls on');
  assert.deepEqual(flightAt(a, b, 4.5), flightAt(a, b, 5.9), 'and lies there');
  assert.equal(ballAt(6.1).length, 0, 'then it is gone');
});

// #12279: it hung in the air during the next backswing at 2.3 s from hit to hit, and there was none at 2.5 s.
for (const gap of [1.75, 2.1, 2.3, 2.5, 3.5]) test(`${gap} s from hit to hit: the ball never stands still, never jumps, never goes away, and meets the strings`, () => {
  const [a, b] = ends(), step = 1 / 60, at = (s: number) => flightAt(a, b, s, gap)!;
  let least = Infinity, most = 0, low = Infinity;
  for (let s = 0; s + step <= gap; s += step) {
    const p = at(s), q = at(s + step);
    assert.ok(p && q, `a ball ${s} s after the hit`);
    least = Math.min(least, Math.hypot(q[0] - p[0], q[2] - p[2]) / step); most = Math.max(most, Math.hypot(q[0] - p[0], q[1] - p[1], q[2] - p[2])); low = Math.min(low, p[1]);
  }
  assert.ok(least > SLOW - 1e-6, `${least} m/s at its slowest`);
  assert.ok(most < 0.3, `${most} m between two pictures`);
  assert.ok(low > 0.07, `not under the ground: ${low}`);
  const over = Array.from({ length: 200 }, (_, i) => at(gap * i / 200)).find((p) => p[0] >= 0)!;
  assert.ok(over[1] > 1, `over the net: ${over[1]}`);
  const next = flightAt(b, a, 0)!; at(gap).forEach((x, i) => assert.ok(Math.abs(x - next[i]) < 1e-9, 'where it is hit back'));
});

test('no ball before the hit, between two courts, over a missed count, or for people with no rally on record', () => {
  assert.equal(ballAt(-0.3).length, 0);
  assert.equal(ballAt(0.5, {}, 'another court').length, 0);
  assert.equal(ballAt(0.5, { count: 4 }).length, 0);
  const games = new WorldGames();
  games.update({ a: side(-6, 0, undefined), b: side(6, 0, undefined) }, CONTACT / 1e6 / DT);
  assert.equal(games.group.children.length, 0);
});

function replay(initial = 0, skip = false, borrowed = true, { rows = false, beside = false, old = false } = {}) {
  const b = new V2Bridge({ rulesVersion: 'test/1' });
  const zero = 1_000_000_000_000;
  const node = (id: string, kind: string, extra: object = {}) => ({
    id, kind, parent: null, slot: null, pos: [0, 0, 0] as [number, number, number],
    rot: [2 ** 30, 0, 0, 0] as [number, number, number, number], at: null, ...extra,
  });
  const kind = 'fixture:field@1';
  const entry = node('k.1', 'souls:kind@1', { defines: kind, entry: new TextEncoder().encode(JSON.stringify({
    owner: 'thing', slots: { left: { admits: 'body', at_mm: [-6000,0,0] }, right: { admits: 'body', at_mm: [6000,0,0] }, far: { admits: 'body', at_mm: [6000,0,3000] } },
    roles: { a: { places: { slots: ['left'] }, turn: { field: 'turn' } }, b: { places: { slots: ['right', 'far'] }, turn: { field: 'turn' } } },
    state: { turn: { type: 'enum', values: ['a','b'], n: 40 }, strokes: { type: 'int', n: 41, default: 0 } },
  })) });
  const host = (count: number, turn: string, at = zero) => node('w.1', borrowed ? 'core:field' : kind, {
    at, fields: { ...(borrowed ? {27: kind} : {}), ...(old ? {} : { 40: 'fixture:' + turn, 41: BigInt(count) }) },
    ...(rows ? { slots: [[1,-6000,0,0,0,1],[2,6000,0,0,0,1],[3,6000,0,3000,0,1]] } : {}),
  });
  const player = (slot: number) => node('b.' + slot, 'souls:body@1', { parent: 'w.1', slot, at: zero, soul: 'soul-' + slot,
    ...(beside ? { links: [['fixture:' + (slot === 3 ? 'player' : slot === 1 ? 'a' : 'b'), 'w.1']] } : {}) });
  b.receive({t:'snapshot', s:{ nodes:[entry, host(initial,'a'), player(1), player(2), ...(beside ? [player(3)] : [])], removed:[] }});
  const advance = skip ? 2 : 1;
  for (let n = 0; n < 17; n++) {
    const from = zero + n * 500_000;
    const nodes = n === 2 ? [host(initial+advance,'a',from),host(initial+advance,'b',from)]
      : n === 5 ? [host(initial+advance+1,'a',from)]
      : n === 7 ? [host(0,'a',from),{...player(2), parent:null, slot:null, at:from}] : [];
    b.receive({ t:'part', p:{ number:n, from, to:from+500_000, nodes, removed:[], samples:[] }});
  }
  const games = new WorldGames();
  return (seconds: number) => {
    const tick = zero/TICK_US + seconds/DT;
    const c = b.view.takes.chunks.find(x => x.fromTick <= tick && x.toTick > tick)!;
    const { entities } = sampleTake(c.take as unknown as Take, (tick-c.fromTick)*DT);
    games.update(entities, tick);
    return { objects: games.group.children.map(m=>m.position.clone()), entities: Object.values(entities) };
  };
}

for (const borrowed of [true, false]) test('a recorded exchange has one flight through the next backswing, then resets. Borrowed ' + borrowed, () => {
  const at = replay(0,false,borrowed);
  assert.equal(at(.8).objects.length,0);
  const middle = at(2.925);
  assert.equal(middle.objects.length,1);
  assert.ok(middle.objects[0].y>1);
  assert.ok(middle.objects[0].x<0 && at(3.3).objects[0].x>0,'it crosses the middle');
  for(let t=2.1;t<3.5;t+=.05) assert.equal(at(t).objects.length,1,`a ball at ${t} s`);
  assert.equal(at(3.45).objects.length,1);
  assert.equal(at(3.65).objects.length,1);
  assert.equal(at(4.5).objects.length,0);
});

test('seeking to a prior score or skipping counts cannot create a hit', () => {
  const at = replay(8,true);
  assert.equal(at(.8).objects.length,0);
  assert.equal(at(2.925).objects.length,0);
});

test('a court with its own rows of places, and somebody of the old game on it, still has the rally of its two sides', () => {
  const at = replay(0,false,true,{ rows: true, beside: true }), middle = at(2.925);
  assert.equal(middle.objects.length,1);
  assert.deepEqual(middle.entities.map((e) => !!e.state.exchange).sort(), [false,true,true]);
});

test('a recording of a court from before the rally shows no racket and no ball', () => {
  const at = replay(0,false,true,{ old: true }), middle = at(2.925);
  assert.equal(middle.objects.length,0);
  assert.ok(middle.entities.every((e) => !e.state.exchange));
});

test('a swing in a rally is the racket stroke alone: no other gesture is drawn over it or faded out after it', () => {
  const start = 1_000 * 500_000, at = start - 1_000_000;
  const body = (rally: boolean): Body => ({ entity: 'b1', soul: 'soul-1', name: 'Ada', heading: 0,
    samples: [{ at, p: [0, 0, 0], atSlot: true }],
    gestures: [{ start, end: start + 1_000_000, activity: 'operate', swing: true }],
    ...(rally ? { exchanges: [{ at, host: 'w.1', other: 'b2', ready: true, count: 0, yaw: 0 }] } : {}) });
  const said = (rally: boolean) => (chunkOf([body(rally)], start / TICK_US, { rulesVersion: 'test/1', datetime: '2026-06-01T12:00:00.000Z' }).take as unknown as Take).changes
    .filter((c) => (c[2] === 'activity' && c[3] !== 'idle') || (c[2] === 'gestureSpan' && c[3])).map((c) => c[2]).sort();
  assert.deepEqual(said(true), []);
  assert.deepEqual(said(false), ['activity', 'gestureSpan'], 'away from a rally the swing is the gesture it was');
});

test("a world's own kind that is no entry, or half a court, is no court, and the picture goes on", async () => {
  const { observeExchanges } = await import('./rally-turns.ts');
  for (const text of ['{', 'null', '7', '{"state":{"strokes":{"type":"int","n":41},"turn":{"type":"enum","n":40}},"slots":{"left":{"admits":"body"}}}']) {
    const court = { id: 'w.1', kind: 'own:field@1', parent: null, slot: null, fields: { 40: 'own:a', 41: 1 } };
    const player = (slot: number) => ({ node: { id: 'b.' + slot, kind: 'souls:body@1', parent: 'w.1', slot }, gone: null, exchanges: undefined });
    const tracks = new Map([['b.1', player(1)], ['b.2', player(2)]]);
    observeExchanges({ nodes: new Map([['w.1', court]]), entries: new Map([['own:field@1', new TextEncoder().encode(text)]]), tracks, world: () => ({ p: [0, 0, 0] }) }, 1);
    assert.ok([...tracks.values()].every((t) => t.exchanges === undefined), text);
  }
});

// #12296. Counting just the first landing missed a second bounce during the backswing.
for (const span of [6.25, 12.5]) test(`one receiving bounce through a late answer, ${span * 2} m between players`, () => {
  const a = side(-span, 0, undefined), b = side(span, Math.PI, undefined);
  for (const gap of [1.75, 2.1, 2.4, 2.5, 3.1, 3.5]) {
    const at = (s: number) => flightAt(a, b, s, gap)!;
    let last = at(0), landings = 0, crossings = 0, rising = false;
    for (let ms = 1; ms <= gap * 1000; ms++) {
      const p = at(ms / 1000);
      assert.ok(p && p[0] > last[0], `missing or stalled at ${ms} ms`);
      if (last[0] < 0 && p[0] >= 0) {
        crossings++;
        assert.ok(p[1] > 1.07 + .077, 'clears the net');
      }
      if (last[1] > .08 && p[1] <= .08) {
        landings++;
        assert.ok(p[0] > 0 && p[0] < span, 'inside the receiving court');
      }
      if (p[1] > last[1] && !rising && landings) assert.ok(last[1] < .08, 'no lift after a dip in midair');
      rising = p[1] > last[1];
      last = p;
    }
    assert.equal(crossings, 1);
    assert.equal(landings, 1, `at ${gap} s`);
    // The take may expose the reply anywhere in the first tick after it was recorded.
    for (let ms = 0; ms < 50; ms++) {
      const s = gap - .55 + ms / 1000;
      assert.deepEqual(at(s), flightAt(a, b, s), 'no jump when the reply first appears');
    }
  }
});

test('a volley can meet the strings without a bounce, a missed ball settles without another lift', () => {
  const [a, b] = ends();
  let grounded = false, rebounds = 0;
  for (let ms = 0; ms < 6000; ms++) {
    const t = ms / 1000;
    if (t <= 1.2) assert.ok(flightAt(a, b, t, 1.2)![1] > .08);
    const h = flightAt(a, b, t)![1];
    if (grounded && h > .08) rebounds++;
    grounded = h <= .08;
  }
  assert.equal(rebounds, 1);
  assert.ok(grounded);
});

test('a 3.1 s return eases into the backswing even when the new turn appears 40 ms late', () => {
  const games = new WorldGames();
  const stroke = { host: 'court', count: 3, ready: false, contact: CONTACT, arriving: null };
  const waiting = { ...stroke, ready: true, contact: null };
  const serve = { a: side(-6.25, 0, stroke), b: side(6.25, Math.PI, waiting) };
  const reply = {
    a: side(-6.25, 0, { ...waiting, count: 4, arriving: CONTACT }),
    b: side(6.25, Math.PI, { ...stroke, count: 4, contact: CONTACT + 3_100_000 }),
  };
  let previous = flightAt(serve.a, serve.b, 0)!, speed = 0;
  for (let frame = 1; frame <= 186; frame++) {
    const t = frame / 60;
    games.update(t < 2.59 ? serve : reply, (CONTACT / 1e6 + t) / DT);
    assert.equal(games.group.children.length, 1);
    const p = games.group.children[0].position;
    const next = 60 * Math.hypot(p.x - previous[0], p.z - previous[2]);
    // The old change from cruise to roll shed over 3 m/s in a single picture.
    if (frame > 1) assert.ok(Math.abs(next - speed) < 1, 'no sudden braking at frame ' + frame);
    previous = [p.x, p.y, p.z];
    speed = next;
  }
  const contact = flightAt(reply.b, reply.a, 0)!;
  previous.forEach((x, i) => assert.ok(Math.abs(x - contact[i]) < 1e-9));
});

test('when the whole flight is slower than the usual roll the ball still moves forward', () => {
  const a = side(0, 0, undefined);
  for (const distance of [1, 2, 3]) {
    const b = side(distance, 0, undefined);
    let x = flightAt(a, b, 0)![0];
    for (let frame = 1; frame <= 105; frame++) {
      const next = flightAt(a, b, frame / 60, 1.75)![0];
      assert.ok(next > x);
      x = next;
    }
  }
});
