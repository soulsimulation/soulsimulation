#!/usr/bin/env node
// Two real pages, each in a window of its own, on the world of a running day (day.mjs): pictures of what lives there and of
// the Souls beside it, how far each page draws a thing from where the day's viewer has it, and how high a thing and
// a Soul's feet are over the floor drawn under them.
//
//   node tools/playtest/clock-day/look.mjs --day <its folder> --out <folder> [--watch 12]
//
// The eye stands where the thing (or Soul) itself was some seconds ago, a little higher: from there the way to it is free.
import { closeSync, fstatSync, mkdirSync, openSync, readFileSync, readSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { watchConsole } from '../../first-day/page.mjs';
import { browsersPath, launchArgs, resolvePlaywright } from '../lib/platform.mjs';

const { values: o } = parseArgs({ options: { day: { type: 'string' }, out: { type: 'string' }, watch: { type: 'string', default: '12' } } });
const day = resolve(o.day), out = resolve(o.out), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
mkdirSync(out, { recursive: true });
const rows = (f) => readFileSync(join(day, f), 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
/** The viewer's last seconds: `[step of 100 ms, [[thing, [x, y, z] mm, doing]], [[Soul, [x, y, z] mm, goes]]]`. */
function track(bytes = 3e5) {
  const fd = openSync(join(day, 'track.jsonl'), 'r');
  try { const size = fstatSync(fd).size, n = Math.min(size, bytes), b = Buffer.alloc(n); readSync(fd, b, 0, n, size - n); return b.toString('utf8').split('\n').slice(1).flatMap((l) => { try { return [JSON.parse(l)]; } catch { return []; } }); } finally { closeSync(fd); }
}
const flat = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]);
/** Where `id` is (m), and an eye where it was when it was 1.4 m from there, or in a room where it goes less far, where it was farthest. */
function chase(list, id, up, far = 1400) {
  const way = list.flatMap(([, things, souls]) => [...things, ...souls].filter((x) => x[0] === id).map((x) => x[1])), now = way.at(-1);
  if (!now) return null;
  const level = way.filter((p) => Math.abs(p[1] - now[1]) < 400), farthest = level.reduce((a, p) => (flat(p, now) > flat(a, now) ? p : a), now);
  const from = level.findLast((p) => flat(p, now) > far) ?? (flat(farthest, now) > 600 ? farthest : null);
  return from && { eye: [from[0] / 1000, from[1] / 1000 + up, from[2] / 1000], at: [now[0] / 1000, now[1] / 1000 + 0.15, now[2] / 1000] };
}

