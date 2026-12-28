// #9507: the plan of a body's facing is made from no further back than it must be, and says what the whole past says.
import test from 'node:test';
import assert from 'node:assert/strict';
import { facingHandoffs, TICK_US, type StandingFacing, type Turn, type WorldSample } from './takes.ts';
import type { SeatMove } from './take-gestures.ts';

const rng = (seed: number) => () => { seed = seed + 0x6d2b79f5 | 0; let t = Math.imul(seed ^ seed >>> 15, 1 | seed); t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t; return ((t ^ t >>> 14) >>> 0) / 4294967296; };
type Past = { samples: WorldSample[]; turns: Turn[]; standing: StandingFacing[]; moves: SeatMove[] };

/** A made-up past: straight and winding walks, stops, turns in place and while walking, standing slots, sits and rises. */
function past(seed: number, seconds: number): Past {
  const r = rng(seed), out: Past = { samples: [], turns: [], standing: [], moves: [] }, end = 1e9 + seconds * 1e6;
  let at = 1e9, x = 0, z = 0, way = r() * 6;
  const put = (seat?: WorldSample['seat']) => out.samples.push({ at, p: [Math.round(x * 1000) / 1000, 0, Math.round(z * 1000) / 1000], ...(seat ? { seat } : {}) });
  const walk = (n: number, bend: number) => { for (let i = 0; i < n; i++) { const step = [50, 100, 100, 100, 250][Math.floor(r() * 5)] * 1000; at += step; way += bend * (r() - .3); x += Math.cos(way) * step / 1000 * 1.4; z += Math.sin(way) * step / 1000 * 1.4; put(); if (r() < .03) out.turns.push({ at: at - Math.floor(r() * 3) * 10_000, from: way, to: r() * 6 }); } };
  put();
  while (at < end) {
    const what = r();
    if (what < .55) { way += r() < .5 ? (r() - .5) * 6 : 0; walk(5 + Math.floor(r() * 80), r() < .6 ? 0 : r() * 1.5); }
    else if (what < .7) { at += Math.floor(r() * 3e6) + TICK_US; put(); }
    else if (what < .82) { const to = r() * 6; out.turns.push({ at: at + Math.floor(r() * 4e5), from: way, to }); at += 500_000; if (r() < .5) put(); }
    else if (what < .91) { const front = r() * 6; out.standing.push({ at, heading: front, from: way }); at += Math.floor(r() * 2e6) + TICK_US; put(); out.standing.push({ at, heading: null, from: front }); }
    else {
      // #11366: or it lies down, the way the page thought or another; or that is broken off before its contact
      const lie = r() < .5, start = at + (r() < .5 ? 0 : Math.floor(r() * 4e4)), contact = at + 700_000, seat = { height: 450, lie, heading: r() * 6 }, faces = lie ? { faces: r() < .6 ? seat.heading : r() * 6 } : {};
      if (lie && r() < .4) { const cut = start + Math.floor(r() * 6e5); out.moves.push({ kind: 'lie', start, contact, end: contact + 600_000, cut, ...faces }); put(); at = cut + 50_000; put(); at += Math.floor(r() * 2e6) + TICK_US; put(); continue; }
      if (r() < .8) out.moves.push({ kind: lie ? 'lie' : 'sit', start, contact, end: contact + 300_000, ...faces });
      at = contact; x += .4; put(seat); at += Math.floor(r() * 3e6) + 400_000; put(seat);
      const rise: SeatMove = { kind: 'rise', start: at, contact: at + 600_000, end: at + 900_000, land: at + 1_200_000 }; if (r() < .8) out.moves.push(rise);
      at += 700_000; put(seat); at += 500_000; z += .5; put();
    }
  }
  out.turns.sort((a, b) => a.at - b.at);
  return out;
}

