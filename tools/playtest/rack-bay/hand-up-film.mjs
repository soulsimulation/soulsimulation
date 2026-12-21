#!/usr/bin/env node
// A trial's film, not for main: a creator places the two-bay row standing to its first bay's joists and first sheet;
// four clients with fake minds then hand the second sheet up, two on the ground and two on the first sheet, by the
// same commands as the served test. node hand-up-film.mjs <new folder>
import { execFileSync } from 'node:child_process';
import { copyFile, mkdir, rm, writeFile } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { capture } from '../../launch-video/capture.mjs';
import { cameraShot } from '../../launch-video/scene.mjs';
import * as S from './site.mjs';

const out = resolve(process.argv[2]);
await mkdir(out, { recursive: true });
const t00 = Date.now(), lines = [];
const say = (...a) => { const l = [((Date.now() - t00) / 1000).toFixed(1), ...a.map(x => typeof x === 'string' ? x : JSON.stringify(x))].join(' '); lines.push(l); console.log(l.slice(0, 1500)); };
const cid = id => String(id).replace(/\.(\d+)$/, '-$1');
const must = (a, what) => { if (a?.ok !== true) throw Error(`${what}: ${JSON.stringify(a).slice(0, 900)}`); return a; };
const at = { x: 4, z: 8.5 }, X = mm => at.x + mm / 1000, Z = mm => at.z + mm / 1000;
const slots = JSON.parse(readFileSync(new URL('../../../content/kinds/construction/deck_row_2.json', import.meta.url))).slots;
const number = place => Object.keys(slots).indexOf(place) + 1;
const IN = Object.keys(slots).filter(k => /^(frame_|beam_|joist_1_|sheet_1_1$)/.test(k));
const dir = await S.scratchDir();
const harness = await S.simulatedHarness(dir);
const takes = [];
let end;
try {
  const { god, addSeat, page } = await harness.start();
  const nodes = async () => new Map(must(await god('describe'), 'describe').nodes.map(n => [cid(n.id), n]));
  const ground = [...(await nodes()).values()].find(n => String(n.kind).replace(/@.*/, '').endsWith(':ground'));
  const batch = [{ op: 'place', name: 1, kind: 'mars:deck_row_2', in: ground.id, at: [at.x, 0, at.z] },
    ...IN.map((k, i) => ({ op: 'place', name: i + 2, kind: slots[k].kinds[0], in: 1, slot: number(k) })),
    { op: 'place', name: 90, kind: 'mars:plywood_sheet', in: ground.id, at: [X(4700), 0, Z(-841)] }];
  const placed = await god('batch', JSON.stringify(batch));
  say('placed', placed);
  must(placed, 'place the row');
  let n = await nodes();
  const kind = (v, k) => String(v.kind).startsWith(k + '@') || v.kind === k;
  const row = cid([...n.values()].find(v => kind(v, 'mars:deck_row_2')).id);
  const mine = [...n.values()].filter(v => cid(v.parent) === row && v.slot != null);
  say('in the row', mine.length, 'of', IN.length);
  const first = cid(mine.find(v => v.slot === number('sheet_1_1')).id);
  const sheet = cid([...n.values()].find(v => kind(v, 'mars:plywood_sheet') && v.slot == null).id);
  const under = [...n.values()].filter(v => cid(v.parent) === first);
  say('in the first sheet', under.map(v => [v.id, v.kind]));
  const floor = cid(under.find(v => /floor/.test(v.kind)).id);

  const seats = [];
  for (const [i, label] of ['Ada', 'Bo', 'Cy', 'Di'].entries()) {
    const s = await addSeat(label), p = [[X(5964), Z(500)], [X(3436), Z(500)], [X(0), Z(-4396)], [X(0), Z(-5396)]][i];
    seats.push(s);
    must(await s.cli('walk', p.join(','), '--wait'), `walk ${label}`);
  }
  const [a, b, c, d] = seats, act = (s, verb, target, params) => s.cli('act', '--request-json', JSON.stringify({ op: 'act', verb, target, params }));
  const where = async why => { const m = await nodes(); say('bodies', why, seats.map(s => { const v = m.get(cid(s.body)); return [cid(v.parent), v.at]; })); return m; };
  await where('before');
  const until = new Promise(done => { end = done; });
  const view = (name, p, t, fov) => new Promise(play => takes.push(capture({ url: page + (page.includes('?') ? '&' : '?') + 'weather=clear', out: join(out, `${name}.mp4`), seconds: 300, size: '1280x720', hour: '12:00',
    shot: cameraShot({ fixed: { position: [X(p[0]), p[1] / 1000, Z(p[2])], target: [X(t[0]), t[1] / 1000, Z(t[2])], fov } }, 300, 16 / 9), fps: 30, mbps: 4, preset: 'veryfast', until, log: () => {}, onPlay: play }).catch(e => { play(); return { failed: String(e.message ?? e) }; })));
  await Promise.all([view('south-east', [5200, 2700, 4300], [900, 1500, -900], 52), view('north-east', [4600, 2700, -7200], [900, 1500, -1100], 52)]);
  say('filming');
  await sleep(1000);
  for (const [s, x] of [[c, -500000], [d, 500000]]) must(await act(s, 'eden:walk', floor, { 1: [x, 19000, 250000] }), 'climb');
  await where('above');
  await Promise.all([a.cli('walk', `${X(5964)},${Z(-841)}`, '--wait'), b.cli('walk', `${X(3436)},${Z(-841)}`, '--wait')]);
  const crew = must(await a.cli('carry', 'offer', cid(b.body)), 'offer').crew;
  must(await b.cli('carry', 'accept', crew), 'accept');
  say('take', must(await a.cli('part', 'take', crew, sheet), 'take').ok);
  const put = () => act(a, 'part:put', cid(crew), { 1: row, 2: number('sheet_1_2') });
  let got = await put();
  say('from its pile', got);
  const p = /fed with the crew's node at x=(-?\d+) z=(-?\d+) mm/.exec(String(got.detail));
  if (got.ok === true || !p) throw Error('no place named');
  // The front Soul walks the whole crew there, as the client's help says; a put that names another place is followed.
  const carryTo = async q => { const w = await a.cli('carry', 'to', crew, `${q[1] / 1000},${q[2] / 1000}`); say('carry to', q[1], q[2], w.ok === true || w); const m = await nodes(); say('crew at', m.get(cid(crew))?.at); };
  await carryTo(p);
  for (const s of [c, d]) must(await act(s, 'activity:join', cid(crew), { 1: 'mars:stay' }), 'join apart');
  await where('before the put');
  const shot = Date.now(), done = put().then(r => { say('put answered', (Date.now() - shot) / 1000, r); return r; });
  let over;
  done.then(() => { over = true; }, () => { over = true; });
  for (let i = 0; i < 120 && !over; i++, await sleep(150)) { const m = await nodes(), v = m.get(sheet); say('track', cid(v.parent) === row ? 'in the row' : m.get(cid(crew))?.at, v.at, v.slot ?? null); }
  let last = await done;
  for (let i = 0; i < 3 && last.ok !== true; i++) {
    const q = /fed with the crew's node at x=(-?\d+) z=(-?\d+) mm/.exec(String(last.detail));
    if (!q) break;
    await carryTo(q);
    last = await put();
    say('put again', last);
  }
  must(last, 'put');
  await sleep(3500);
  n = await where('after');
  say('the sheet', n.get(sheet));
} catch (e) { say('STOPPED', String(e.stack ?? e)); process.exitCode = 1; } finally {
  end?.();
  for (const t of takes) say('take', JSON.stringify(await t).slice(0, 700));
  await writeFile(join(out, 'film.log'), lines.join('\n'));
  await harness.close().catch(e => say('close', String(e)));
  for (const [k, f] of execFileSync('find', [dir, '-name', 'worldd.log'], { encoding: 'utf8' }).split('\n').filter(Boolean).entries()) await copyFile(f, join(out, `worldd-${k}.log`));
  await rm(dir, { recursive: true, force: true });
}