/** In the page: the heights of the surfaces drawn over and under (x, z), highest first; triangles only. */
function surfaces(scene, x, z, low, high) {
  const M = scene.matrixWorld.constructor, V = scene.position.constructor, out = [], m = new M(), inst = new M(), a = new V(), b = new V(), c = new V(), ball = new V();
  const tris = (o, g, mat, start, count) => {
    const pos = g.attributes.position, idx = g.index, at = (i, v) => v.fromBufferAttribute(pos, idx ? idx.getX(i) : i).applyMatrix4(mat);
    for (let i = start; i + 2 < start + count; i += 3) {
      at(i, a); at(i + 1, b); at(i + 2, c);
      const d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z); if (Math.abs(d) < 1e-12) continue;
      const u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d, v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d; if (u < 0 || v < 0 || u + v > 1) continue;
      const y = u * a.y + v * b.y + (1 - u - v) * c.y; if (y < low || y > high) continue;
      const names = []; for (let q = o; q && names.length < 4; q = q.parent) if (q.name) names.push(q.name);
      out.push({ y: +y.toFixed(4), what: names.join(' < ') || o.type });
    }
  };
  const near = (g, mat) => { if (!g.boundingSphere) g.computeBoundingSphere(); ball.copy(g.boundingSphere.center).applyMatrix4(mat); return Math.hypot(ball.x - x, ball.z - z) <= g.boundingSphere.radius * mat.getMaxScaleOnAxis() + 0.01; };
  const visit = (o) => {
    if (!o.visible || o.name === 'moved-bodies') return;
    const g = o.geometry;
    if (o.isMesh && !o.isSkinnedMesh && g?.attributes?.position) {
      const range = [g.drawRange.start, Math.min(g.drawRange.count, g.index ? g.index.count : g.attributes.position.count)];
      if (o.isBatchedMesh) { for (let i = 0; i < (o._instanceInfo?.length ?? 0); i++) { const q = o._instanceInfo[i]; if (!q.active || !q.visible) continue; o.getMatrixAt(i, inst); m.multiplyMatrices(o.matrixWorld, inst); const r = o.getGeometryRangeAt(q.geometryIndex); if (r) tris(o, g, m, r.start, r.count); } }
      else if (o.isInstancedMesh) for (let i = 0; i < o.count; i++) { o.getMatrixAt(i, inst); m.multiplyMatrices(o.matrixWorld, inst); if (near(g, m)) tris(o, g, m, ...range); }
      else if (near(g, o.matrixWorld)) tris(o, g, o.matrixWorld, ...range);
    }
    for (const k of o.children) visit(k);
  };
  visit(scene); return out.sort((p, q) => q.y - p.y).slice(0, 8);
}
/** In the page: when it is there, and every thing of the world's and every Soul as drawn; `under`: with the floors. */
function read(surfaces, under) {
  const w = window.__soulsEntity, scene = w?.scene; if (!scene) return null;
  const V = scene.position.constructor, r = (v) => +v.toFixed(4), t = w.worldSeconds ?? null, bones = [];
  const things = (scene.getObjectByName('moved-bodies')?.children ?? []).filter((d) => d.visible).map((d) => { const p = d.children[0]?.position; return p && { kind: d.name, look: d.children[0].name, p: p.toArray().map(r), ...(under ? { under: surfaces(scene, p.x, p.z, p.y - 3.2, p.y + 0.5) } : {}) }; }).filter(Boolean);
  if (under) scene.traverseVisible((o) => { if (o.isBone && /foot|toe|heel|ankle/i.test(o.name)) { const p = new V().setFromMatrixPosition(o.matrixWorld); bones.push([o.name, p.x, p.y, p.z]); } });
  const people = w.residents().map((s) => ({ id: s.body, p: [...s.p].map(r), ...(under ? { feet: bones.filter((b) => Math.hypot(b[1] - s.p[0], b[3] - s.p[2]) < 0.6).sort((a, b) => a[2] - b[2]).slice(0, 4).map((b) => [b[0], r(b[2])]), under: surfaces(scene, s.p[0], s.p[2], s.p[1] - 1, s.p[1] + 0.6) } : {}) }));
  return { t, things, people };
}

