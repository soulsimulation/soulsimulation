// Opening a link to a moment: whom the page lists before its first picture, and when its card goes. Fake minds, a local
// test world; trial only.   node link.mjs <out folder> <work folder>
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../playtest/arena/new-engine/old-page.mjs';
import { startWorld, stopWorld } from '../playtest/arena/new-engine/world.mjs';
import { pairSeat } from '../playtest/arena/new-engine/seat.mjs';
import { resolvePlaywright } from '../playtest/lib/platform.mjs';
import { pairCreator } from '../playtest/rack-bay/rack-bay.mjs';
const out = resolve(process.argv[2]), work = resolve(process.argv[3]), PKG = process.env.V2_REPLICA_PKG;
const t0 = Date.now(), sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const say = (...a) => console.log('      ' + ((Date.now() - t0) / 1000).toFixed(1).padStart(6), ...a);
const facts = { opens: [] }, save = () => writeFileSync(join(out, 'link.json'), JSON.stringify(facts, null, 1));
let world = null, code = 0;
const down = async () => { const w = world; world = null; if (w) await Promise.race([w.stop().catch((e) => say('stop', String(e))), sleep(30_000)]); };
for (const s of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(s, async () => { await down(); process.exit(143); });
setTimeout(async () => { say('its time is over: ended'); facts.failed = 'time'; save(); await down(); process.exit(3); }, Number(process.env.MINUTES ?? 45) * 60_000).unref();
const BODIES = process.env.BODIES && existsSync(join(process.env.BODIES, 'bodies.json')) ? process.env.BODIES : null, TEMPLATE = resolve('worlds/templates/hello-hamlet.json');
const bring = (dir, history, more = {}) => startOldPage({ template: TEMPLATE, dir: join(work, dir), pkg: PKG, bin: process.env.V2_BIN, history, ...more, timeoutMs: 580_000, log: (l) => { if (/fail|error|refus/i.test(l)) say('world:', String(l).slice(0, 200)); } });

/** One opening. `old`: the list is taken from whatever comes first, as before the change. `back`: the browser's clock is
 *  ten days behind, so the moment lies ahead of it and the page goes by the stream's clock, as in a world with its own. */
async function open(b, name, { t = null, old = false, back = false, broken = false, line = false, phone = false, clock = false, hold = null, clicks = null, view = false, within = 90_000 } = {}) {
  const c = await b.newContext(phone ? { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true } : { viewport: { width: 1280, height: 800 } }), p = await c.newPage(), errors = [];
  p.on('pageerror', (e) => errors.push(String(e).slice(0, 200)));
  if (line) await c.route(/\/(s\/w|assets|w)\//, async (r) => { try { const x = await r.fetch(), body = await x.body(); await sleep(80 + body.length / 1250); await r.fulfill({ response: x, body }); } catch { await r.abort().catch(() => {}); } });
  // `hold`: this file never answers while the card could be up (its limit is 30 s): `held` counts who asked for it
  let held = 0; if (hold) await c.route((u) => u.href.includes(hold.replace(/^1220/, '')), async (r) => { held++; await sleep(120_000); await r.abort().catch(() => {}); });
  await p.addInitScript(([old, back, broken, sha]) => {
    // what the card waits for, of what was placed since the world began (lazy-assets.ts): each change of [ms, waits, for the held file]
    globalThis.__gate = []; if (sha) setInterval(() => { const g = window.__arrivalGate; if (!g) return; const now = [g.late(), g.left().includes(sha), performance.getEntriesByName('sim:card-done').length > 0], last = globalThis.__gate.at(-1); if (!last || now.some((x, i) => x !== last[i + 1])) globalThis.__gate.push([Math.round(performance.now()), ...now]); }, 20);
    if (old) globalThis.__old458 = true;
    if (broken) globalThis.__breakPast = true;
    if (back) { const now = Date.now; Date.now = () => now() - 10 * 864e5; }
    globalThis.__notes = []; const seen = new Set();
    setInterval(() => { for (const e of document.querySelectorAll('.world-link-note,[role=alert]')) { const s = e.textContent?.trim().slice(0, 140); if (s && !seen.has(s)) { seen.add(s); globalThis.__notes.push([Math.round(performance.now()), s]); } } }, 100);
  }, [old, back, broken, hold?.replace(/^1220/, '') ?? null]);
  const at = Date.now(); let cardGone = null, firstTick = null, error = null;
  try {
    await p.goto(world.page + (t === null ? '' : `#t=${t}`), { waitUntil: 'domcontentloaded' }); await p.waitForSelector('.world-viewport canvas', { timeout: 60_000 });
    // the page's own mark, written once as its card goes; a name of an element could be out of date and pass at once
    await p.waitForFunction(() => performance.getEntriesByName('sim:card-done').length > 0, null, { timeout: within }); cardGone = Date.now() - at;
    firstTick = await p.evaluate(() => globalThis.__shownTick ?? null);
  } catch (e) { error = String(e).slice(0, 160); }
  await p.screenshot({ path: join(out, `${name}.png`) }).catch(() => {}); await sleep(3000);
  const got = await p.evaluate(() => ({ openings: globalThis.__openings ?? null, notes: globalThis.__notes, gate: globalThis.__gate, marks: performance.getEntriesByType('mark').filter((m) => /^sim:(card-done|initial-|first-live-frame|stream-first-take|entity-built)/.test(m.name)).map((m) => [m.name.slice(4), Math.round(m.startTime)]) })).catch(() => null);
  const plan = hold ? await p.evaluate(() => { const e = window.__soulsEntity, l = e.layer, m = l.model, o = l.opening ?? null, seen = [];
    for (const x of m.entities.values()) { const d = m.resolvedDef(x.def); if (d?.make.kind !== 'mesh') continue; const w = m.worldPose(x), r = { id: x.id, asset: d.make.asset?.slice(0, 8), box: d.size?.box, at: [w.x, w.y, w.z].map((v) => +v.toFixed(1)) };
      if (o) { const c = e.camera.clone(); c.fov = 45; c.aspect = innerWidth / innerHeight; c.updateProjectionMatrix(); c.position.set(...o.eye); c.lookAt(...o.target); c.updateMatrixWorld(true); const v = c.position.clone().set(w.x, w.y + 1.5, w.z).project(c); r.seen = [v.x, v.y, v.z].map((n) => +n.toFixed(2)); r.far = +Math.hypot(w.x - o.eye[0], w.z - o.eye[2]).toFixed(1); } seen.push(r); }
    return { opening: o && { eye: o.eye, target: o.target, id: o.opening }, plans: globalThis.__plans?.slice(0, 40), seen: seen.slice(0, 20) }; }).catch((e) => String(e).slice(0, 200)) : undefined;
  if (view) facts.view = await p.evaluate(() => { const l = window.__soulsEntity.layer, o = l.opensOn?.(l, innerWidth / innerHeight); return o && { eye: o.eye, target: o.target, id: o.opening }; }).catch((e) => ({ error: String(e).slice(0, 200) }));
  if (clock) facts.clock = await p.evaluate(() => ({ at: Date.now() * 1000, tick: globalThis.__shownTick }));
  await p.screenshot({ path: join(out, `${name}-3s.png`) }).catch(() => {});
  const clicked = clicks ? await clickAll(p, name, clicks) : undefined;
  const r = { name, old, back, broken, line, phone, ...(hold ? { held, gate: got?.gate, plan } : {}), ...(clicked ? { clicked } : {}), cardGone, afterMoment: t === null || firstTick === null ? null : +((firstTick * TICK_US - t) / 1e6).toFixed(1), listed: got?.openings, notes: got?.notes, marks: got?.marks, errors, error }; facts.opens.push(r); save(); say(JSON.stringify(r)); await c.close(); return r;
}
/** A click with the mouse on each thing (`at`: its foot, `aim`: a height on it that is solid), the camera flown before it by the
 *  page's own fly-to. -> what card came: its name, its line, its words and their title */
async function clickAll(p, name, things) {
  const got = [];
  for (const t of things) {
    const r = { what: t.what }; got.push(r);
    try {
      const find = ([t, fly]) => { const e = window.__soulsEntity, m = e.layer.model; let best = null;
        for (const x of m.entities.values()) { try { const w = m.worldPose(x), d = Math.hypot(w.x - t.at[0], w.z - t.at[2]); if (d < .6 && (!best || d < best.d)) best = { id: x.id, def: x.def, d, y: w.y }; } catch { /* no place */ } }
        if (!best) return null; const c = e.camera, v = c.position.clone().set(t.at[0], best.y + t.aim, t.at[2]), away = c.position.distanceTo(v);
        if (fly) { const detail = { x: v.x, y: v.y, z: v.z, distance: 5, taken: false }; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail })); best.taken = detail.taken; }
        c.updateMatrixWorld(true); v.project(c); const b = document.querySelector('.world-viewport canvas').getBoundingClientRect(); return { ...best, away: +away.toFixed(2), nx: v.x, ny: v.y, x: b.left + (v.x + 1) / 2 * b.width, y: b.top + (1 - v.y) / 2 * b.height, z: v.z }; };
      r.found = await p.evaluate(find, [t, true]); if (!r.found) continue;
      let q = null; r.way = []; for (let i = 0, last = null, still = 0; i < 160 && still < 6; i++) { await sleep(500); q = await p.evaluate(find, [t, false]); if (q && i % 4 === 0) r.way.push([+q.nx.toFixed(2), +q.ny.toFixed(2), q.away]); still = q && last && Math.hypot(q.x - last.x, q.y - last.y) < 1 && q.away < 9 && q.z < 1 && Math.abs(q.nx) < .4 && Math.abs(q.ny) < .4 ? still + 1 : 0; last = q; } r.still = q && q.z < 1 && Math.abs(q.nx) < .4 && Math.abs(q.ny) < .4;
      r.at = q; r.over = await p.evaluate(([x, y]) => document.elementFromPoint(x, y)?.tagName ?? null, [q.x, q.y]);
      await p.mouse.move(q.x, q.y); await sleep(1500); r.hover = await p.evaluate(() => { const e = document.querySelector('.world-hover-tooltip'); return e && !e.hidden ? e.textContent : null; }); await p.mouse.click(q.x, q.y);
      r.card = await p.waitForFunction((id) => { const a = document.querySelector(`.thing-card[data-thing="${id}"]`); if (!a || !a.querySelector('.soul-character, .thing-words')) return null;
        const text = (s) => a.querySelector(s)?.textContent?.trim() ?? null; return { name: text('h1'), line: text('.soul-character'), title: text('.thing-words .soul-box-title'), words: text('.thing-words .thing-text') }; }, q.id, { timeout: 30_000 }).then((h) => h.jsonValue(), () => null);
      await p.screenshot({ path: join(out, `${name}-${t.what}.png`) }).catch(() => {});
    } catch (e) { r.error = String(e).slice(0, 200); }
  }
  return got;
}
const { TICK_US } = await import('../../apps/web/src/v2-engine/takes.ts');
const listed = (r) => r.listed?.at(-1) ?? null, must = (what, ok, r) => { facts.checks = { ...facts.checks, [what]: !!ok }; say(ok ? 'ok  ' : 'NOT ', what); if (!ok) { code = 1; say(JSON.stringify(r)); } };
const browser = () => resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
/** Wren is there and goes; then Moss and Fern come. The moment is the middle of Wren's time, on the wall's clock. */
async function people(name, wear) {
  const seat = (label, as) => pairSeat({ world: world.world, dir: join(work, 'seats', name), label, name: as, pkg: PKG });
  const wren = await seat('wren', 'Wren'), w = await wren.join(); if (wear) say('Wren wears', wear, JSON.stringify(await wren.cli('wear', wear)).slice(0, 200)); say('Wren is here', w.body); await sleep(45_000);
  const then = Date.now() * 1000; await sleep(45_000);
  say('Wren leaves', JSON.stringify(await wren.cli('act', 'life:leave', '--wait')).slice(0, 200)); await sleep(20_000);
  const moss = await seat('moss', 'Moss'), m = await moss.join(), fern = await seat('fern', 'Fern'), f = await fern.join(); say('Moss and Fern are here', m.body, f.body);
  if (!w.body || !m.body || !f.body) throw new Error('a Soul did not join');
  const got = { then, w: w.body, m: m.body, f: f.body }; facts[name] = { ...got, wear }; await sleep(100_000);
  return { ...got, stop: () => Promise.all([wren, moss, fern].map((s) => s.stop())) };
}
/** A box of 3 m as a file of its own: a thing of it stands in the world only from now on. → its file's hash */
function box() {
  const P = [], N = [], I = [];
  for (const axis of [0, 1, 2]) for (const s of [-1, 1]) { const n = [0, 0, 0]; n[axis] = s; const at = P.length / 3;
    for (const [a, b] of [[-1, -1], [1, -1], [1, 1], [-1, 1]]) { const v = [0, 0, 0]; v[axis] = s * 1.5; v[(axis + 1) % 3] = a * 1.5 * s; v[(axis + 2) % 3] = b * 1.5; P.push(v[0], v[1] + 1.5, v[2]); N.push(...n); }
    I.push(at, at + 1, at + 2, at, at + 2, at + 3); }
  const bin = Buffer.concat([Buffer.from(new Float32Array(P).buffer), Buffer.from(new Float32Array(N).buffer), Buffer.from(new Uint16Array(I).buffer)]);
  let j = JSON.stringify({ asset: { version: '2.0' }, scene: 0, scenes: [{ nodes: [0] }], nodes: [{ mesh: 0 }], materials: [{ pbrMetallicRoughness: { baseColorFactor: [.8, .1, .1, 1], metallicFactor: 0 } }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0, NORMAL: 1 }, indices: 2, material: 0 }] }], buffers: [{ byteLength: bin.length }],
    bufferViews: [{ buffer: 0, byteOffset: 0, byteLength: 288, target: 34962 }, { buffer: 0, byteOffset: 288, byteLength: 288, target: 34962 }, { buffer: 0, byteOffset: 576, byteLength: 72, target: 34963 }],
    accessors: [{ bufferView: 0, componentType: 5126, count: 24, type: 'VEC3', min: [-1.5, 0, -1.5], max: [1.5, 3, 1.5] }, { bufferView: 1, componentType: 5126, count: 24, type: 'VEC3' }, { bufferView: 2, componentType: 5123, count: 36, type: 'SCALAR' }] });
  while (j.length % 4) j += ' ';
  const u = (...x) => Buffer.from(new Uint32Array(x).buffer), all = 12 + 8 + j.length + 8 + bin.length;
  return Buffer.concat([u(0x46546c67, 2, all), u(j.length, 0x4e4f534a), Buffer.from(j), u(bin.length, 0x004e4942), bin]);
}
let god = null; const go = async (...w) => { const a = await god(...w); if (!a.ok && !a.hash) throw new Error(`creator ${w[0]}: ${JSON.stringify(a).slice(0, 400)}`); return a; };
const ground = async () => { for (let i = 0; i < 160; i++) { const nodes = (await go('describe')).nodes ?? [], g = nodes.find((x) => /:ground(@|$)/.test(x.kind ?? '')); if (g) { say('the ground is', g.kind, g.id); return g.id; } if (i === 159) throw new Error('no ground among ' + [...new Set(nodes.map((x) => x.kind))].slice(0, 30).join(' ')); await sleep(500); } }, WORDS = 'To the pond, past the old hall';
const THINGS = [{ what: 'chair', kind: 'eden:chair', at: [-6, 0, 8], aim: .44 }, { what: 'sign', kind: 'eden:trail_sign', at: [-1, 0, 8], aim: 1.3 }];
/** A chair and a sign with words, there before anybody comes: they stand in the present and at the link's moment. */
async function chairAndSign() {
  god = await pairCreator({ world: world.world, worldDir: world.world.dir, dir: join(work, 'seats/world'), pkg: PKG }); const land = await ground();
  for (const t of THINGS) { const a = await go('place', t.kind, '--in', land, '--at', t.at.join(',')), id = a.names?.['1']; say(t.what, 'stands', id); if (t.what === 'sign') say('its words', JSON.stringify(await go('batch', JSON.stringify([{ op: 'set', node: id, field: 28, value: { words: WORDS } }]))).slice(0, 160)); }
  await sleep(5000);
}
const spots = () => { const v = facts.view, old = ['-4,0,-10', '14,0,3', '-12,0,20', '12,0,-26']; if (!v?.eye) return old; const [ex, , ez] = v.eye, [tx, , tz] = v.target, l = Math.hypot(tx - ex, tz - ez) || 1, dx = (tx - ex) / l, dz = (tz - ez) / l;
  return [...[[25, 0], [35, 6], [35, -6], [45, 0], [55, 8], [55, -8]].map(([f, side]) => [ex + dx * f - dz * side, 0, ez + dz * f + dx * side].map((n) => +n.toFixed(1)).join(',')), ...old]; };
