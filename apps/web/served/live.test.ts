// The page's stream reader on real worlds of this machine: what a Soul says, a name, a world where nothing moves, and the
// weather, each at its own world time. Only the reader's fetch is answered from the stream's folder; no browser here.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { BEHIND_US, PlaybackClock, caughtUp } from '../src/v2-engine/source/clock.ts';
import type { PartRec } from '../src/v2-engine/source/source.ts';
import { readSky } from '../src/v2-engine/source/sky-record.ts';
import { weatherOf } from '../src/v2-engine/world-state.ts';
import { readStream, replica, serve, sleep, startWorld, type Page } from './world.ts';

const nodeOf = (body: string) => body.replace('-', '.');
const saidIn = (parts: PartRec[], words: string) => parts.flatMap((p) => p.said ?? []).find((s) => s.words === words);
/** World time now, by the pointer's anchor. */
const worldNow = (page: Page) => (page.pointer ? page.pointer.anchorWorld + (Date.now() - page.pointer.anchorWallMs) * 1000 : null);

// V1b (#3361) A3, A4. #7986: each part's words file is refused, or breaks off in its body, the first time it is asked for
// (a part's words are only those new to a reader, so one lost would be lost for good): the reader reads it again first.
test('a said sentence, and a name and description, reach the page through the reader in the part of their moment', async () => {
  const world = await startWorld({ lineage: 'ab', bodies: 3 });
  const fetched: string[] = [], refused = new Set<string>();
  /** The newest part named by each look at the pointer. */
  const looks: number[] = [];
  serve((url) => {
    fetched.push(url.pathname);
    const bytes = world.file(url);
    if (bytes && /\/\d+\.text$/.test(url.pathname) && !refused.has(url.pathname)) {
      refused.add(url.pathname);
      return refused.size % 2 ? new Response(null, { status: 503 }) : new Response(new ReadableStream({ pull(c) { c.error(new TypeError('terminated')); } }));
    }
    if (bytes && url.pathname.endsWith('/pointer')) looks.push(JSON.parse(replica.readPointer(bytes)).newest ?? -1);
    return bytes && new Response(bytes);
  });
  /** By part number: how many looks at the pointer had named the part when it reached the page. */
  const looksAt = new Map<number, number>();
  const page = await readStream(world.stream, (p) => looksAt.set(p.number, looks.filter((n) => n >= p.number).length));
  // A busy world: the third body talks every 200 ms, so each stretch of the stream is cut as it would be.
  const [a, b, c] = world.bodies as [string, string, string];
  const busy = setInterval(() => void world.tell(c, 'eden:say', ['hm']), 200);
  after(() => clearInterval(busy));
  // the page has its first picture: from here each part comes to it by itself
  for (const until = Date.now() + 10_000; !page.parts.length && Date.now() < until;) await sleep(10);
  await sleep(600);
  const sentence = 'the bread is still warm', secret = 'the key is under the third stone';
  await world.tell(b, 'eden:whisper', [secret], a);
  await world.tell(a, 'eden:describe', ['Oriel', 'keeps the lamps of the east room']);
  await world.tell(a, 'eden:say', [sentence]);
  for (const until = Date.now() + 10_000; !saidIn(page.parts, sentence) && Date.now() < until && !page.errors.length;) await sleep(10);
  assert.deepEqual(page.errors, []);
  const s = saidIn(page.parts, sentence);
  assert.ok(s, `the said sentence reached the page: ${JSON.stringify(page.parts.flatMap((p) => p.said ?? []))}`);
  assert.equal(s.speaker, nodeOf(a));
  assert.ok(s.length >= 500_000);
  // By the world's time and the stream's order, not this machine's clock: the words are in the part whose half second they
  // were said in, and the page has that part no later than at the first look that names it (it also asks for a part directly).
  const part = page.parts.find((p) => p.said?.includes(s))!;
  assert.ok(part.from <= s.at && s.at < part.to, `said at ${s.at}, in part ${part.number} of ${part.from} to ${part.to}`);
  assert.ok(looksAt.get(part.number)! <= 1, `part ${part.number} reached the page after ${looksAt.get(part.number)} looks that named it`);
  console.log(`"${sentence}" reached the reader in part ${part.number}, ${(s.at - part.from) / 1000} ms into it, after ${looksAt.get(part.number)} looks that named it`);

  const named = page.parts.flatMap((p) => p.nodes).filter((n) => n.id === nodeOf(a) && n.name).at(-1);
  assert.deepEqual([named?.name, named?.description], ['Oriel', 'keeps the lamps of the east room']);

  // A whisper is in no part the page played, and in no file of the public stream.
  assert.ok(!page.parts.flatMap((p) => p.said ?? []).some((x) => x.words === secret || x.speaker === nodeOf(b)));
  assert.ok(refused.size > 0, 'words were refused once, and still came');
  // The world still writes: a file is `<name>.tmp` until it is renamed. The page never asks for one.
  const files = readdirSync(world.dir).filter((f) => !f.endsWith('.tmp'));
  assert.ok(files.some((f) => f.endsWith('.text')) && fetched.some((f) => f.endsWith('.text')));
  for (const f of files) assert.ok(!readFileSync(join(world.dir, f)).includes(secret), `${f} holds no whispered words`);
  assert.deepEqual(fetched.filter((f) => f.endsWith('.tmp')), []);
  clearInterval(busy); world.stop();
});