const page = rows('events.jsonl').find((e) => e.ev === 'world').page, things = JSON.parse(readFileSync(join(day, 'things.json'), 'utf8')), facts = { page: 'two windows', looks: [], errors: [] };
const save = () => writeFileSync(join(out, 'look.json'), JSON.stringify(facts, null, 1));
browsersPath();
const browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: launchArgs({}).args });
let bad = 0;
try {
  const pages = await Promise.all(['one', 'two'].map(async (name) => {
    const c = await browser.newContext({ viewport: { width: 1600, height: 900 }, locale: 'en-US' });
    await c.route((u) => /^https?:$/.test(u.protocol) && u.hostname !== new URL(page).hostname, (r) => r.abort());
    await c.addInitScript(`window.__look = (under) => (${read})(${surfaces}, under);`);
    const p = await c.newPage(), con = watchConsole(p), t = Date.now(); await p.goto(`${page}?shot=1&weather=clear&hour=10:30`, { waitUntil: 'commit' });
    await p.waitForFunction(() => window.__soulsEntity?.camera && window.__soulsEntity.scene.getObjectByName('moved-bodies')?.children.length, null, { timeout: 90_000, polling: 200 });
    say(name, 'has them after', Date.now() - t, 'ms'); return { name, p, con };
  }));
  await sleep(4000);
  const outdoors = things.find((t) => t.ground), hall = things.find((t) => /library, by/.test(t.say)), upstairs = things.find((t) => /upstairs/.test(t.say)), back = things.find((t) => /library, at/.test(t.say));
  // the page's id for a node is the client's with a dot
  const idOf = (list, id) => list.at(-1)?.[1].find((x) => x[0] === id || x[0].replace('.', '-') === id)?.[0];
  const wanted = [['hall', hall], ['upstairs', upstairs], ['hall-back', back], ['street', outdoors]].map(([name, t]) => ({ name, of: (l) => idOf(l, t.id), up: 0.55 }));
  // a Soul on a floor of a building: whoever is there now
  wanted.push({ name: 'soul-indoors', of: (l) => l.at(-1)?.[2].filter((s) => s[1][1] > 60).sort((a, b) => a[2] - b[2])[0]?.[0], up: 1.5, far: 2200 });
  for (const w of wanted) {
    let v = null; for (let i = 0; i < 25 && !v; i++) { const l = track(), id = w.of(l); v = id && chase(l, id, w.up, w.far); if (!v) await sleep(1000); }
    if (!v) { say(w.name, 'has not moved, or nobody is there: no picture'); facts.looks.push({ name: w.name, none: true }); continue; }
    await Promise.all(pages.map(({ p }) => p.evaluate((v) => { const s = window.__soulsEntity, c = s.camera; s.controls.target.set(...v.at); c.near = 0.05; c.position.set(...v.eye); c.lookAt(...v.at); c.updateProjectionMatrix(); s.controls.update?.(); }, v)));
    await sleep(1500);
    const seen = await Promise.all(pages.map(({ p }) => p.evaluate(() => window.__look(true))));
    await Promise.all(pages.map(({ p, name }) => p.screenshot({ path: join(out, `${w.name}-${name}.png`) })));
    const samples = [[], []], end = Date.now() + Number(o.watch) * 1000;
    while (Date.now() < end) { await Promise.all(pages.map(async ({ p }, i) => samples[i].push(await p.evaluate(() => window.__look(false))))); await sleep(250); }
    await sleep(3500);
    const l = track(), by = new Map(l.map((s) => [s[0], s])), off = [], offSouls = [];
    for (const [i, s] of samples.entries()) for (const m of s) {
      const step = m.t * 10, a = by.get(Math.floor(step / 10) * 10), b = by.get(Math.floor(step / 10) * 10 + 10), f = (step % 10) / 10;
      if (!a || !b) continue;
      const near = (k, p) => Math.min(...a[k].map((x) => { const y = b[k].find((q) => q[0] === x[0]); return y ? Math.hypot(...x[1].map((c, n) => c + (y[1][n] - c) * f - p[n] * 1000)) : Infinity; }));
      for (const d of m.things) off.push([i, near(1, d.p)]);
      for (const d of m.people) offSouls.push([i, near(2, d.p)]);
    }
    const middle = (x) => { const s = x.map((q) => q[1]).sort((p, q) => p - q); return s.length ? { samples: s.length, middle_mm: Math.round(s[s.length >> 1]), most_mm: Math.round(s.at(-1)) } : null; };
    const over = (y, list, tol) => { const s = list.find((q) => q.y <= y + tol); return s ? { mm: Math.round((y - s.y) * 1000), what: s.what } : null; };
    const look = { name: w.name, view: v, t: seen.map((s) => s.t), off_things: middle(off), off_things_each: [0, 1].map((i) => middle(off.filter((q) => q[0] === i))), off_souls: middle(offSouls),
      things: seen[0].things.map((d) => ({ look: d.look, p: d.p, over_floor: over(d.p[1], d.under, 0.03), under: d.under.slice(0, 4) })), souls: seen[0].people.filter((q) => q.feet.length).map((q) => ({ p: q.p, lowest: q.feet[0], over_floor: over(q.feet[0][1], q.under, 0.03), under: q.under.slice(0, 4) })) };
    facts.looks.push(look); save(); say(w.name, JSON.stringify({ off_things: look.off_things, each: look.off_things_each, off_souls: look.off_souls, things: look.things.map((d) => [d.look, d.p, d.over_floor]), souls: look.souls.map((d) => [d.p, d.lowest, d.over_floor]) }));
  }
  facts.errors = pages.map(({ name, con }) => [name, con.errors.length, con.errors.slice(0, 8)]); say('errors', JSON.stringify(facts.errors)); save();
} catch (e) { bad = 1; facts.failed = String(e.stack ?? e).slice(0, 1200); say('FAILED', facts.failed); save(); } finally { await browser.close().catch(() => {}); }
process.exit(bad);