test('a plan made from the last settled walk says at every tick what a plan of the whole past says', () => {
  let asked = 0, short = 0;
  for (let seed = 1; seed <= 60; seed++) {
    const { samples, turns, standing, moves } = past(seed, 70), from = samples[0].at, to = samples.at(-1)!.at;
    for (let since = from; since < to; since += 500_000) {
      // what the page had when it made this chunk (the newest samples not here yet), and again with all that came late
      for (const known of [since + 500_000, since + 1_300_000, Infinity]) {
        const s = samples.filter((x) => x.at <= known), t = turns.filter((x) => x.at <= known), f = standing.filter((x) => x.at <= known), m = moves.filter((x) => x.start <= known);
        let read = 0; const counted = new Proxy(s, { get: (o, k) => { if (typeof k === 'string' && k >= '0' && k <= '9999') read++; return Reflect.get(o, k); } });
        const whole = facingHandoffs(s, 1, t, f, m), plan = facingHandoffs(counted, 1, t, f, m, since);
        if (read < s.length) short++;
        for (let at = since; at <= since + 500_000; at += TICK_US) { asked++; if (!Object.is(whole(at), plan(at))) assert.fail(`seed ${seed}, chunk at ${(since - from) / 1e6} s, ${(at - since) / 1e6} s in: ${whole(at)} and ${plan(at)}`); }
      }
    }
  }
  assert.ok(asked > 200_000 && short > 5_000, `${asked} facings compared, ${short} plans read less than the past`);
});

test('who walks back nearly the way it came goes round, and is on its way in 0.3 s, also where the way bends on', () => {
  const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))) * 180 / Math.PI;
  for (const corner of [Math.PI, 2.8]) for (const bend of [0, 1.5, -1.5, 2.5]) for (let first = 0; first < 6; first += .25) {
    // as the world writes a walk: a place every 0.2 s, and one where the way has turned by more than 7 degrees since the last
    const samples: WorldSample[] = [], ways: { at: number; way: number }[] = [], CORNER = 60; let x = 0, z = 0, way = first, said = first, last = -Infinity;
    for (let i = 0; i <= 100; i++) {
      const at = 1e9 + i * TICK_US;
      if (i === CORNER) way += corner; else if (i > CORNER) way += bend * TICK_US / 1e6;
      if (apart(way, said) > 7 || at - last >= 200_000 || i === 100) { samples.push({ at, p: [Math.round(x * 1000) / 1000, 0, Math.round(z * 1000) / 1000] }); said = way; last = at; }
      ways.push({ at, way }); x += Math.cos(way) * 70; z += Math.sin(way) * 70;
    }
    const plan = facingHandoffs(samples, first), faces = ways.map((w) => plan(w.at) ?? w.way);
    for (let i = CORNER - 5; i < 100; i++) {
      assert.ok(apart(faces[i], faces[i - 1]) < 50, `bending ${bend} rad/s, ${(i - CORNER) * .05} s from the corner: ${apart(faces[i], faces[i - 1]).toFixed(0)} degrees in one tick`);
      if (i - CORNER >= 6) assert.ok(apart(faces[i], ways[i].way) < 35, `bending ${bend} rad/s, ${((i - CORNER) * .05).toFixed(2)} s after the corner: ${apart(faces[i], ways[i].way).toFixed(0)} degrees off its way`);
    }
  }
});

test('the work for one chunk does not grow with the length of the past kept', () => {
  const reads = [20, 60, 240].map((seconds) => {
    const samples: WorldSample[] = [], n = seconds * 10; let read = 0;
    for (let i = 0; i <= n; i++) samples.push({ at: i * 100_000, p: [i * 140 + Math.sin(i / 9) * 300, 0, Math.cos(i / 7) * 900] });
    const at = n * 100_000 - 500_000;
    facingHandoffs(new Proxy(samples, { get: (o, k) => { if (typeof k === 'string' && k >= '0' && k <= '9999') read++; return Reflect.get(o, k); } }), 0, [], [], [], at)(at);
    return read;
  });
  assert.ok(Math.max(...reads) < 200 && reads[2] - reads[0] < 12, `samples read for a past of 20, 60 and 240 s: ${reads}`);
});