async function newThing() {
  {
    const glb = join(work, 'box.glb'), rec = join(work, 'box.json'); writeFileSync(glb, box());
    const up = await go('upload', glb); if (up.state !== 'allowed') throw new Error(`the box is ${JSON.stringify(up).slice(0, 300)}`);
    writeFileSync(rec, JSON.stringify({ format: 'souls-entry/1', kind: 'trial:box', owner: 'thing', geometry: { bounds_mm: [3000, 3000, 3000] }, looks: { model: `upload:${up.hash}` }, text: { card: 'A red box.' } })); await go('define', rec);
    const place = { id: await ground() }, put = []; for (const at of spots()) put.push(await god('place', 'trial:box', '--in', place.id, '--at', at)); // one file, eight of it, so that the first view has one, whichever way it looks
    if (!put.some((a) => a.ok)) throw new Error(`no box was taken: ${JSON.stringify(put[0]).slice(0, 300)}`);
    say('the boxes stand', up.hash, put.filter((a) => a.ok).length, JSON.stringify(put.find((a) => !a.ok) ?? '').slice(0, 300)); await sleep(20_000); return up.hash;
  }
}
// the page's name of a body: v2_, then its id with every sign but letters and digits as _, then perhaps its default look's letter
const onPage = (id) => `v2_${id.replace(/[^0-9a-z]/gi, '_')}`, has = (r, id) => !!listed(r)?.ids.some((x) => x === onPage(id) || (x.startsWith(onPage(id) + '_') && /^[a-z]+$/.test(x.slice(onPage(id).length + 1)))), past = (r, s) => listed(r)?.past === true && has(r, s.w) && !has(r, s.m) && !has(r, s.f) && r.cardGone !== null;
const said = (r, text) => !!r.notes?.some((n) => text.test(n[1]));
/** A template of the hamlet, never served, forked: a world whose clock begins at the fork, as New world makes one. */
async function ownClock() {
  const dir = join(work, 'own/world'), bin = process.env.V2_BIN, run = (p, ...a) => { try { return execFileSync(p, a, { encoding: 'utf8', timeout: 300_000 }); } catch (e) { throw new Error(`${p.split('/').pop()} ${a[0]}: ${String(e.stderr ?? e).slice(-400)}`); } };
  mkdirSync(dir, { recursive: true }); const first = await startWorld({ template: TEMPLATE, dir, env: { V2_BIN: bin, V2_REPLICA_PKG: PKG } }); await stopWorld(first);
  const f = join(dir, 'seed/world.facts.json'), t = join(work, 'own/t'); say('seeded', existsSync(f));
  run(join(bin, 'worldd'), 'seed', '--facts', f, '--dir', join(work, 'own/support'), '--souls', '0', '--at', '0,0', '--entries', join(dir, 'seed/entries'));
  run(process.env.TEMPLATES, f, t, '--name', 'hamlet', '--support', join(work, 'own/support'));
  const creator = readFileSync(join(dir, 'creator'), 'utf8').trim().replace('-', ':');
  say(run(join(bin, 'worldd'), 'fork', '--from', join(t, 'hamlet/ckpt'), '--template', join(t, 'hamlet'), '--to', join(work, 'own/forked'), '--through', creator).trim().slice(0, 200));
  rmSync(join(dir, 'world'), { recursive: true }); renameSync(join(work, 'own/forked'), join(dir, 'world')); rmSync(join(dir, 'store'), { recursive: true, force: true });
  return bring('own', true, { facts: f });
}
try {
  for (const d of ['world', 'none', 'own', 'seats/world', 'seats/own']) mkdirSync(join(work, d), { recursive: true });
  const wear = BODIES ? JSON.stringify(JSON.parse(readFileSync(join(BODIES, 'bodies.json'), 'utf8'))).match(new RegExp(`"preset":"(${process.env.WEAR ?? '[^"]*kalama[^"]*'})"`))?.[1] ?? null : null; say('bodies', BODIES, wear);
  world = await bring('world', true, BODIES ? { bodies: BODIES } : {}); say('world stands', world.page); await chairAndSign().catch((e) => { say('the chair and the sign', String(e).slice(0, 500)); facts.placing = String(e).slice(0, 300); });
  const s = await people('world', wear); let b = await browser(); await open(b, 'warm-up');
  const live = await open(b, 'live', { view: true }); say('it opens on', JSON.stringify(facts.view)); must('the card goes, by the page\'s own mark', live.cardGone !== null, live); must('without a link the list is the present\'s', listed(live)?.past === false && has(live, s.m) && !has(live, s.w), live);
  const old = await open(b, 'link-before', { t: s.then, old: true }); facts.beforeListsPresent = listed(old)?.past === false; say('before the change the list is the present\'s:', facts.beforeListsPresent);
  for (const [name, how] of [['link', {}], ['link-phone', { phone: true }], ['link-slow-line', { line: true }], ['link-browser-clock-back', { back: true }]]) { const r = await open(b, name, { t: s.then, ...how }); must(`${name}: whom the page lists is who was there then, and only them`, past(r, s), r); }
  const cannot = await open(b, 'cannot-be-drawn', { t: s.then, broken: true }); must('a past that cannot be drawn opens live, and says so', listed(cannot)?.past === false && has(cannot, s.m) && cannot.cardGone !== null && said(cannot, /History for that time/), cannot);
  const never = await open(b, 'never-recorded', { t: s.then - 5 * 864e8 }); must('a moment nobody recorded opens live, and says so', listed(never)?.past === false && has(never, s.m) && never.cardGone !== null && said(never, /History for that time/), never);
  const ahead = await open(b, 'ahead', { t: Date.now() * 1000 + 864e8 }); must('a moment ahead opens live, and says so', listed(ahead)?.past === false && ahead.cardGone !== null && said(ahead, /has not happened/), ahead);
  // #10898 beside this change: a click on a thing and on a sign opens its card, in the present and at the link's moment
  for (const [name, t] of [['click-live', null], ['click-link', s.then]]) {
    const r = await open(b, name, { t, clicks: THINGS }), [chair, sign] = r.clicked ?? [];
    must(`${name}: a click on the chair opens its card`, !!chair?.card?.name && !!chair.card.line, r); must(`${name}: a click on the sign opens its card with its words`, sign?.card?.words === WORDS && sign.card.title === (t === null ? 'It says' : 'It says now'), r);
    must(`${name}: the page is where it was opened`, t === null ? listed(r)?.past === false : past(r, s), r);
  }
  // W2's case (#10871): the thing is in the opening's plan and is taken away behind the card, as it was not there then
  try {
    const hash = await newThing(), here = await open(b, 'new-thing-live', { hold: hash }), gone = await open(b, 'new-thing-link', { t: s.then, hold: hash }), planned = (r) => !!r.gate?.some((g) => g[2] && !g[3]), atCard = (r) => r.gate?.find((g) => g[3]);
    must('its file is asked for and in the plan the card waits for at a live opening, up to the time limit', here.held > 0 && planned(here) && atCard(here)?.[2] === true, here); must('the same file is in the plan as the link opens, so the case is a real one', gone.held > 0 && planned(gone), gone);
    const done = (r) => new Map(r.marks).get('card-done') - new Map(r.marks).get('initial-ready'); facts.waited = { live: done(here), link: done(gone) }; must('a link to before the thing was placed lists who was there then, and its card goes though the file never comes', past(gone, s) && planned(gone) && !!atCard(gone), gone);
  } catch (e) { say('the box', String(e).slice(0, 500)); must('the box could be placed', false, { error: String(e).slice(0, 300) }); }
  await s.stop(); await b.close(); await god?.quit().catch(() => {}); try { copyFileSync(join(world.world.dir, 'logs/worldd.log'), join(out, 'worldd.log')); } catch (e) { say('copy', String(e)); } await down();

  world = await ownClock(); say('a world with its own clock stands', world.page);
  const o = await people('own', null); b = await browser(); await open(b, 'own-warm-up'); const now = await open(b, 'own-live', { clock: true });
  const offset = facts.clock.at - facts.clock.tick * TICK_US, then = Math.round(o.then - offset); facts.own = { ...facts.own, offset, moment: then }; must('its clock is its own', then < 864e8, { then });
  const own = await open(b, 'own-link', { t: then }); must('its own clock: whom the page lists is who was there then', past(own, o), own);
  const ownOld = await open(b, 'own-link-before', { t: then, old: true }); say('before, own clock: the present\'s list', listed(ownOld)?.past === false);
  await o.stop(); await b.close(); await down();

  world = await bring('none', false); say('a world without history stands'); b = await browser(); await sleep(30_000);
  const bare = await open(b, 'no-history', { t: (Date.now() - 20_000) * 1000 }); must('a world without history opens', bare.cardGone !== null && listed(bare)?.past === false, bare); await b.close();
} catch (e) { say('FAILED', String(e.stack ?? e).slice(0, 1500)); facts.failed = String(e).slice(0, 500); code = 1; }
finally { save(); await down(); say('all down', JSON.stringify(facts.checks)); }
process.exit(code);