// V5b (#3460) A2, A3.
test('a still world is drawn within 3 s and stays live; a Soul that speaks after it is played within the lag', async () => {
  const world = await startWorld({ lineage: 'ef', bodies: 3 });
  serve((url) => { const bytes = world.file(url); return bytes && new Response(bytes); });
  await sleep(1500); // the page is opened a little after the world starts
  const loaded = Date.now(), page = await readStream(world.stream);
  // The page's frames: world time now from the pointer, the clock to the caught-up time.
  const clock = new PlaybackClock();
  let started: number | null = null, last = Date.now();
  const run = async (ms: number, each?: (t: number | null) => void) => {
    for (const end = Date.now() + ms; Date.now() < end; await sleep(16)) {
      const now = Date.now(), w = worldNow(page), t = w === null ? null : clock.step(now - last, w, caughtUp(page.parts.at(-1)?.to ?? null, page.pointer?.quietUntil));
      last = now;
      if (t !== null) started ??= now - loaded;
      each?.(t);
    }
  };
  await run(3000);
  assert.deepEqual(page.errors, []);
  assert.ok(started !== null && started <= 3000, `started drawing ${started} ms after load`);
  assert.equal(page.parts.length, 1, 'a still world writes part 0 only');
  // Live as world time passes, about 2 s behind the world, never stepping back.
  const t0 = clock.t!;
  let prev = t0, worst = 0;
  await run(6000, (t) => { assert.ok(t !== null && t >= prev, 'the clock stepped back'); prev = t; worst = Math.max(worst, worldNow(page)! - t); });
  assert.equal(page.parts.length, 1, 'no empty parts');
  assert.ok(clock.t! - t0 >= 5_500_000, `world time drawn moved ${(clock.t! - t0) / 1e6} s in 6 s`);
  assert.ok(worst <= BEHIND_US + 500_000, `at most ${(worst / 1e6).toFixed(2)} s behind the world`);

  const words = 'after a long quiet', said = worldNow(page)!;
  await world.tell(world.bodies[0]!, 'eden:say', [words]);
  let heard: number | null = null, passed: number | null = null;
  await run(5000, (t) => {
    if (heard === null && saidIn(page.parts, words)) heard = worldNow(page)! - said;
    if (heard !== null && passed === null && t !== null && t >= said) passed = worldNow(page)! - said;
  });
  assert.deepEqual(page.errors, []);
  assert.ok(heard !== null && heard <= 2_000_000, `the part was played ${heard} µs after the words`);
  assert.ok(passed !== null && passed <= BEHIND_US + 500_000, `the clock passed the words ${passed} µs after them`);
  console.log(`drawing started ${started} ms after load, at most ${(worst / 1e6).toFixed(2)} s behind; the words' part came ${(heard / 1e6).toFixed(2)} s after them, drawn ${(passed / 1e6).toFixed(2)} s after them`);
  world.stop();
});

// V19 (#2763) step 0 and A2: a world with today's sky starts at 19:59:57 on a day whose 18:00 to 20:00 slot rains (seed 8).
test('rain stops at its world time in what the page draws, and a page opened later has the same sky', async () => {
  const start = Date.UTC(2026, 10, 18, 19, 59, 57) * 1000, origin = start - Date.now() * 1000, eight = Date.UTC(2026, 10, 18, 20) * 1000 - origin;
  const world = await startWorld({ lineage: 'e6', bodies: 1, args: ['--sky', String(origin), '8'] });
  serve((url) => { const bytes = world.file(url); return bytes && new Response(bytes); });
  const skies = (page: Page) => page.parts.flatMap((p) => p.nodes.filter((n) => n.sky).map((n) => ({ to: p.to, record: readSky(n.sky!)!, drawn: weatherOf(n.sky)! })));
  const page = await readStream(world.stream);
  for (const until = Date.now() + 12_000; Date.now() < until && !skies(page).some((s) => s.record.weather === 'souls:cloudy');) await sleep(50);
  world.stop();
  assert.deepEqual(page.errors, []);
  const all = skies(page), wet = all.filter((s) => s.to <= eight), dry = all.filter((s) => s.to > eight);
  console.log(`the sky's records: ${all.map((s) => `${s.record.weather} at ${((s.to - eight) / 1e6).toFixed(2)} s`).join(', ')} about its change`);
  assert.ok(wet.length > 0 && dry.length > 0, `${wet.length} records before 20:00, ${dry.length} after`);
  for (const s of wet) assert.deepEqual([s.record.weather, s.record.weatherNext, s.drawn.kind, s.drawn.rain > 0], ['souls:rain', eight, 'rain', true]);
  for (const s of dry) assert.deepEqual([s.record.weather, s.drawn.kind, s.drawn.rain], ['souls:cloudy', 'cloudy', 0]);
  // the page draws a change at the end of its part (world-state.ts): never before it happened, and at most a part late
  assert.ok(dry[0]!.to - eight <= 600_000, `the rain stopped ${(dry[0]!.to - eight) / 1e6} s after 20:00`);

  const later = await readStream(world.stream);
  const last = () => [...later.snapshots, ...later.parts].flatMap((p) => p.nodes).filter((n) => n.sky).at(-1)?.sky;
  for (const until = Date.now() + 8000; Date.now() < until && readSky(last() ?? {})?.weather !== 'souls:cloudy';) await sleep(50);
  assert.deepEqual(later.errors, []);
  assert.deepEqual(readSky(last()!), all.at(-1)!.record);
});
