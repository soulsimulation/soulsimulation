#!/usr/bin/env node
// Trial, not for main: things the world itself moves, close up, on a Linux machine's graphics card. One local world with two of
// `--kind` on open ground and this checkout's built page: first as a world with the pinned client serves it (they stand), then
// with this checkout's replica in the client's place (they walk). Stills by day and at dusk, then an uncut film; every foot of the
// film is read from the drawn bones.
//   node tools/look-proof/roamer-look.mjs --kind <kind> --out <dir> --bin <engine bin> --pkg <replica package> [--template <file>] [--spot x,z] [--slope x,z,height] [--day HH:MM] [--dusk HH:MM,HH:MM] [--film <seconds>]
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { loadavg } from 'node:os';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { exportFacts } from '../playtest/arena/new-engine/world.mjs';
import { browsersPath, resolvePlaywright } from '../playtest/lib/platform.mjs';
import { shot, waitLive, watchConsole } from '../first-day/page.mjs';
import { LEGS, SOLE, TARSUS } from '../../apps/web/src/creatures/bugbot/rig.ts';

const S = { type: 'string' }, { values: o } = parseArgs({ options: { kind: S, out: S, work: S, bin: S, pkg: S, spot: { ...S, default: '-10,18' }, slope: S, template: { ...S, default: 'worlds/templates/hello-hamlet.json' }, day: { ...S, default: '10:00' }, dusk: { ...S, default: '18:15,19:00,19:45' }, film: { ...S, default: '20' }, cards: { ...S, default: '0,3' }, until: { ...S, default: '400' }, parts: { ...S, default: 'stands,day,slope,dusk' } } });
const t0 = Date.now(), late = (n) => { const over = Date.now() - t0 > Number(o.until) * 1000; if (over) say('LEFT OUT, no time', n); return over; }, say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const out = resolve(o.out), work = resolve(o.work ?? o.out), allowed = o.cards.split(',').map(Number), xz = (t) => t.split(',').map(Number), flat = xz(o.spot), slope = o.slope ? xz(o.slope) : null, facts = { shots: [] }; mkdirSync(out, { recursive: true });
const save = () => writeFileSync(join(out, 'figures.json'), JSON.stringify(facts, null, 1));
function guard(where) {
  const rows = execFileSync('ps', ['-eo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/).map(Number)), mine = new Set([process.pid]);
  for (let grew = true; grew;) { grew = false; for (const [pid, up] of rows) if (!mine.has(pid) && mine.has(up)) { mine.add(pid); grew = true; } }
  const cards = execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8' }).split('<gpu id=').slice(1).map((g, i) => ({ card: i, busy: /<gpu_util>([^<]*)/.exec(g)?.[1], mine: [...g.matchAll(/<process_info>[\s\S]*?<pid>(\d+)<\/pid>/g)].filter((m) => mine.has(+m[1])).length }));
  say('cards', where, JSON.stringify(cards)); if (cards.some((c) => c.mine && !allowed.includes(c.card))) throw new Error('our browser is on a card that is not ours: closed');
}
/** In the page: the things the world moves, as drawn; and a camera that goes along with one of them, always from the same side. */
const TOOLS = ({ legs, tarsus, sole }) => { let g = null; const T = window.__roam = { rows: null,
  list: [], dressed: [], since: performance.now(),
  /** From above, till the two at x, z have their own bodies: a plain shape stands in for each until then. */
  above(x, y, z) { const s = window.__soulsEntity; s.controls.target.set(x, y, z); s.camera.position.set(x + 0.5, y + 13, z + 11); s.camera.lookAt(x, y, z); s.controls.update?.(); },
  near(x, z) { const all = T.group()?.children ?? [], at = (d) => (T.body(d) ?? d.children[0])?.position; for (const d of all) if (T.body(d) && !T.dressed.some((q) => q.id === d.id)) T.dressed.push({ id: d.id, ms: Math.round(performance.now() - T.since) });
    T.list = all.filter((d) => { const p = at(d); return p && T.body(d)?.visible && Math.hypot(p.x - x, p.z - z) < 25; }).sort((a, b) => a.id - b.id); return T.list.length; },
  group() { if (!g?.parent) { let q = [...(window.__soulsEntity?.layer?.drawn?.values?.() ?? [])][0]?.obj; while (q?.parent) q = q.parent; g = q?.getObjectByName('moved-bodies') ?? null; } return g; },
  body: (d) => d.children.find((q) => q.name === 'bugbot') ?? null,
  read: () => T.list.map((d) => { const m = T.body(d) ?? d.children[0]; return { look: m?.name, p: m?.position.toArray(), yaw: m?.rotation.y, size: m?.scale.x, shown: m?.visible, head: m?.levels?.[0]?.object?.skeleton?.bones.find((b) => b.name === 'head')?.matrixWorld.elements.slice(8, 11) }; }),
  follow(i, off, up = 0.16, soft = 0.05) { T.stop(); let c = null, on = true; const s = window.__soulsEntity, tick = () => { if (!on) return; const b = T.body(T.list[i]); if (b) { c ??= b.position.toArray(); b.position.toArray().forEach((v, k) => { c[k] += (v - c[k]) * soft; });
      s.controls.minDistance = 0.05; s.camera.near = 0.02; s.camera.fov = 38; s.camera.updateProjectionMatrix(); s.controls.target.set(c[0], c[1] + up, c[2]); s.camera.position.set(c[0] + off[0], c[1] + off[1], c[2] + off[2]); s.camera.lookAt(c[0], c[1] + up, c[2]); s.controls.update?.(); } requestAnimationFrame(tick); }; tick(); T.stop = () => { on = false; }; },
  stop() {},
  feet(ms) { const rows = T.rows = [], end = performance.now() + ms, tick = () => { rows.push({ ms: performance.now(), bugs: T.list.map((d, i) => { const m = T.body(d), sk = m?.levels?.[0]?.object?.skeleton; return sk ? { i, p: m.position.toArray(), yaw: m.rotation.y, s: m.scale.x, feet: legs.map((l) => { const e = sk.bones.find((b) => b.name === `${l.id}-tarsus`).matrixWorld.elements, d = tarsus * l.long; return [0, 1, 2].map((k) => e[12 + k] + e[k] * d); }) } : null; }).filter(Boolean) }); if (performance.now() < end) requestAnimationFrame(tick); }; tick(); },
  film(seconds, fps, mbps) { const from = document.querySelector('canvas'), to = document.createElement('canvas'); to.width = from.width; to.height = from.height; const x = to.getContext('2d', { alpha: false }), type = ['video/webm;codecs=vp9', 'video/webm;codecs=vp8'].find((t) => MediaRecorder.isTypeSupported(t)); let on = true; const frames = []; const tick = (t) => { if (!on) return; x.drawImage(from, 0, 0); frames.push(t); requestAnimationFrame(tick); }; requestAnimationFrame(tick);
    return new Promise((done, bad) => { const r = new MediaRecorder(to.captureStream(fps), { mimeType: type, videoBitsPerSecond: mbps * 1e6 }), parts = []; r.ondataavailable = (e) => parts.push(e.data); r.onerror = (e) => bad(new Error(String(e.error)));
      r.onstop = async () => { on = false; const b = new Uint8Array(await new Blob(parts).arrayBuffer()); let s = ''; for (let i = 0; i < b.length; i += 32768) s += String.fromCharCode(...b.subarray(i, i + 32768)); const gaps = frames.slice(1).map((t, i) => t - frames[i]).sort((p, q) => p - q); done({ data: btoa(s), type, size: [to.width, to.height], frames: frames.length, mid: gaps[gaps.length >> 1], p99: gaps[Math.floor(gaps.length * 0.99)], most: gaps.at(-1) }); }; r.start(1000); setTimeout(() => r.stop(), seconds * 1000); }); },
}; };
const KEEP = () => { const get = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (type, a) { return get.call(this, type, /webgl/.test(String(type)) ? { ...(a || {}), preserveDrawingBuffer: true } : a); }; };

let world = null, browser = null, code = 0;
const down = async () => { await browser?.close().catch(() => {}); browser = null; await world?.stop().catch((e) => say('stop', String(e))); world = null; };
for (const s of ['SIGTERM', 'SIGINT']) process.on(s, async () => { await down(); process.exit(143); });
try {
  guard('before'); const file = join(out, 'facts.json'); exportFacts(o.template, file); const f = JSON.parse(readFileSync(file, 'utf8')), ref = `${o.kind.replace(/[:_]/g, '-')}@1`;
  f.kinds.push({ ref, hash: Buffer.from(o.kind).toString('hex').padEnd(64, '0').slice(0, 64), name: o.kind, form: 'point' });
  for (const [k, x, z] of [flat, ...(slope ? [slope] : [])].flatMap(([x, z], n) => [[2 * n + 1, x - 0.7, z + 0.4], [2 * n + 2, x + 0.9, z - 0.5]])) { const pose = [Math.round(x * 1000), 0, Math.round(z * 1000), 0]; f.things.push({ id: `e_roam${k}`, def: ref, ref, parent: null, pose, world: pose, scale_ppm: 1_000_000, name: `roamer ${k}`, slots: [] }); }
  writeFileSync(file, JSON.stringify(f));
  world = await startOldPage({ template: o.template, facts: file, dir: join(work, 'world'), pkg: resolve(o.pkg), bin: resolve(o.bin), timeoutMs: 580_000, log: (l) => say('world:', String(l).slice(0, 160)) }); say('world ready');
  const served = async () => { const at = /"v2Replica":"([^"]*)/.exec(await (await fetch(world.page)).text())?.[1]; return { at, walks: /roamAt/.test(await (await fetch(new URL(at, world.page))).text()) }; };
  browsersPath();
  browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] });
  const ctx = await browser.newContext({ viewport: { width: 1600, height: 900 }, deviceScaleFactor: 1, locale: 'en-US' }); await ctx.route((u) => /^https?:$/.test(u.protocol) && u.hostname !== new URL(world.page).hostname, (r) => r.abort()); await ctx.addInitScript(KEEP);
  const errors = [], open = async (hour, [sx, sz, sy = 0] = flat) => { const p = await ctx.newPage(), con = watchConsole(p); await p.goto(`${world.page}?shot=1&weather=clear&hour=${hour}&eye=${flat[0] + 0.4},1.2,${flat[1] + 3}&at=${flat[0]},0.2,${flat[1]}`); say('live after, s', await waitLive(p, 90)); await p.waitForFunction(() => window.__soulsEntity?.camera, null, { timeout: 30_000 }); await p.evaluate(TOOLS, { legs: LEGS.map(({ id, long }) => ({ id, long })), tarsus: TARSUS, sole: SOLE });
    let two = false; for (const end = Date.now() + 110_000; !two && Date.now() < end; await sleep(150)) two = await p.evaluate(([x, y, z]) => { window.__roam.above(x, y, z); return window.__roam.near(x, z) === 2; }, [sx, sy, sz]);
    const how = await p.evaluate(() => ({ dressed: window.__roam.dressed, all: window.__roam.group()?.children.length, plain: (window.__roam.group()?.children ?? []).filter((d) => !window.__roam.body(d)).length })); (facts.opens ??= []).push({ hour, ...how, load: loadavg()[0], errors: con.errors.slice(0, 6) }); say('BODIES', hour, JSON.stringify(facts.opens.at(-1))); save(); if (!two) throw new Error('the two bodies did not get their own look');
    errors.push(con.errors); return p; };
  const picture = async (p, name) => { await shot(p, join(out, `${name}.png`)); const r = await p.evaluate(() => window.__roam.read()); facts.shots.push({ name, r }); say('STILL', name, JSON.stringify(r.map((x) => [x.look, x.p.map((v) => +v.toFixed(3)), +(x.yaw * 57.2958).toFixed(1), +x.size.toFixed(2)]))); save(); };
  const p0 = await ctx.newPage(); facts.renderer = await p0.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'), x = gl?.getExtension('WEBGL_debug_renderer_info'); return x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; }); await p0.close(); say('drawn by', facts.renderer); if (!/NVIDIA/.test(facts.renderer ?? '')) throw new Error('not on a graphics card'); guard('blank');

  facts.before = await served(); say('replica served', JSON.stringify(facts.before)); if (facts.before.walks) throw new Error('the pinned client can already say how they walk: nothing stands');
  const hours = [['day', o.day], ...o.dusk.split(',').map((h) => [`dusk-${h.replace(':', '')}`, h])];
  const parts = o.parts.split(','), has = (n) => parts.some((q) => n.startsWith(q));
  for (const [n, h] of has('stands') ? hours.slice(0, 2) : []) { if (late(`stands ${n}`)) continue; const p = await open(h); if (n === 'day') guard('page open'); for (const [i, off] of [[0, [0.75, 0.5, 1.15]], [1, [-0.8, 0.45, 1.2]]]) { if (i && n !== 'day') continue; await p.evaluate(([i, off]) => window.__roam.follow(i, off, 0.16, 1), [i, off]); await sleep(1500); for (const k of n === 'day' ? [0, 1, 2] : [0]) { await picture(p, `stands-${n}-${i}-${k}`); await sleep(1500); } } await p.close(); }

  const client = join(work, 'world/client'); for (const x of ['replica_bg.wasm', 'replica.js']) { copyFileSync(join(resolve(o.pkg), x), join(client, `${x}.t`)); renameSync(join(client, `${x}.t`), join(client, x)); } await sleep(1500);
  facts.after = await served(); say('replica served', JSON.stringify(facts.after)); if (!facts.after.walks) throw new Error('the new replica is not served');
  const goes = async (p, i, most) => { let was = null; for (const end = Date.now() + most; Date.now() < end; await sleep(150)) { const q = (await p.evaluate(() => window.__roam.read()))[i].p; if (was && Math.hypot(q[0] - was[0], q[2] - was[2]) > 0.02) return true; was = q; } return false; };
  for (const [n, h, at] of [hours[0], ...(slope ? [['slope', o.day, slope]] : []), ...hours.slice(1), ...(slope && o.dusk ? [['slope-dusk', o.dusk.split(',')[0], slope]] : [])]) { if (!has(n) || late(`walks ${n}`)) continue; const p = await open(h, at); let k = 0; for (const [i, off] of [[1, [0.9, 0.5, 1.1]], [0, [-0.8, 0.45, 1.0]]].slice(0, n.startsWith('dusk') ? 1 : 2)) { await p.evaluate(([i, off]) => window.__roam.follow(i, off, 0.16, 0.12), [i, off]); await sleep(1200); for (let c = 0; c < 2; c++) { if (!await goes(p, i, 14_000)) { say('it rests', i); break; } await picture(p, `walks-${n}-${i}-${k++}`); await sleep(1300); } }
    const long = n === 'day' ? Number(o.film) : n === 'slope' ? Math.min(12, Number(o.film)) : 0, tail = n === 'day' ? '' : `-${n}`; if (long) { await p.evaluate(() => window.__roam.follow(1, [1.0, 0.6, 1.35], 0.16, 0.05)); await goes(p, 1, 14_000); await sleep(600); await p.evaluate((ms) => window.__roam.feet(ms), long * 1000); const { data, ...film } = await p.evaluate(([s]) => window.__roam.film(s, 60, 24), [long]); writeFileSync(join(out, `walks${tail}.webm`), Buffer.from(data, 'base64')); writeFileSync(join(out, `feet${tail}.json`), JSON.stringify(await p.evaluate(() => window.__roam.rows))); facts[`film${tail}`] = film; say('FILM', JSON.stringify(film)); save(); guard('film'); }
    await p.close(); }
  facts.errors = errors.map((e) => e.slice(0, 6)); say('errors', JSON.stringify(facts.errors)); save();
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.failed = String(e).slice(0, 500); save(); code = 1; } finally { await down(); say('everything down'); guard('after'); }
process.exit(code);
