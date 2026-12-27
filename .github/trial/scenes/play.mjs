// TRIAL, never merged: two scenes of a fresh Eden world with scripted Souls, seen on its page as they happen, then again
// from the world's history: a picture saved on an easel, and a rowing boat rowed over the lake.
//   node .github/trial/scenes/play.mjs easel|works|boat
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../../tools/playtest/arena/new-engine/seat.mjs';
import { clientKey, closeViewers, streamViewer } from '../../../tools/playtest/observer/new-engine/stream.mjs';
import { browsersPath, resolvePlaywright } from '../../../tools/playtest/lib/platform.mjs';
import { waitLive, watchConsole } from '../../../tools/first-day/page.mjs';
import { capture } from '../../../tools/launch-video/capture.mjs';
import { entityId } from '../../../apps/web/src/v2-engine/entity-id.ts';
import { cameraShot, historyCovering, namedShot, rangeShot } from '../../../tools/launch-video/scene.mjs';

const what = process.argv[2] ?? 'easel', dir = resolve(`.local/scene-${what}`), OUT = process.env.LOOKS_OUT ?? dir;
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), facts = [];
const say = (note, more = {}) => { const o = { at: +((Date.now() - t0) / 1000).toFixed(1), note, ...more }; facts.push(o); console.log(JSON.stringify(o).slice(0, 1800)); writeFileSync(join(OUT, 'facts.json'), JSON.stringify(facts, null, 1)); };
const brief = (a) => (a?.ok === true ? 'ok' : JSON.stringify(a).slice(0, 500));

const FLOWERS = '🟡\n　　　　🟡🟤🟡\n　🟣　　　🟡　　　🟠\n🟣🟡🟣　　🟩　　🟠🟡🟠\n　🟣　🩷　🟩　⚪　🟠\n🍃🟩🩷🟡🩷🟩⚪🟡⚪🟩🍃\n　🍃🟩🩷🟩🟩🟩⚪🟩🍃\n　　🟫🟧🟧🟧🟧🟧🟫\n　　　🟧🟧🟧🟫🟫\n　　　🟧🟧🟧🟫🟫\n　　　　🟫🟫🟫';
const EASELS = { 'street-easel-1': [62.77, -14.12, 0.6], 'street-easel-2': [61.6, -20.2, -1.1], 'street-easel-3': [81, -20.8, 0.9], 'artists-green-easel-1': [-82, -104, 0.3], 'artists-green-easel-2': [-77, -106, 0], 'artists-green-easel-3': [-66, -104, -0.3] };
/** A point of a thing's own frame in the world. */
const from = ([x, z, r], [dx, y, dz]) => [x + dx * Math.cos(r) + dz * Math.sin(r), y, z - dx * Math.sin(r) + dz * Math.cos(r)];
const view = (e, eye, at = [0, 1.15, 0.2]) => ({ eye: from(EASELS[e], eye), at: from(EASELS[e], at) });

let page, browser, viewer, turn; const seats = [];
/** The stream says no template name: a thing of the scene is the one of its kind that stands at its place when the world starts. */
const SPOTS = { ...Object.fromEntries(Object.entries(EASELS).map(([n, [x, z]]) => [n, [/easel/, x, z]])), 'land-west-lake-rowboat': [/rowing_boat/, -130, 23], 'park-see-saw': [/see_saw/, 15, 106], 'park-swings': [/swings/, 14, 99], 'park-hammock-2': [/hammock/, -19.9, 130] }, ids = new Map();
const node = (name) => {
  if (!ids.has(name)) {
    const [kind, x, z] = SPOTS[name], far = (n) => Math.hypot(n.pos[0] / 1e6 - x, n.pos[2] / 1e6 - z);
    const near = [...viewer.nodes.values()].filter((n) => kind.test(n.kind) && n.pos).sort((a, b) => far(a) - far(b))[0];
    if (!near || far(near) > 1) return null;
    ids.set(name, near.id);
  }
  return viewer.nodes.get(ids.get(name)) ?? null;
};
const go = (p, v) => p.evaluate((v) => { const s = window.__soulsEntity, c = s.camera; s.controls.target.set(...v.at); c.position.set(...v.eye); c.lookAt(...v.at); c.updateProjectionMatrix(); s.controls.update?.(); }, v);
async function open(v, more = '') {
  const c = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, locale: 'en-US' }), p = await c.newPage(), con = watchConsole(p);
  await p.goto(`${page.page}?shot=1&hour=${what === 'crowd' ? '12:00' : '13:00'}&weather=clear&eye=${v.eye.map((x) => x.toFixed(2))}&at=${v.at.map((x) => x.toFixed(2))}${more}`);
  const live = await waitLive(p, 90); await p.waitForFunction(() => window.__soulsEntity?.camera, null, { timeout: 60_000 }); await go(p, v); await sleep(6000); await go(p, v); await sleep(500);
  say('a page is open', { live, errors: con.errors.slice(0, 5) });
  return { p, con, close: () => c.close() };
}
const still = (p, name) => p.screenshot({ path: join(OUT, `${name}.jpg`), type: 'jpeg', quality: 88 });
/** The first picture after a cut to `v`, and the one after it: read in the same frame the page drew it. */
const cut = async (p, v, name) => {
  const two = await p.evaluate((v) => new Promise((done) => {
    const s = window.__soulsEntity, c = s.camera, canvas = s.renderer.domElement, out = [];
    s.controls.target.set(...v.at); c.position.set(...v.eye); c.lookAt(...v.at); c.updateProjectionMatrix(); s.controls.update?.();
    let drew = s.renderer.info.render.frame;
    const read = () => { if (s.renderer.info.render.frame === drew) return void requestAnimationFrame(read); /* the page skipped this one */ drew = s.renderer.info.render.frame; out.push(canvas.toDataURL('image/jpeg', 0.88)); if (out.length < 2) requestAnimationFrame(read); else done(out); };
    requestAnimationFrame(read); // asked for after the page's own, so it runs after the page has drawn
  }), v);
  two.forEach((d, i) => writeFileSync(join(OUT, `${name}-${i + 1}.jpg`), Buffer.from(d.split(',')[1], 'base64')));
};
/** What the page draws of a thing of the world's scene: its record in the layer, and where its object is. */
const drawn = (p, name) => p.evaluate(({ own, made }) => {
  const s = window.__soulsEntity, e = [...s.layer.model.entities.values()].find((x) => x.id === own || x.id === made); if (!e) return null;
  const d = s.layer.drawn.get(e.id), o = d?.obj ?? d?.object ?? d?.group ?? d?.root ?? null;
  return { id: e.id, def: e.def, p: e.p, state: e.state ?? null, over: s.layer.overrides?.get(e.id)?.toArray?.() ?? null, obj: o?.position?.toArray?.().map((x) => +x.toFixed(2)) ?? null, keys: d ? Object.keys(d).slice(0, 20) : null };
}, { own: node(name)?.origin ?? '', made: node(name) ? entityId(node(name).id) : '' });
const people = (p) => p.evaluate(() => { const f = window.__soulsEntity.transportFrame?.()?.entities ?? {}; return [...(window.__soulsV2?.souls?.values?.() ?? [])].map((s) => ({ name: s.name, p: f[s.entityId]?.p?.map((x) => +x.toFixed(2)) ?? null, activity: f[s.entityId]?.activity ?? null, seat: f[s.entityId]?.state?.seatHeight ?? null })); });
async function place() {
  const { take } = await import(join(process.env.LOOKS_ROOT, 'bin/line.mjs'));
  // never beside a film of the camera session on the same card: wait it out, and give the place back if one came first
  const { readdirSync, readFileSync } = await import('node:fs'), at = join(process.env.LOOKS_ROOT, 'places');
  const theirs = () => { try { return readdirSync(at).some((n) => { try { const w = JSON.parse(readFileSync(join(at, n, 'who.json'), 'utf8')); return w.card === 0 && /^cam-/.test(w.who); } catch { return false; } }); } catch { return false; } };
  for (let told = false; ;) {
    while (false) { if (!told) say('waits for the camera films'); told = true; await sleep(5000); }
    turn = await take({ who: process.env.LOOKS_LANE ?? 'l4', run: process.env.LOOKS_RUN ?? '', only: 3 }); break; turn.release(); turn = null;
  }
  process.env.LOOKS_CARD = String(turn.card); say('browser place', { card: turn.card });
}
async function start() { browsersPath(); browser = await resolvePlaywright().chromium.launch({ headless: true, channel: 'chromium', args: process.platform === 'darwin' ? ['--ignore-gpu-blocklist', '--enable-gpu', '--use-angle=metal'] : ['--no-sandbox', '--disable-dev-shm-usage', '--ignore-gpu-blocklist', '--enable-gpu', '--use-gl=angle', '--use-angle=gl-egl'] }); }
async function end() { await browser?.close().catch(() => {}); browser = null; turn?.release(); turn = null; }
async function film(name, fromMs, toMs, cam, fps, hour = '13:00', step = true) {
  const fromUs = fromMs * 1000, toUs = toMs * 1000;
  await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs, toUs, waitS: 200 });
  await place();
  try { const clip = await capture({ url: page.page, out: join(OUT, `${name}.mp4`), size: '1280x720', fps, hour, preset: 'veryfast', step, shot: cam.follow ? namedShot(cam, { fromUs, toUs }) : rangeShot(cam, { fromUs, toUs, aspect: 1280 / 720 }), log: () => {} }); say('filmed from history', { name, seconds: clip.seconds, frames: clip.pacing?.frames, errors: clip.pageErrors?.length }); }
  catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
}
const seat = async (label) => { const Name = label[0].toUpperCase() + label.slice(1), s = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label, name: Name }); seats.push(s); await s.cli('profile', 'name', Name); const j = await s.join(); s.is = j.body; say(`${Name} is in the world`, { body: !!j.body }); return s; };

async function easel() {
  const [june, ali] = [await seat('june'), await seat('ali')], id = (n) => clientKey(node(n).id);
  await viewer.until(() => node('street-easel-1') && node('street-easel-2'), 60_000) || say('no easel there', { easels: [...viewer.nodes.values()].filter((n) => /easel/.test(n.kind)).slice(0, 12).map((n) => [n.kind, n.pos, n.parent, n.name]) });
  say('the easels, as the world has them', { nodes: Object.keys(EASELS).map((n) => { const e = node(n); return e && [n, e.kind, e.fields?.[27] ?? null, e.origin, e.texts ?? null]; }) });
  const walked = await Promise.all([june.cli('act', `walk:${id('street-easel-1')}`, '--wait'), ali.cli('act', `walk:${id('street-easel-2')}`, '--wait')]);
  say('both stand at their easel', { answers: walked.map(brief) });
  await place(); await start();
  const side = view('street-easel-1', [1.9, 1.75, 1.7]), a = await open(side);
  await still(a.p, 'live-0-before'); say('before', { page: await drawn(a.p, 'street-easel-1') });
  const from0 = Date.now(), save = june.cli('act', `paint:${id('street-easel-1')}`, `picture=${FLOWERS}`, 'title=Five Flowers in a Pot', '--wait'); let done = 0;
  void save.then((r) => { done = Date.now(); say('June has painted', { answer: brief(r) }); });
  let shown = null;
  for (let k = 1; k < 90; k++) {
    await still(a.p, `live-${String(k).padStart(2, '0')}`);
    const t = node('street-easel-1')?.texts ?? {}, saved = Object.values(t).some((x) => x?.includes('🟤')), d = await drawn(a.p, 'street-easel-1');
    if (saved && !shown) { shown = Date.now(); say('the world has it', { frame: k, page: d }); }
    if (done && Date.now() - done > 6000) break;
    await sleep(700);
  }
  const to = Date.now(); say('after', { texts: node('street-easel-1')?.texts, page: await drawn(a.p, 'street-easel-1') });
  say('Ali paints', { answer: brief(await ali.cli('act', `paint:${id('street-easel-2')}`, 'picture=One red square on a black field', 'title=Signal', '--wait')) });
  say('both step away', { answers: (await Promise.all([june.cli('act', 'walk:70,-8', '--wait'), ali.cli('act', 'walk:66,-24', '--wait')])).map(brief) });
  await sleep(2000);
  const late = await open(side);
  for (const [n, p] of [['stayed', a.p], ['late', late.p]]) for (const e of ['street-easel-1', 'street-easel-2', 'street-easel-3']) { await go(p, view(e, [0.45, 1.4, 1.05])); await sleep(1500); await still(p, `front-${e}-${n}`); say(`${e}, ${n}`, { page: await drawn(p, e) }); }
  await late.close(); await a.close(); await end();
  await film('easel-save', to - 14_000, to, { fixed: { position: side.eye, target: side.at, fov: 45 } }, 10);
  return from0;
}

/** Works of every sort on one easel, one after another, and the scene's other signs as they stand. */
async function works() {
  const ali = await seat('ali'), E = 'street-easel-1';
  if (!await viewer.until(() => node(E), 60_000)) say('no easel there');
  const id = clientKey(node(E).id); say('Ali stands there', { answer: brief(await ali.cli('act', `walk:${id}`, '--wait')) });
  await place(); await start(); const front = view(E, [1.15, 1.35, 0.95]), a = await open(front);
  await still(a.p, 'work-0-empty'); say('empty', { page: await drawn(a.p, E) });
  const WORKS = [['long', 'A pond at dawn, mist lying over the water, two herons in the reeds on the left and a third one far out where the light comes through. '.repeat(3).trim(), 'The Pond Before Anybody Else Was Awake, Painted from the Jetty on a Cold Morning in Late November'],
    ['foreign', '池のほとり、春の朝。\nпруд на рассвете\nبركة عند الفجر', 'Drei Sprachen'], ['cat', ' /\\_/\\\n( o.o )\n > ^ <', 'Cat'],
    ['address', 'https://elsewhere.example/x.png', 'An address'], ['markup', '<img src=/x.png onerror=alert(1)> <b>bold</b>', '<i>T</i>'], ['flowers', FLOWERS, 'Five Flowers in a Pot'], ['changed', FLOWERS.replaceAll('🟡', '🔵').replaceAll('🟣', '🔴'), 'Five Flowers, Again']];
  for (const [name, picture, title] of WORKS) {
    const answer = brief(await ali.cli('act', `paint:${id}`, `picture=${picture}`, `title=${title}`, '--wait')); await sleep(2500);
    await go(a.p, front); await sleep(400); await still(a.p, `work-${name}`); say(name, { answer, texts: node(E)?.texts, page: (await drawn(a.p, E))?.state });
  }
  const asked = await a.p.evaluate(() => performance.getEntriesByType('resource').map((r) => r.name).filter((n) => /elsewhere|x\.png/.test(n))); say('addresses the page asked for out of a work', { asked });
  // the layer's own copy of each sign, looked at from its front
  const SIGNS = [['signpost', 64.92, 3.02, 3.14], ['banner', 52.35, 3.25, 0], ['chalkboard', 66.2, 25.6, -1.57], ['easel-beside', 61.6, -20.2, -1.1]];
  for (const [name, x, z, r] of SIGNS) { const at = [x, z, r]; await go(a.p, { eye: from(at, [0.4, 1.8, 3.4]), at: from(at, [0, 1.3, 0]) }); await sleep(2500); await still(a.p, `sign-${name}`); }
  await a.close(); await end();
}

async function boat() {
  const NAME = 'land-west-lake-rowboat', sol = await seat('sol');
  if (!await viewer.until(() => node(NAME), 60_000)) say('no boat there', { boats: [...viewer.nodes.values()].filter((n) => /boat/.test(n.kind)).slice(0, 12).map((n) => [n.kind, n.pos, n.parent, n.name]) }); const b = clientKey(node(NAME).id);
  say('Sol gets in', { walk: brief(await sol.cli('act', 'walk:-120,26', '--wait')), more: brief(await sol.cli('act', `walk:${b}`, 'gait=run', '--wait')) });
  let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt'); say('at the oars', { answer: brief(on) });
  const { courseAt } = await import('replica'), world = () => { const n = node(NAME); if (!n?.course) return n?.pos.map((x) => x / 1e6); return Array.from(courseAt(n.course, BigInt(Date.now()) * 1000n)).slice(0, 3).map((x) => +(Number(x) / 1e6).toFixed(2)); };
  say('the boat, as the world has it', { p: world() });
  await place(); await start();
  // the shore and the way over the lake in one fixed picture, and a close one that goes along
  const shore = { eye: [-108, 8, 40], at: [-133, 0, 4] }, a = await open(shore), c = await open({ eye: [-126, 2.4, 27], at: [-130, 0.3, 23] });
  await still(a.p, 'shore-00'); await still(c.p, 'close-00'); say('moored', { world: world(), page: await drawn(a.p, NAME), people: await people(a.p) });
  const t1 = Date.now(); say('Sol rows', { answer: brief(await sol.cli('act', `carrier:steer:${b}`, 'x=-140', 'z=-37')) });
  for (let k = 1; k <= 22; k++) {
    const who = (await people(a.p)).find((s) => s.name === 'Sol'), p = who?.p ?? [-130, 0, 23];
    await go(c.p, { eye: [p[0] + 4.5, 2.6, p[2] + 3.5], at: [p[0], 0.4, p[2]] }); await sleep(250);
    await Promise.all([still(a.p, `shore-${String(k).padStart(2, '0')}`), still(c.p, `close-${String(k).padStart(2, '0')}`)]);
    say(`crossing ${k}`, { world: world(), sol: who, page: await drawn(a.p, NAME) }); await sleep(1300);
    if (k === 6 || k === 12 || k === 18) { // away for three seconds, then a cut to where the rider is now
      await go(c.p, { eye: [60, 20, 0], at: [80, 0, -10] }); await sleep(3000);
      const q = (await people(c.p)).find((s) => s.name === 'Sol')?.p ?? p;
      await cut(c.p, { eye: [q[0] + 6, 3, q[2] + 5], at: [q[0], 0.4, q[2]] }, `cut-${k}`);
    }
  }
  const t2 = Date.now(); await a.close(); await c.close(); await end();
  await film('boat-shore', t1 - 1000, Math.min(t2, t1 + 24_000), { fixed: { position: shore.eye, target: shore.at, fov: 50 } }, 10);
}
/** The moment a boat casts off, every picture the live page draws: where the hull and its rider are drawn; then one film of it. */
async function castoff() {
  const NAME = 'land-west-lake-rowboat', sol = await seat('sol');
  await viewer.until(() => node(NAME), 60_000); const b = clientKey(node(NAME).id), near = { eye: [-124, 4.5, 28], at: [-132, -1, 12] };
  await sol.cli('act', 'walk:-120,26', '--wait'); await sol.cli('act', `walk:${b}`, 'gait=run', '--wait');
  await place(); await start(); const a = await open(near);
  const own = node(NAME).origin ?? '', made = entityId(node(NAME).id);
  await a.p.evaluate(({ own, made }) => {
    const s = window.__soulsEntity, id = [...s.layer.model.entities.values()].find((x) => x.id === own || x.id === made).id;
    let root = s.layer.group; while (root.parent) root = root.parent;
    const rec = window.__rec = { rows: [], stop: false }; let drew = -1;
    const step = () => {
      if (rec.stop) return; requestAnimationFrame(step);
      if (s.renderer.info.render.frame === drew) return; drew = s.renderer.info.render.frame;
      const sol = [...(window.__soulsV2?.souls?.values?.() ?? [])].find((x) => x.name === 'Sol'), h = s.layer.drawn.get(id)?.obj, r = sol && root.getObjectByName(sol.entityId), v = r && r.position.clone(), over = s.layer.overrides?.get(id);
      if (r) { r.updateWorldMatrix(true, false); v.setFromMatrixPosition(r.matrixWorld); }
      const frame = s.transportFrame?.()?.entities?.[sol?.entityId];
      rec.rows.push([+performance.now().toFixed(0), h && [h.position.x, h.position.z, h.rotation.y].map((x) => +x.toFixed(3)), v && [v.x, v.z].map((x) => +x.toFixed(3)), over ? 1 : 0, frame?.activity ?? null, frame?.state?.seatIn ? 1 : 0]);
    };
    requestAnimationFrame(step);
  }, { own, made });
  let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt'); say('at the oars', { answer: brief(on) });
  await sleep(6000); const t1 = Date.now(); say('Sol rows', { answer: brief(await sol.cli('act', `carrier:steer:${b}`, 'x=-140', 'z=-37')) }); await sleep(20_000);
  const { rows } = await a.p.evaluate(() => { const r = window.__rec; r.stop = true; return r; }), cast = rows.findIndex((r) => r[3]);
  writeFileSync(join(OUT, 'rows.json'), JSON.stringify(rows));
  const most = [0, 0]; for (let k = 1; k < rows.length; k++) for (const w of [1, 2]) { const p = rows[k - 1][w], q = rows[k][w]; if (p && q && rows[k - 1][5]) most[w - 1] = Math.max(most[w - 1], Math.hypot(q[0] - p[0], q[1] - p[1])); }
  say('casting off', { pictures: rows.length, cast, around: rows.slice(Math.max(0, cast - 4), cast + 6), mostHullMovesInOnePicture: +most[0].toFixed(3), mostSolMoves: +most[1].toFixed(3) });
  await a.close(); await end();
  // from well before, so that the boat has drifted on the film's own page too
  await film('boat-near', t1 - 14_000, t1 + 11_000, { fixed: { position: near.eye, target: near.at, fov: 50 } }, 24);
  await film('boat-follow', t1 - 14_000, t1 + 10_000, { follow: sol.is }, 24);
}
/** Moves at a point of a thing that no moving part carries, one after another on a clear lawn, each filmed from the side out of the world's history; and a wind chime heard. */
async function hands() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs');
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }), mia = await seat('mia'); let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  const Z = 60, THINGS = { floor_lamp: -8, rug: -4.5, round_table: -1, counter: 2.5, lamp_post: 5.5, wind_chime: 8, pendant: 11, quilling_board: 14, rowing_punt: 21 }, names = Object.keys(THINGS);
  say('the creator places them', { answer: brief(await god('batch', JSON.stringify(names.map((k, i) => ({ op: 'place', name: i + 1, kind: `eden:${k}`, in: ground, at: [THINGS[k], 0, Z], yaw: 0 }))))) });
  const at = (k) => [...viewer.nodes.values()].find((n) => n.kind.startsWith(`eden:${k}`) && n.pos && Math.hypot(n.pos[0] / 1e6 - THINGS[k], n.pos[2] / 1e6 - Z) < 0.5);
  if (!await viewer.until(() => names.every(at), 30_000)) say('not all are there', { there: names.filter(at) });
  const side = { eye: [2.1, 1.5, 0.6], at: [0, 0.95, 0.35] };
  const DO = [['lamp-press', 'floor_lamp', 'switch_on', [0, 0.45], side], ['rug-slide', 'rug', 'nudge', null, { eye: [-1, 1.4, 2.7], at: [-0.9, 0.7, 0] }], ['rug-tug', 'rug', 'straighten', null, { eye: [-1, 1.4, 2.7], at: [-0.9, 0.7, 0] }],
    ['table-slide', 'round_table', 'wipe', null, { eye: [2.4, 1.5, 0.7], at: [0, 0.9, 0.5] }], ['counter-slide', 'counter', 'wipe', null, { eye: [2.6, 1.7, 0.9], at: [0, 0.95, 0.5] }],
    ['post-swing', 'lamp_post', 'swing_round', [0, 0.5], side], ['pendant-press-high', 'pendant', 'switch_on', [0, 0.45], { eye: [2.6, 1.8, 0.8], at: [0, 1.3, 0.35] }], ['board-press-far', 'quilling_board', 'roll_red', null, { eye: [2.4, 1.4, 0.5], at: [0, 0.8, 0.6] }],
    ['lamp-press-close', 'floor_lamp', 'switch_off', [0, 0.45], { eye: [1, 1.45, 0.75], at: [0, 1.15, 0.15] }], ['table-slide-close', 'round_table', 'wipe', null, { eye: [1.2, 1.35, 0.6], at: [0, 0.9, 0.45] }], ['chime-press', 'wind_chime', 'ring', null, side]], cuts = [];
  for (const [name, k, form, stand, cam] of DO) {
    if (stand) say(`to the ${k}`, { answer: brief(await mia.cli('act', `walk:${THINGS[k] + stand[0]},${Z + stand[1]}`, '--wait')) });
    else await mia.cli('act', `walk:${THINGS[k] + (k === 'rug' ? -1.3 : 0)},${Z + (k === 'rug' ? 0 : 1)}`, '--wait');
    await sleep(700); const t = Date.now(), answer = brief(await mia.cli('act', `${form}:${clientKey(at(k).id)}`, ...(form === 'roll_red' ? ['turns=1'] : []), '--wait')); await sleep(600);
    say(name, { answer, took: Date.now() - t }); const V = (v) => [v[0] + THINGS[k], v[1], v[2] + Z]; cuts.push([name, t, Math.min(Date.now(), t + 7000), { fixed: { position: V(cam.eye), target: V(cam.at), fov: 45 } }]);
  }
  await god.quit(); await sleep(4000);
  for (const [name, from, to, cam] of cuts) await film(name, from, to, cam, 12);
  // live, with the page's own sound: it is rung every 5 s while the page is recorded, and the clip's sidecar says from which tick it runs
  const cam = cuts.at(-1)[3], seconds = 16; await place(); let on = true; const rung = [];
  const ringing = (async () => { while (on) { const sent = Date.now(), a = await mia.cli('act', `ring:${clientKey(at('wind_chime').id)}`, '--wait'); rung.push({ sent, ended: Date.now(), answer: brief(a) }); await sleep(3000); } })();
  try { const clip = await capture({ url: page.page, out: join(OUT, 'chime-live.mp4'), size: '1280x720', fps: 30, seconds, hour: '13:00', preset: 'veryfast', shot: cameraShot(cam, seconds, 1280 / 720), log: () => {} }); say('heard live', { ended: Date.now(), seconds: clip.seconds, audio: clip.pacing?.audio, errors: clip.pageErrors }); }
  catch (e) { say('not heard', { why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
  on = false; await ringing; say('rung', { rung });
  // does a rider sit in the punt, as its entry says
  const boat = at('rowing_punt'), row = Date.now(); say('into the punt', { answer: brief(await mia.cli('act', `row:${clientKey(boat.id)}`, '--wait')) }); await sleep(5000);
  say('in the punt', { mia: viewer.bodies().filter((b) => b.parent === boat.id || b.parent === clientKey(boat.id)) }); const X = THINGS.rowing_punt;
  await film('punt', Date.now() - 9000, Date.now() - 500, { fixed: { position: [X + 1.5, 1.7, Z + 4], target: [X, 0.7, Z], fov: 45 } }, 12);
}
/** The cast-off with the page's own Follow on the rower, live at real speed; beside it what the page draws, picture by picture. */
async function follow() {
  const NAME = 'land-west-lake-rowboat', sol = await seat('sol');
  await viewer.until(() => node(NAME), 60_000); const b = clientKey(node(NAME).id), own = node(NAME).origin ?? '', made = entityId(node(NAME).id);
  await sol.cli('act', 'walk:-120,26', '--wait'); await sol.cli('act', `walk:${b}`, 'gait=run', '--wait');
  let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt'); say('at the oars', { answer: brief(on) });
  await place(); await start(); const a = await open({ eye: [-124, 4.5, 28], at: [-132, -1, 12] }), id = await a.p.evaluate(() => [...(window.__soulsV2?.souls ?? new Map())].find(([, x]) => x.name === 'Sol')?.[0] ?? null); await a.close(); await end();
  say('Sol on the page', { id }); let seen = null; await place();
  try {
    const clip = await capture({ url: page.page, out: join(OUT, 'follow-live.mp4'), size: '1280x720', fps: 30, seconds: 26, settle: 20, hour: '13:00', preset: 'veryfast', follow: id, log: (m) => say('capture', { m: String(m).slice(0, 200) }), onPlay: (p) => {
      p.evaluate(({ own, made }) => {
        const s = window.__soulsEntity, rec = window.__rec = { rows: [] }; if (!s) { rec.none = true; return; }
        const boat = [...s.layer.model.entities.values()].find((x) => x.id === own || x.id === made)?.id; let drew = -1, root = s.layer.group; while (root.parent) root = root.parent;
        const step = () => { requestAnimationFrame(step); if (s.renderer.info.render.frame === drew) return; drew = s.renderer.info.render.frame;
          const sol = [...(window.__soulsV2?.souls?.values?.() ?? [])].find((x) => x.name === 'Sol'), h = s.layer.drawn.get(boat)?.obj, r = sol && root.getObjectByName(sol.entityId), v = r && r.position.clone(); if (r) { r.updateWorldMatrix(true, false); v.setFromMatrixPosition(r.matrixWorld); }
          const c = s.camera.position, f = (x) => +x.toFixed(3); rec.rows.push([f(performance.now()), h && [h.position.x, h.position.z, h.rotation.y].map(f), v && [v.x, v.y, v.z].map(f), [c.x, c.y, c.z].map(f), s.renderer.domElement.dataset.cameraShot ?? null]); };
        requestAnimationFrame(step);
      }, { own, made }).catch((e) => say('no numbers', { why: String(e).slice(0, 200) }));
      setTimeout(() => { sol.cli('act', `carrier:steer:${b}`, 'x=-140', 'z=-37').then((x) => say('Sol rows', { answer: brief(x) })); }, 5000);
      setTimeout(() => { p.evaluate(() => window.__rec).then((r) => { seen = r; }).catch(() => {}); }, 24_000);
    } });
    say('Follow, live', { seconds: clip.seconds, frames: clip.pacing?.frames, fps: clip.pacing?.fps, errors: clip.pageErrors });
  } catch (e) { say('not filmed', { why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
  writeFileSync(join(OUT, 'follow-rows.json'), JSON.stringify(seen)); say('numbers', { rows: seen?.rows?.length ?? null, shots: [...new Set((seen?.rows ?? []).map((r) => r[4]))] });
}
/** Somebody sits down on a see-saw's low end and gets up again (#11149), in Follow as it happens, with where each picture has the body and the camera; then from the side, close. */
async function seesaw() {
  const NAME = 'park-see-saw', sol = await seat('sol'); await viewer.until(() => node(NAME), 60_000); const b = clientKey(node(NAME).id), when = {};
  say('Sol goes there', { answer: brief(await sol.cli('act', 'walk:15,103.6', '--wait')) });
  await place(); await start(); const a = await open({ eye: [18.5, 1.6, 104], at: [15, 0.6, 104.6] }), id = await a.p.evaluate(() => [...(window.__soulsV2?.souls ?? new Map())].find(([, x]) => x.name === 'Sol')?.[0] ?? null); await a.close(); await end();
  let seen = null; await place();
  try {
    const clip = await capture({ url: page.page, out: join(OUT, 'follow-live.mp4'), size: '1280x720', fps: 30, seconds: 24, settle: 20, hour: '13:00', preset: 'veryfast', follow: id, log: (m) => say('capture', { m: String(m).slice(0, 200) }), onPlay: (p) => {
      p.evaluate(() => {
        const s = window.__soulsEntity, rec = window.__rec = { rows: [] }; if (!s) { rec.none = true; return; }
        let drew = -1, root = s.layer.group; while (root.parent) root = root.parent;
        const step = () => { requestAnimationFrame(step); if (s.renderer.info.render.frame === drew) return; drew = s.renderer.info.render.frame;
          const sol = [...(window.__soulsV2?.souls?.values?.() ?? [])].find((x) => x.name === 'Sol'), r = sol && root.getObjectByName(sol.entityId), v = r && r.position.clone(); if (r) { r.updateWorldMatrix(true, false); v.setFromMatrixPosition(r.matrixWorld); }
          const c = s.camera.position, t = s.controls.target, f = (x) => +x.toFixed(4); rec.rows.push([f(performance.now()), v && [v.x, v.y, v.z].map(f), [c.x, c.y, c.z].map(f), [t.x, t.y, t.z].map(f), s.renderer.domElement.dataset.cameraShot ?? null]); };
        requestAnimationFrame(step);
      }).catch((e) => say('no numbers', { why: String(e).slice(0, 200) }));
      setTimeout(() => { when.sit = Date.now(); sol.cli('act', `ride:${b}`, 'place=end_1', '--wait').then((x) => { when.sat = Date.now(); say('Sol sits down', { answer: brief(x) }); }); }, 3000);
      setTimeout(() => { when.up = Date.now(); sol.cli('act', `get_off:${b}`, '--wait').then((x) => { when.off = Date.now(); say('Sol gets up', { answer: brief(x) }); }); }, 13_000);
      setTimeout(() => { p.evaluate(() => window.__rec).then((r) => { seen = r; }).catch(() => {}); }, 22_500);
    } });
    say('Follow, live', { seconds: clip.seconds, frames: clip.pacing?.frames, fps: clip.pacing?.fps, errors: clip.pageErrors });
  } catch (e) { say('not filmed', { why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
  writeFileSync(join(OUT, 'follow-rows.json'), JSON.stringify(seen));
  const rows = (seen?.rows ?? []).filter((r) => r[1]), step = (k) => rows.reduce((m, r, i) => { const d = i ? Math.hypot(...r[k].map((x, j) => x - rows[i - 1][k][j])) : 0; return d > m.mm / 1000 ? { mm: Math.round(d * 1000), row: i, ms: Math.round(r[0] - rows[i - 1][0]) } : m; }, { mm: 0 });
  say('the most between two pictures', { rows: rows.length, body: step(1), camera: step(2), looksAt: step(3), shots: [...new Set(rows.map((r) => r[4]))] });
  /* a world in which nobody moves writes no more history: a walk after the take closes it */ await sleep(1500); await sol.cli('act', 'walk:15,99', '--wait'); await sleep(4000); const cam = { fixed: { position: [18.2, 1.3, 103.4], target: [15, 0.6, 104.4], fov: 40 } };
  if (when.sit) await film('side-sits', when.sit + 500, when.sit + 7500, cam, 30); if (when.up) await film('side-gets-up', when.up - 500, when.up + 5000, cam, 30);
}
/** Two on a swing set (#11134), a tall Soul and a small one who gets on while the other swings; the tall one gets off again. In Follow as it happens, then from the front and the side. */
async function swing() {
  const NAME = 'park-swings', bo = await seat('bo'), mia = await seat('mia'), ali = await seat('ali'), when = {}; await viewer.until(() => node(NAME), 60_000); const b = clientKey(node(NAME).id);
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(bo, 'bo', { frame: 'fem', height: 1.95, hair: 'bob', hair1: 'auburn', top1: 'navy', bottom1: 'denim' }); await look(mia, 'mia', { height: 1.5, hair: 'short', top1: 'red' });
  const H = 'park-hammock-2'; await viewer.until(() => node(H), 30_000); const h = clientKey(node(H).id); void ali.cli('act', 'walk:-18.6,130', 'gait=run', '--wait').then(async (r) => { let a = r; for (let i = 0; i < 6 && a?.stillRunning; i++) a = await ali.cli('receipt'); say('ali is at the hammock', { answer: brief(a) }); when.lie = Date.now(); say('ali lies', { answer: brief(await ali.cli('act', `lie:${h}`, '--wait')) }); await sleep(9000); when.sway = Date.now(); say('ali swings it', { answer: brief(await ali.cli('act', `swing:${h}`, '--wait')) }); });
  say('they go there', { answers: (await Promise.all([bo.cli('act', 'walk:13.3,101', '--wait'), mia.cli('act', 'walk:16.6,101.4', '--wait')])).map(brief) });
  await place(); await start(); const a = await open({ eye: [17.5, 1.7, 102.5], at: [14, 1, 99] }), id = await a.p.evaluate(() => [...(window.__soulsV2?.souls ?? new Map())].find(([, x]) => x.name === 'Bo')?.[0] ?? null); await still(a.p, 'empty'); await a.close(); await end();
  const act = (s, k, ...x) => { when[k] = Date.now(); s.cli('act', ...x, '--wait').then((r) => say(k, { took: Date.now() - when[k], answer: brief(r) })); };
  await place();
  try {
    const clip = await capture({ url: page.page, out: join(OUT, 'follow-live.mp4'), size: '1280x720', fps: 30, seconds: 32, settle: 20, hour: '13:00', preset: 'veryfast', follow: id, log: (m) => say('capture', { m: String(m).slice(0, 200) }), onPlay: () => {
      setTimeout(() => act(bo, 'bo sits', `swing:${b}`, 'place=swing_1'), 2000); setTimeout(() => act(mia, 'mia sits', `swing:${b}`, 'place=swing_2'), 11_000); setTimeout(() => act(bo, 'bo gets off', `get_off:${b}`), 23_000);
    } });
    say('Follow, live', { seconds: clip.seconds, frames: clip.pacing?.frames, fps: clip.pacing?.fps, errors: clip.pageErrors });
  } catch (e) { say('not filmed', { why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
  await sleep(1500); await bo.cli('act', 'walk:10,103', '--wait'); await sleep(4000); if (!when['bo sits']) return; const from = when['bo sits'] + 1500, to = (when['bo gets off'] ?? from + 21_000) + 4500;
  await film('hands-close', when['mia sits'] - 4000, when['mia sits'] + 5000, { fixed: { position: [11.4, 1.7, 101.2], target: [13.3, 1.1, 99.2], fov: 34 } }, 30);
  if (when.lie) { const cam = { fixed: { position: [-19.2, 1.9, 134.3], target: [-19.9, 0.8, 130], fov: 38 } }; for (let i = 0; i < 30 && !when.sway; i++) await sleep(1000); await film('hammock', when.lie + 500, (when.sway ?? when.lie + 8000) + 6000, cam, 30); }
  await film('side', from, to, { fixed: { position: [19.6, 1.5, 99.6], target: [13.6, 1.05, 99.2], fov: 38 } }, 30);
  await film('front', from, to, { fixed: { position: [14.6, 1.5, 105], target: [14, 1.15, 99], fov: 38 } }, 30);
  
}
/** A crowd of seeded Souls that walk among the things of the middle (signed in as tools/bench/capacity/page does), at noon, under a camera that keeps moving. */
async function crowd() {
  const wire = await import('replica'), { createHash } = await import('node:crypto'), { readFileSync } = await import('node:fs'), W = page.world;
  const own = readFileSync(join(W.dir, 'world/tokens'), 'utf8').trim(), tokens = readFileSync(join(W.dir, 'world/souls.tokens'), 'utf8').trim().split('\n');
  writeFileSync(join(W.dir, 'world/tokens'), [own, ...tokens.map((t) => `${t.slice(0, t.lastIndexOf('.'))} ${createHash('sha256').update(t).digest('hex')}`)].filter(Boolean).join('\n') + '\n'); await sleep(5000);
  let targets = [];
  const scope = Buffer.from(JSON.parse(readFileSync(join(W.dir, 'world/world.json'), 'utf8')).souls_scope, 'hex'), count = { on: 0, ended: 0, refused: 0 }, stops = [];
  for (const token of tokens) {
    const counter = BigInt(/^soul-[0-9a-f]+-(\d+)\./.exec(token)[1]); let ws, seq = 0n, step, timer, on = true, signed = false;
    const walk = () => { if (!on || ws.readyState !== 1) return; if (!targets.length) return again(500); ws.send(wire.wireIntent(scope, counter, 'world:walk', ++seq, new Uint8Array(), BigInt(Number.MAX_SAFE_INTEGER), targets[Math.floor(Math.random() * targets.length)])); again(90_000); };
    const again = (ms) => { clearTimeout(timer); timer = setTimeout(walk, ms); };
    const begin = () => { ws = new WebSocket(W.gateway); ws.binaryType = 'arraybuffer'; step = 'hello'; ws.onopen = () => ws.send(wire.wireHello());
      ws.onmessage = (m) => { if (step === 'hello') { ws.send(wire.wireSignIn(token, new Uint8Array(), undefined)); step = 'outcome'; return; }
        if (typeof m.data === 'string' || !m.data.byteLength) return; const f = wire.wireFrame(new Uint8Array(m.data)).split(' ');
        if (f[0] === 'outcome' && step === 'outcome') { step = 'on'; if (!signed) { signed = true; count.on++; } again(Math.random() * 3000); return; }
        if (f[0] !== 'answer' || f[1] !== String(seq)) return; if (f[3] === '2') count.refused++; else if (f[3] === '1') count.ended++; else if (f[3] !== '4') return; again(Math.random() * 3000); };
      ws.onclose = () => { clearTimeout(timer); if (on) timer = setTimeout(begin, 1000 + Math.random() * 3000); }; };
    begin(); stops.push(() => { on = false; clearTimeout(timer); ws.close(); });
  }
  // the Souls are seeded in a row along x round 0,0, 2 m apart: everybody walks to the things round it, and from one to the next (as tools/bench/capacity/page does)
  const where = new Map(JSON.parse(readFileSync(join(W.dir, 'genesis.facts.json'), 'utf8')).things.filter((t) => t.parent === null).map((t) => [t.id, t.world]));
  const things = [...viewer.nodes.values()].flatMap((n) => { const w = where.get(n.origin); return w ? [{ id: clientKey(n.id), kind: n.kind, x: w[0] / 1000, y: w[1] / 1000, z: w[2] / 1000 }] : []; }), C = [-2, 0, 3], R = 14.5, list = things.filter((t) => { const r = Math.hypot(t.x, t.z); return r > 0.5 && r < R + 0.2; });
  targets = list.map((t) => t.id); say('they gather', { nodes: viewer.nodes.size, placed: things.length, within: R, targets: targets.length, what: list.slice(0, 20).map((t) => [t.kind, +t.x.toFixed(1), +t.y.toFixed(1), +t.z.toFixed(1)]) }); if (targets.length < 2) throw new Error('nothing to walk to');
  for (const t = Date.now(); count.ended < 0.95 * tokens.length && Date.now() - t < 200_000;) await sleep(2000);
  const kinds = {}; for (const n of viewer.nodes.values()) if (n.soul || /^souls:|walker|body/.test(n.kind)) kinds[n.kind] = (kinds[n.kind] ?? 0) + 1;
  await sleep(10_000); say('the crowd walks', { souls: tokens.length, ...count, kinds });
  // away from the crowd, round to it in half a second, along it, away and back again
  const at = (x, y, z) => [C[0] + x, C[1] + y, C[2] + z], P = (t, position, target) => ({ at: t, position: at(...position), target: at(...target), fov: 55 });
  const path = [P(0, [0, 3, 17], [0, 2, 60]), P(0.8, [0, 3, 17], [0, 2, 60]), P(1.3, [0, 3, 17], [0, 1, 0]), P(3, [-9, 2.6, 11], [2, 1, 0]), P(5, [-13, 2.4, -3], [0, 1, 0]), P(5.4, [-13, 2.4, -3], [-60, 2, 0]), P(6, [-13, 2.4, -3], [-60, 2, 0]), P(6.4, [-13, 2.4, -3], [0, 1, 0]), P(8.2, [-6, 2.4, -9], [3, 1, 2]), P(10, [4, 2.4, -10], [0, 1, 4])];
  await place(); await start(); const v = { eye: at(0, 3, 17), at: at(0, 2, 60) }, a = await open(v), towards = { eye: at(0, 3, 17), at: at(0, 1, 0) }; { const l = await people(a.p); say('on the page', { people: l.length, within18m: l.filter((x) => x.p && Math.hypot(x.p[0], x.p[2]) < 18).length, some: l.slice(0, 5) }); }
  for (let k = 0; k < 4; k++) { await go(a.p, v); await sleep(3500); await go(a.p, towards); await sleep(60); await still(a.p, `crowd-cut-${k}`); await sleep(1200); await still(a.p, `crowd-late-${k}`); }
  // every picture under the moving camera: how far each Soul in view is drawn (its hips) from where the page's own record has it then
  try {
  const seen = await a.p.evaluate((path) => new Promise((done) => {
    const s = window.__soulsEntity, c = s.camera, rows = []; let root = s.layer.group, drew = s.renderer.info.render.frame, pic = 0; while (root.parent) root = root.parent; const t0 = performance.now(), lerp = (a, b, u) => a.map((x, i) => x + (b[i] - x) * u);
    const hips = new Map(), bone = (e) => { let b = hips.get(e); const o = root.getObjectByName(e); if (!o) return null; if (!b || !b.parent) { b = null; o.traverse((x) => { if (!b && x.isSkinnedMesh) b = x.skeleton.bones[0]; }); if (b) hips.set(e, b); } return b; };
    const step = () => {
      const t = (performance.now() - t0) / 1000; if (t > 40) return done(rows); requestAnimationFrame(step);
      if (s.renderer.info.render.frame !== drew) { drew = s.renderer.info.render.frame; pic++;
        const f = s.transportFrame?.()?.entities ?? {}, off = []; let inView = 0, none = 0;
        for (const x of window.__soulsV2.souls.values()) { const p = f[x.entityId]?.p; if (!p) continue; const v = c.position.clone().set(p[0], p[1] + 1, p[2]), d = v.distanceTo(c.position); v.project(c); if (Math.abs(v.x) > 1 || Math.abs(v.y) > 1 || v.z > 1 || d > 60) continue; inView++; const b = bone(x.entityId); if (!b) { none++; continue; } const e = b.matrixWorld.elements; off.push(Math.hypot(e[12] - p[0], e[14] - p[2])); }
        off.sort((x, y) => y - x); rows.push([+t.toFixed(3), inView, none, +(off[0] ?? 0).toFixed(3), +(off[off.length >> 1] ?? 0).toFixed(3)]); }
      const w = t % 10, k = Math.max(1, path.findIndex((q) => q.at > w)), A = path[k - 1], B = path[k] ?? A, u = B === A ? 1 : (w - A.at) / (B.at - A.at), e = u * u * (3 - 2 * u), T = lerp(A.target, B.target, e);
      s.controls.target.set(...T); c.position.set(...lerp(A.position, B.position, e)); c.lookAt(...T); c.updateMatrixWorld();
    };
    requestAnimationFrame(step);
  }), path);
  writeFileSync(join(OUT, 'crowd-rows.json'), JSON.stringify(seen)); const inV = seen.filter((r) => r[1]);
  say('under a moving camera', { pictures: seen.length, withPeople: inV.length, mostInView: Math.max(0, ...seen.map((r) => r[1])), notDrawn: Math.max(0, ...inV.map((r) => r[2])), farthestOff: Math.max(0, ...inV.map((r) => r[3])), over60cm: inV.filter((r) => r[3] > 0.6).length, errors: a.con.errors.slice(0, 3).map((x) => String(x).slice(0, 60)) });
  } catch (e) { say('not measured', { why: String(e).slice(0, 300) }); }
  const to = Date.now() - 2000; await a.close(); await end(); stops.forEach((f) => f());
  await film('crowd-moving', to - 10_000, to, { path }, 60, '12:00');
}

/** Three things a viewer sees, each filmed at 60 pictures a second: a picture painted, a boat rowed off, hands at a lamp and a table. */
async function gene() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs');
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }); let ground = null;
  const [june, sol, mia] = [await seat('june'), await seat('sol'), await seat('mia')], E = 'street-easel-1', BOAT = 'land-west-lake-rowboat', cuts = [], cut3 = (name, from, to, cam) => cuts.push([name, from, to, cam]);
  await viewer.until(() => node(E) && node(BOAT), 60_000); const e = clientKey(node(E).id), b = clientKey(node(BOAT).id);
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  const Z = 60, X = { floor_lamp: -8, round_table: -4 }; say('the creator places them', { answer: brief(await god('batch', JSON.stringify(Object.keys(X).map((k, i) => ({ op: 'place', name: i + 1, kind: `eden:${k}`, in: ground, at: [X[k], 0, Z], yaw: 0 }))))) }); await god.quit();
  const at = (k) => clientKey([...viewer.nodes.values()].find((n) => n.kind.startsWith(`eden:${k}`) && n.pos && Math.hypot(n.pos[0] / 1e6 - X[k], n.pos[2] / 1e6 - Z) < 0.5).id);
  // the easel
  say('June at the easel', { answer: brief(await june.cli('act', `walk:${e}`, '--wait')) });
  let t = Date.now(); say('June has painted', { answer: brief(await june.cli('act', `paint:${e}`, `picture=${FLOWERS}`, 'title=Five Flowers in a Pot', '--wait')) }); let done = Date.now(); await sleep(1500); await june.cli('act', 'walk:70,-8', '--wait'); await sleep(2500);
  const front = view(E, [0.75, 1.5, 1.75]); cut3('paint', done - 3500, done + 5000, { fixed: { position: front.eye, target: front.at, fov: 45 } });
  // the boat
  await sol.cli('act', 'walk:-120,26', '--wait'); await sol.cli('act', `walk:${b}`, 'gait=run', '--wait'); let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt'); say('at the oars', { answer: brief(on) }); await sleep(3000);
  const { courseAt } = await import('replica'), where = () => { const n = node(BOAT); return n?.course ? Array.from(courseAt(n.course, BigInt(Date.now()) * 1000n)).slice(0, 3).map((x) => Number(x) / 1e6) : n.pos.map((x) => x / 1e6); }, went = [];
  t = Date.now(); void sol.cli('act', `carrier:steer:${b}`, 'x=-140', 'z=-37').then((x) => say('Sol rows', { answer: brief(x) })); while (Date.now() - t < 20_000) { went.push([Date.now(), where()]); await sleep(100); }
  const off = went.find(([, p]) => Math.hypot(p[0] - went[0][1][0], p[2] - went[0][1][2]) > 0.05)?.[0] ?? t; say('the boat goes', { after: off - t, to: went.at(-1)[1] }); const pos = (m) => (went.find(([w]) => w >= m) ?? went.at(-1))[1];
  cut3('row-near', off - 2500, off + 6500, { fixed: { position: [-124, 4.5, 28], target: [-132, -1, 12], fov: 50 } });
  const keys = []; for (let k = 0; k <= 9; k++) { const p = pos(off + 4000 + k * 1000); keys.push({ at: k, position: [p[0] - 5.2, p[1] + 2.1, p[2] + 2.4], target: [p[0], p[1] + 0.6, p[2]], fov: 50 }); } cut3('row-along', off + 4000, off + 13_000, { path: keys, smooth: true });
  // the hands
  for (const [name, k, form, stand, eye, look] of [['lamp', 'floor_lamp', 'switch_on', [0, 0.45], [1.5, 1.5, 0.75], [0, 1.2, 0.2]], ['table', 'round_table', 'wipe', [0, 1], [1.9, 1.5, 0.7], [0, 0.95, 0.5]]]) {
    await mia.cli('act', `walk:${X[k] + stand[0]},${Z + stand[1]}`, '--wait'); await sleep(1500); const t0 = Date.now(), answer = brief(await mia.cli('act', `${form}:${at(k)}`, '--wait')); await sleep(1800); say(name, { answer });
    cut3(name, t0 - 700, Date.now() - 300, { fixed: { position: [X[k] + eye[0], eye[1], Z + eye[2]], target: [X[k] + look[0], look[1], Z + look[2]], fov: 45 } });
  }
  await sleep(4000); for (const [name, from, to, cam] of cuts) await film(name, from, to, cam, 60);
}
/** A boat rowed (#11068): it sets out, goes, turns, stops at the shore, its rower gets out; from the side, from above, and close at the grips. */
async function oars() {
  const BOAT = 'land-west-lake-rowboat', sol = await seat('sol'); await viewer.until(() => node(BOAT), 60_000); const b = clientKey(node(BOAT).id);
  const { courseAt } = await import('replica'), where = () => { const n = node(BOAT); return n?.course ? Array.from(courseAt(n.course, BigInt(Date.now()) * 1000n)).slice(0, 3).map((x) => Number(x) / 1e6) : n.pos.map((x) => x / 1e6); }, courses = [], tick = setInterval(() => { const c = node(BOAT)?.course; if (c && String(courses.at(-1)?.c) !== String(c)) courses.push({ at: Date.now(), c }); }, 50);
  // where it is at a moment: on the newest course that has begun by then (a course throws for a moment before its track)
  const spot = (c, m) => { try { return Array.from(courseAt(c, BigInt(Math.round(m)) * 1000n)).slice(0, 3).map((x) => Number(x) / 1e6); } catch { return null; } }, home = where();
  const begins = (k) => { const w = courses[k]; if (w.from) return w.from; let m = w.at - 15_000; while (m < w.at + 15_000 && !spot(w.c, m)) m += 20; if (!k) while (m < w.at + 60_000 && Math.hypot(spot(w.c, m)[0] - home[0], spot(w.c, m)[2] - home[2]) < 0.01) m += 20; return w.from = m; };
  const pos = (m) => { for (let k = courses.length - 1; k >= 0; k--) if (begins(k) <= m) return spot(courses[k].c, m) ?? home; return home; };
  await sol.cli('act', 'walk:-120,26', '--wait'); await sol.cli('act', `walk:${b}`, 'gait=run', '--wait'); let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt'); say('at the oars', { answer: brief(on), at: where() }); await sleep(5000);
  const steer = async (what, x, z) => { let r = await sol.cli('act', `carrier:steer:${b}`, `x=${x}`, `z=${z}`, '--wait'); for (let k = 0; k < 4 && r?.stillRunning; k++) r = await sol.cli('receipt'); say(what, { answer: brief(r), at: where() }); };
  const far = (a, b) => Math.hypot(a[0] - b[0], a[2] - b[2]), goes = async () => { for (let k = 0; k < 300 && far(home, where()) < 0.1; k++) await sleep(100); }, stood = async () => { for (let k = 0; k < 90; k++) { const p = where(); await sleep(1000); if (far(p, where()) < 0.02) return true; } return false; };
  const t0 = Date.now(); void steer('first way', -134, 4); await goes(); await sleep(6000);
  const t1 = Date.now(); void steer('turned', -148, 14); await sleep(6000);
  const t2 = Date.now(); await steer('back to the shore', -130, 23); await sleep(2000); say('it stands', { stood: await stood(), at: where() }); await sleep(3000);
  const t3 = Date.now(); say('gets out', { answer: brief(await sol.cli('act', 'walk:-122,26', '--wait')) }); const t4 = Date.now(); await sleep(5000); clearInterval(tick); writeFileSync(join(OUT, 'oars-way.json'), JSON.stringify({ t0, t1, t2, t3, t4, begins: courses.map((_, k) => begins(k)), way: Array.from({ length: Math.ceil((t4 - t0) / 200) }, (_, k) => pos(t0 + k * 200)) }));
  const off = begins(0); let stands = t3; while (stands > off && far(pos(stands), pos(t3)) < 0.02) stands -= 20;
  say('times, s', { off: (off - t0) / 1000, turn: (t1 - off) / 1000, stands: (stands - off) / 1000, out: (t3 - off) / 1000 });
  const along = (from, to, eye, look, fov) => { const n = Math.round((to - from) / 500), path = []; for (let k = 0; k <= n; k++) { const p = pos(from + k * 500); path.push({ at: k / 2, position: p.map((x, i) => x + eye[i]), target: p.map((x, i) => x + look[i]), fov }); } return { path, smooth: true }; };
  const SIDE = [[-4.6, 1.5, 0.6], [0, 0.6, 0.1], 45], ABOVE = [[0.3, 5.2, 0.9], [0, 0, 0.1], 45], GRIPS = [[1.1, 1.9, 1.75], [0, 0.65, 0.35], 45];
  for (const [name, from, to, cam, fps] of [['oars-sets-out-side', off - 2000, off + 7000, SIDE, 30], ['oars-sets-out-grips', off - 1000, off + 5000, GRIPS, 60], ['oars-turn-above', t1 - 2000, t1 + 8000, ABOVE, 30], ['oars-stops-side', stands - 5000, stands + 3000, SIDE, 30], ['oars-stops-grips', stands - 2500, stands + 2500, GRIPS, 60]]) await film(name, from, to, along(from, to, ...cam), fps);
  await film('oars-gets-out', t3 - 1000, t4 + 1500, { fixed: { position: [-126.4, 1.2, 19], target: [-130, -1.2, 23.5], fov: 50 } }, 30);
}
/** Hands on something round (#11076): who sits at a car's wheel, on a bicycle and at a bus's wheel, close by, standing; then the car as it goes. */
async function grips() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs');
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }), who = { open_car: await seat('mia'), bicycle: await seat('sol'), open_bus: await seat('ali') }; let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  const Z = 60, X = { open_car: -8, bicycle: -2, open_bus: 5 }, names = Object.keys(X), FORM = { open_car: 'ride', bicycle: 'ride', open_bus: 'take_the_wheel' }, HOLD = { open_car: [0.4, 1.14, 0.6], bicycle: [0, 0.95, 0.42], open_bus: [0.7, 1.29, 4.62] };
  say('the creator places them', { answer: brief(await god('batch', JSON.stringify(names.map((k, i) => ({ op: 'place', name: i + 1, kind: `eden:${k}`, in: ground, at: [X[k], 0, Z], yaw: 0 }))))) });
  const at = (k) => [...viewer.nodes.values()].find((n) => n.kind.startsWith(`eden:${k}`) && n.pos && Math.hypot(n.pos[0] / 1e6 - X[k], n.pos[2] / 1e6 - Z) < 0.5);
  if (!await viewer.until(() => names.every(at), 30_000)) say('not all are there', { there: names.filter(at) });
  const things = Object.fromEntries(names.map((k) => [k, at(k)?.id]));
  await Promise.all(names.map(async (k) => { if (!things[k]) return; const s = who[k]; await s.cli('act', `walk:${X[k] + 1.8},${Z + (k === 'open_bus' ? 4.2 : 0)}`, '--wait'); let r = await s.cli('act', `${FORM[k]}:${clientKey(things[k])}`, '--wait'); for (let i = 0; i < 4 && r?.stillRunning; i++) r = await s.cli('receipt'); say(`sits: ${k}`, { answer: brief(r) }); }));
  await sleep(7000); const still = Date.now() - 5000, car = () => viewer.nodes.get(things.open_car), { courseAt } = await import('replica'), way = [];
  const t = setInterval(() => { try { const n = car(); if (n?.course) way.push([Date.now(), ...Array.from(courseAt(n.course, BigInt(Date.now()) * 1000n)).slice(0, 3).map((x) => Number(x) / 1e6)]); } catch {} }, 100);
  void who.open_car.cli('act', `carrier:steer:${clientKey(things.open_car)}`, `x=${X.open_car}`, `z=${Z + 30}`, '--wait').then((r) => say('the car goes', { answer: brief(r) })); await sleep(9000); clearInterval(t); await god.quit(); await sleep(3000);
  for (const k of names) { const [x, y, z] = HOLD[k], p = [X[k] + x, y, Z + z];
    await film(`${k}-side`, still, still + 2000, { fixed: { position: [p[0] + 1, p[1] + 0.45, p[2] - 0.25], target: p, fov: 40 } }, 10); await film(`${k}-front`, still, still + 2000, { fixed: { position: [p[0] + 0.35, p[1] + 0.5, p[2] + 1.05], target: p, fov: 40 } }, 10); }
  const goes = way.find((w) => w[3] > Z + 2); say('its way', { goes, to: way.at(-1), n: way.length }); if (!goes) return;
  const path = []; for (let m = goes[0]; m <= goes[0] + 2000; m += 250) { const w = way.reduce((a, b) => (Math.abs(b[0] - m) < Math.abs(a[0] - m) ? b : a)), p = [w[1] + 0.4, w[2] + 1.14, w[3] + 0.6]; path.push({ at: (m - goes[0]) / 1000, position: [p[0] + 1.3, p[1] + 0.6, p[2] - 0.3], target: p, fov: 40 }); }
  await film('open_car-goes', goes[0], goes[0] + 2000, { path, smooth: true }, 30);
}
/** Hands at bars and wheels (#11076): a tall and a small Soul on a bicycle each, one in a car, one in a bus. They sit, wave, ride a bend, and get off. */
async function rides() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), { courseAt } = await import('replica');
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }), Z = 60; let ground = null;
  const ALL = { small: ['june', 'bicycle', -2, [0, 0.95, 0.42]], tall: ['bo', 'bicycle', 1.5, [0, 0.95, 0.42]], car: ['mia', 'open_car', -8, [0.4, 1.14, 0.6]], bus: ['ali', 'open_bus', 8, [0.7, 1.29, 4.62]] }, names = Object.keys(ALL), who = {}, when = {};
  for (const k of names) who[k] = await seat(ALL[k][0]);
  const look = async (k, o) => { const f = join(dir, `${k}.json`); writeFileSync(f, JSON.stringify(o)); say(`${k} dresses`, { answer: brief(await who[k].cli('look', 'set', f)) }); };
  await look('tall', { height: 1.95, hair: 'short', top1: 'navy', bottom1: 'denim' }); await look('small', { frame: 'fem', height: 1.5, hair: 'bob', hair1: 'auburn', top1: 'red' });
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  say('the creator places them', { answer: brief(await god('batch', JSON.stringify(names.map((k, i) => ({ op: 'place', name: i + 1, kind: `eden:${ALL[k][1]}`, in: ground, at: [ALL[k][2], 0, Z], yaw: 0 }))))) }); await god.quit();
  const find = (k) => [...viewer.nodes.values()].find((n) => n.kind.startsWith(`eden:${ALL[k][1]}`) && n.pos && Math.hypot(n.pos[0] / 1e6 - ALL[k][2], n.pos[2] / 1e6 - Z) < 0.5);
  if (!await viewer.until(() => names.every(find), 30_000)) say('not all are there', { there: names.filter(find) });
  const ids = Object.fromEntries(names.map((k) => [k, find(k)?.id]));
  await Promise.all(names.map(async (k) => { if (!ids[k]) return; const s = who[k], x = ALL[k][2]; await s.cli('act', `walk:${x + 1.8},${Z + (k === 'bus' ? 4.2 : 0)}`, '--wait'); let r = await s.cli('act', `${k === 'bus' ? 'take_the_wheel' : 'ride'}:${clientKey(ids[k])}`, '--wait'); for (let i = 0; i < 4 && r?.stillRunning; i++) r = await s.cli('receipt'); say(`${k} sits`, { answer: brief(r) }); }));
  await sleep(4000); const way = Object.fromEntries(names.map((k) => [k, []]));
  const place3 = (k) => { const n = viewer.nodes.get(ids[k]); return n?.course ? Array.from(courseAt(n.course, BigInt(Date.now()) * 1000n)).slice(0, 3).map((x) => Number(x) / 1e6) : n?.pos ? Array.from(n.pos).slice(0, 3).map((x) => Number(x) / 1e6) : null; };
  const t = setInterval(() => { for (const k of names) { try { const p = place3(k); if (p) way[k].push([Date.now(), ...p]); } catch {} } }, 100);
  const act = (what, ks, args) => { when[what] = Date.now(); for (const k of ks) void who[k].cli('act', ...args(k), '--wait').then((r) => say(`${k}: ${what}`, { answer: brief(r) })); };
  act('wave', names, () => ['wave']); await sleep(6000);
  act('off', ['bus'], () => ['rise']); const goers = ['small', 'tall', 'car'];
  act('go', goers, (k) => [`carrier:steer:${clientKey(ids[k])}`, `x=${ALL[k][2]}`, `z=${Z + 9}`]); await sleep(6000);
  act('bend', goers, (k) => [`carrier:steer:${clientKey(ids[k])}`, `x=${ALL[k][2] - 7}`, `z=${Z + 17}`]); await sleep(3000); act('wave under way', ['small', 'tall'], () => ['wave']); await sleep(9000);
  const busOff = when.off; act('off', goers, () => ['rise']); await sleep(5500); await Promise.all(names.map((k) => who[k].cli('act', `walk:${ALL[k][2]},${Z - 6}`, '--wait'))); clearInterval(t); await sleep(4000);
  const pos = (k, m) => way[k].reduce((a, b) => (Math.abs(b[0] - m) < Math.abs(a[0] - m) ? b : a)).slice(1), hold = (k, m) => { const p = pos(k, m), h = ALL[k][3]; return [p[0], p[1] + h[1], p[2]]; };
  say('their way', Object.fromEntries(goers.map((k) => [k, [when.go, when.bend, when.off].map((m) => pos(k, m).map((x) => +x.toFixed(2)))])));
  const still = async (name, k, from, to, eye = [1.9, 0.45, 0.5]) => { const p = hold(k, from), h = ALL[k][3], at = [p[0] + h[0], p[1], p[2] + h[2] * 0.6]; await film(name, from, to, { fixed: { position: [at[0] + eye[0], at[1] + eye[1], at[2] + eye[2]], target: at, fov: 40 } }, 30); };
  const along = async (name, k, from, to) => { const path = []; for (let m = from; m <= to; m += 250) { const p = hold(k, m); path.push({ at: (m - from) / 1000, position: [p[0] + 2.4, p[1] + 0.7, p[2] + 1.2], target: p, fov: 40 }); } await film(name, from, to, { path, smooth: true }, 30); };
  await still('small-wave', 'small', when.wave - 800, when.wave + 4200); await still('small-off', 'small', when.off - 800, when.off + 3200, [2.4, 0.6, 0.8]);
  await along('tall-bend', 'tall', when.bend - 500, when.bend + 7500); await still('tall-off', 'tall', when.off - 800, when.off + 3200, [2.4, 0.6, 0.8]);
  await still('car-wave', 'car', when.wave - 800, when.wave + 4200); await still('car-off', 'car', when.off - 800, when.off + 3200, [2.6, 0.9, 1.2]); await still('bus-wave-off', 'bus', when.wave - 800, busOff + 3200, [2.2, 0.6, 1.1]);
  await along('small-bend', 'small', when.bend - 500, when.bend + 7500); await still('tall-wave', 'tall', when.wave - 800, when.wave + 4200);
}
/** How a boat lies: its hull's lowest point, its rim and the drawn water, in every picture; moored, boarded, left, boarded again and rowed off. One more stands on dry land. */
async function float() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), NAME = 'land-west-lake-rowboat', sol = await seat('sol');
  await viewer.until(() => node(NAME), 60_000); const b = clientKey(node(NAME).id), marks = [], mark = (what) => { marks.push([what, Date.now()]); };
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }); let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  say('one on dry land', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:rowing_boat', in: ground, at: [14, 0, 60], yaw: 0 }]))) }); say('one on open water', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 2, kind: 'eden:rowing_boat', in: ground, at: [-140, -2, -10], yaw: 0 }]))) }); await god.quit(); await sleep(3000);
  const near = (x, z) => [...viewer.nodes.values()].find((n) => n.kind.startsWith('eden:rowing_boat') && n.pos && Math.hypot(n.pos[0] / 1e6 - x, n.pos[2] / 1e6 - z) < 1), free = near(-140, -10); say('the free one', { found: !!free, pos: free?.pos });
  const dry = [...viewer.nodes.values()].find((n) => n.kind.startsWith('eden:rowing_boat') && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 60) < 1); say('it stands', { found: !!dry, pos: dry?.pos });
  await sol.cli('act', 'walk:-120,26', '--wait'); await place(); await start(); const a = await open({ eye: [-126.4, 0.2, 21], at: [-130, -1.6, 23.5] }), own = node(NAME).origin ?? '';
  await a.p.evaluate(({ own, made, dry, free }) => {
    const s = window.__soulsEntity, V = s.camera.position.constructor, ents = [...s.layer.model.entities.values()], id = ents.find((x) => x.id === own || x.id === made).id; let root = s.layer.group; while (root.parent) root = root.parent;
    const local = new Map(), points = (o) => { if (local.has(o)) return local.get(o); const out = [], inv = o.matrixWorld.clone().invert(); o.updateWorldMatrix(true, true); inv.copy(o.matrixWorld).invert(); o.traverse((m) => { const g = m.isMesh && m.name !== 'hull-lid' && m.geometry.getAttribute('position'); if (g) for (let i = 0; i < g.count; i++) out.push(new V().fromBufferAttribute(g, i).applyMatrix4(m.matrixWorld).applyMatrix4(inv)); }); const low = Math.min(...out.map((v) => v.y)), keep = out.filter((v) => v.y < low + 0.05); local.set(o, keep); return keep; };
    const waters = []; root.traverse((o) => { if (o.name === 'entity-water') { o.updateWorldMatrix(true, false); o.geometry.computeBoundingBox(); const b = o.geometry.boundingBox.clone().applyMatrix4(o.matrixWorld); waters.push(b); } });
    const lie = (o) => { if (!o) return null; o.updateWorldMatrix(true, false); const v = new V(); let low = Infinity; for (const q of points(o)) low = Math.min(low, v.copy(q).applyMatrix4(o.matrixWorld).y); const x = o.position.x, z = o.position.z, w = waters.filter((b) => x > b.min.x && x < b.max.x && z > b.min.z && z < b.max.z).map((b) => b.max.y); return [+low.toFixed(3), +v.set(0, 0.5, 0).applyMatrix4(o.matrixWorld).y.toFixed(3), w.length ? +Math.max(...w).toFixed(3) : null, +x.toFixed(2), +z.toFixed(2)]; };
    const off = (i) => { const d = s.layer.drawn.get(i); if (!d) return null; const w = s.layer.overrides.get(i) ?? d.to.p; return +Math.hypot(d.obj.position.x - w.x, d.obj.position.z - w.z).toFixed(3); };
    const rec = window.__rec = { rows: [], dry: null, waters: waters.length, stop: false }; let drew = -1;
    const step = () => {
      if (rec.stop) return; requestAnimationFrame(step); if (s.renderer.info.render.frame === drew) return; drew = s.renderer.info.render.frame;
      const sol = [...(window.__soulsV2?.souls?.values?.() ?? [])].find((x) => x.name === 'Sol'), r = sol && root.getObjectByName(sol.entityId), f = s.transportFrame?.()?.entities?.[sol?.entityId]; let hips = null, foot = Infinity; const v = new V();
      r?.traverse((x) => { if (x.isBone) { x.updateWorldMatrix(true, false); v.setFromMatrixPosition(x.matrixWorld); hips ??= [v.x, v.y, v.z]; if (/foot|toe/i.test(x.name)) foot = Math.min(foot, v.y); } });
      rec.rows.push([Date.now(), lie(s.layer.drawn.get(id)?.obj), hips?.map((x) => +x.toFixed(3)) ?? null, Number.isFinite(foot) ? +foot.toFixed(3) : null, f?.activity ?? null, f?.state?.seatIn ? 1 : 0, f?.p?.[1] ?? null, off(id), free ? off(free) : null]);
      if (dry && rec.rows.length % 30 === 1) { const o = s.layer.drawn.get(dry)?.obj; if (o) rec.dry = [lie(o), s.layer.contextGroundAt?.(o.position.x, o.position.z) ?? s.layer.groundAt(o.position.x, o.position.z)]; }
    };
    requestAnimationFrame(step);
  }, { own, made: entityId(node(NAME).id), dry: dry ? entityId(dry.id) : null, free: free ? entityId(free.id) : null });
  const board = async () => { let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt'); say('at the oars', { answer: brief(on) }); };
  await sleep(5000); mark('empty'); await still(a.p, 'moored-empty'); await sleep(4000); mark('boards'); await board(); mark('sits'); await sleep(6000); await still(a.p, 'moored-rider');
  mark('leaves'); say('steps out', { answer: brief(await sol.cli('act', 'walk:-122,26', '--wait')) }); mark('ashore'); await sleep(3000);
  await board(); await sleep(6000); mark('rows'); say('Sol rows', { answer: brief(await sol.cli('act', `carrier:steer:${b}`, 'x=-140', 'z=-37')) }); await sleep(14_000); mark('end');
  if (dry) { await go(a.p, { eye: [17.5, 1.8, 63], at: [14, 0.3, 60] }); await sleep(4000); await still(a.p, 'dry-land'); await sleep(1500); }
  const got = await a.p.evaluate(() => { const r = window.__rec; r.stop = true; return r; }); writeFileSync(join(OUT, 'float-rows.json'), JSON.stringify({ marks, ...got }));
  const T = Object.fromEntries(marks), sum = (from, to) => { const g = got.rows.filter((r) => r[0] > from && r[0] < to && r[1]?.[2] != null).map((r) => r[1]); if (!g.length) return null; const low = g.map((x) => x[0] - x[2]), rim = g.map((x) => x[1] - x[2]); const m = (l) => [Math.min(...l), l.reduce((p, q) => p + q, 0) / l.length, Math.max(...l)].map((x) => +x.toFixed(3)); return { pictures: g.length, water: g[0][2], lowestFromWater: m(low), rimFromWater: m(rim) }; };
  say('how it lies (least, mean, most, m)', { moored: sum(T.empty, T.boards), rider: sum(T.sits, T.leaves), rowed: sum(T.rows + 2000, T.end), dryLand: got.dry, waters: got.waters, hullFromTheWorldsPlace: { all: Math.max(...got.rows.map((r) => r[7] ?? 0)), rowed: Math.max(...got.rows.filter((r) => r[0] > T.rows).map((r) => r[7] ?? 0)), free: Math.max(...got.rows.map((r) => r[8] ?? 0)) } });
  await a.close(); await end();
  await film('float-in-and-out', T.boards - 1000, T.ashore + 1500, { fixed: { position: [-126.4, 0.2, 21], target: [-130, -1.6, 23.5], fov: 50 } }, 60);
  await film('float-above', T.rows - 4000, T.rows + 3000, { fixed: { position: [-128.4, 1.2, 21.6], target: [-130, -2, 23], fov: 50 } }, 30);
  const row = got.rows.filter((r) => r[1]), keys = []; for (let k = 0; k <= 9; k++) { const p = (row.find((r) => r[0] >= T.rows + 3000 + k * 1000) ?? row.at(-1))[1]; keys.push({ at: k, position: [p[3] - 4.4, -0.9, p[4] + 2], target: [p[3], -1.7, p[4]], fov: 45 }); }
  await film('float-along', T.rows + 3000, T.rows + 12_000, { path: keys, smooth: true }, 60);
}
/** The swing and the see-saw for a film: a tall Soul and a small one, clear weather, six shots from history (each with one lens and one place). */
async function two() {
  const bo = await seat('bo'), mia = await seat('mia'), T = {}; await viewer.until(() => node('park-swings') && node('park-see-saw'), 60_000);
  const sw = clientKey(node('park-swings').id), ss = clientKey(node('park-see-saw').id);
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(bo, 'bo', { height: 1.95, hair: 'short', top1: 'navy', bottom1: 'denim' }); await look(mia, 'mia', { frame: 'fem', height: 1.5, hair: 'bob', hair1: 'auburn', top1: 'red' });
  const act = async (s, k, ...x) => { T[k] = Date.now(); const a = await s.cli('act', ...x, '--wait'); T[`${k}, done`] = Date.now(); say(k, { took: Date.now() - T[k], answer: brief(a) }); };
  if (what !== 'sawback') {
  await Promise.all([act(bo, 'bo comes', 'walk:12.6,101.6'), act(mia, 'mia comes', 'walk:16.2,101.8')]); await sleep(2000);
  // sitting down on a swing is answered only as its act ends: nobody waits for it here
  const sits = [act(bo, 'bo on the swing', `swing:${sw}`, 'place=swing_1')]; await sleep(3500); sits.push(act(mia, 'mia on the swing', `swing:${sw}`, 'place=swing_2')); await sleep(26_000); T.swung = Date.now();
  await Promise.all([act(mia, 'mia off the swing', `get_off:${sw}`), (async () => { await sleep(1500); await act(bo, 'bo off the swing', `get_off:${sw}`); })()]); await Promise.all(sits);
  }
  await Promise.all([act(bo, 'bo to the see-saw', 'walk:16.2,103.6'), act(mia, 'mia to the see-saw', 'walk:16.6,108.2')]); await sleep(1500);
  await Promise.all([act(bo, 'bo on the see-saw', `ride:${ss}`, 'place=end_1'), (async () => { await sleep(1200); await act(mia, 'mia on the see-saw', `ride:${ss}`, 'place=end_2'); })()]); await sleep(1500);
  for (let k = 1; k <= 4; k++) { await act(bo, `bo pushes off ${k}`, `push_off_end_1:${ss}`); await sleep(600); await act(mia, `mia pushes off ${k}`, `push_off_end_2:${ss}`); await sleep(600); }
  T.rode = Date.now(); await act(mia, 'mia off the see-saw', `get_off:${ss}`); await act(bo, 'bo off the see-saw', `get_off:${ss}`); await sleep(500);
  /* a world in which nobody moves writes no more history: a walk after it closes it */ await bo.cli('act', 'walk:10,103', '--wait'); await sleep(4000); say('when', { T });
  const shot = async (name, from, to, position, target, fov) => {
    const fromUs = from * 1000, toUs = to * 1000; await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs, toUs, waitS: 200 }); await place();
    try { const c = await capture({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: process.env.FILM_SIZE ?? '1920x1080', fps: Number(process.env.FILM_FPS ?? 60), hour: '15:00', preset: 'fast', step: true, shot: rangeShot({ fixed: { position, target, fov } }, { fromUs, toUs, aspect: 16 / 9 }), log: () => {} }); say('filmed', { name, seconds: c.seconds, errors: c.pageErrors?.length }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
  };
  if (what !== 'sawback') {
  await shot('1-swing-front', T['bo on the swing'] + 800, T['mia on the swing'] + 6000, [14.8, 1.35, 104.4], [14.05, 1.02, 99.2], 38);
  await shot('2-swing-hands-and-feet', T.swung - 13_000, T.swung - 6000, [11.6, 1.35, 102.3], [13.5, 0.98, 99.35], 42);
  await shot('3-swing-both-get-off', T.swung - 5000, T.swung + 4500, [17.7, 1.2, 102.5], [14.2, 0.95, 99.5], 38);
  }
  await shot('4-seesaw-side', T['mia on the see-saw'], T['mia pushes off 2, done'], [20.2, 1.25, 106.2], [15, 0.8, 106], 42);
  await shot('5-seesaw-mia', T['bo pushes off 3'], T['mia pushes off 3, done'] + 800, [17.4, 1.05, 109.4], [15, 0.8, 107.3], 40);
  await shot('6-seesaw-bo', T['bo pushes off 4'], T['bo off the see-saw'] + 2500, [17.8, 1.05, 102.9], [15, 0.8, 104.7], 40);
}
async function saw() {
  const bo = await seat('bo'), mia = await seat('mia'); await viewer.until(() => node('park-see-saw'), 60_000); const ss = clientKey(node('park-see-saw').id);
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(bo, 'bo', { height: 1.95, hair: 'short', top1: 'navy', bottom1: 'denim' }); await look(mia, 'mia', { frame: 'fem', height: 1.5, hair: 'bob', hair1: 'auburn', top1: 'red' });
  const act = async (s, k, ...x) => { const t = Date.now(), a = await s.cli('act', ...x, '--wait'); say(k, { took: Date.now() - t, answer: brief(a) }); };
  await Promise.all([act(bo, 'bo comes', 'walk:16.2,103.6'), act(mia, 'mia comes', 'walk:16.6,108.2')]);
  const pairs = async (n) => { for (let k = 1; k <= n; k++) { await act(bo, `bo pushes off ${k}`, `push_off_end_1:${ss}`); await sleep(500); await act(mia, `mia pushes off ${k}`, `push_off_end_2:${ss}`); await sleep(500); } };
  // as it happens, on the page live
  const live = async (name, seconds, position, target, fov, does) => {
    await place(); let done = Promise.resolve();
    try { const c = await capture({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: '1280x720', fps: 60, seconds, settle: 12, hour: '15:00', preset: 'fast', shot: cameraShot({ fixed: { position, target, fov } }, seconds, 16 / 9), log: () => {}, onPlay: () => { done = sleep(800).then(does).catch((e) => say('not done', { why: String(e).slice(0, 200) })); } }); say('filmed live', { name, seconds: c.seconds, frames: c.pacing?.frames, fps: c.pacing?.fps, errors: c.pageErrors?.length }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
    await done;
  };
  await live('1-get-on-and-ride', 24, [18.2, 1.25, 102.2], [15, 0.8, 105.7], 46, async () => { await Promise.all([act(bo, 'bo on the see-saw', `ride:${ss}`, 'place=end_1'), (async () => { await sleep(1200); await act(mia, 'mia on the see-saw', `ride:${ss}`, 'place=end_2'); })()]); await sleep(700); await pairs(2); });
  await live('2-ride-and-get-off', 22, [18.2, 1.15, 109.8], [15, 0.8, 106.3], 46, async () => { await pairs(1); await act(bo, 'bo pushes off last', `push_off_end_1:${ss}`); await sleep(900); await act(mia, 'mia off the see-saw', `get_off:${ss}`); await act(bo, 'bo off the see-saw', `get_off:${ss}`); });
}
/** #11213 and #11315: a friend is pushed on the one swing, meanwhile the other is taken, and only a second push of the first is refused. */
async function push() {
  const [cy, bo, mia, dan] = [await seat('cy'), await seat('bo'), await seat('mia'), await seat('dan')], T = {}; await viewer.until(() => node('park-swings'), 60_000); const sw = clientKey(node('park-swings').id);
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(cy, 'cy', { frame: 'fem', height: 1.5, hair: 'short', top1: 'yellow' }); await look(bo, 'bo', { height: 1.95, hair: 'short', top1: 'navy', bottom1: 'denim' }); await look(mia, 'mia', { frame: 'fem', height: 1.7, hair: 'bob', hair1: 'auburn', top1: 'red' }); await look(dan, 'dan', { height: 1.75, hair: 'short', top1: 'green' });
  const act = async (s, k, ...x) => { T[k] = Date.now(); const a = await s.cli('act', ...x, '--wait'); T[`${k}, done`] = Date.now(); say(k, { at: T[k], took: Date.now() - T[k], answer: brief(a) }); return a; };
  await Promise.all([act(cy, 'cy comes', 'walk:13.3,101.2'), act(bo, 'bo comes', 'walk:11.4,97.6'), act(mia, 'mia comes', 'walk:12,102.2'), act(dan, 'dan comes', 'walk:17.2,97.8')]); await sleep(1500);
  const sits = [act(cy, 'cy on red', `swing:${sw}`, 'place=swing_1')]; await sleep(5500);
  const bos = (async () => { for (let k = 1; k <= 3; k++) { await act(bo, `bo pushes red ${k}`, `push_red:${sw}`); await sleep(300); } })();
  await sleep(1800); sits.push(act(mia, 'mia on blue', `swing:${sw}`, 'place=swing_2')); await sleep(2500);
  for (let k = 0; k < 60 && !T['bo pushes red 2']; k++) await sleep(100); await sleep(1200); await act(dan, 'dan asks for red', `push_red:${sw}`); await sleep(1200); await act(dan, 'dan pushes blue', `push_blue:${sw}`);
  await bos; T.end = Date.now(); await Promise.all(sits); await bo.cli('act', 'walk:10,103', '--wait'); await sleep(4000); say('when', { T });
  const shot = async (name, from, to, position, target, fov) => {
    const fromUs = from * 1000, toUs = to * 1000; await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs, toUs, waitS: 200 }); await place();
    try { const c = await capture({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: '1920x1080', fps: 60, hour: '15:00', preset: 'fast', step: true, shot: rangeShot({ fixed: { position, target, fov } }, { fromUs, toUs, aspect: 16 / 9 }), log: () => {} }); say('filmed', { name, seconds: c.seconds, errors: c.pageErrors?.length }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
  };
  const a = T['bo pushes red 1'] - 1000, z = Math.max(T['dan pushes blue, done'], T['bo pushes red 3, done']) + 800;
  await shot('1-all', a, Math.min(z, a + 26_000), [17.7, 1.25, 102.5], [13.9, 1.0, 98.7], 46);
  await shot('1-front', a, Math.min(z, a + 26_000), [14.8, 1.4, 104.4], [14.05, 1.0, 98.9], 42);
  await shot('2-palm', T['bo pushes red 1'], T['bo pushes red 1, done'] + 500, [10.6, 1.35, 99.6], [13.3, 1.0, 98.2], 38);
  await shot('3-blue', T['dan pushes blue'], T['dan pushes blue, done'] + 500, [17.4, 1.35, 99.6], [14.7, 1.0, 98.2], 38);
}
/** #11264: into a bed and out of it on the page as it happens, a tall, a middling and a small body, walking off at once and staying; and the page's own records of it. */
async function bed() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), [ada, bo] = [await seat('ada'), await seat('bo')], T = {};
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(ada, 'ada', { frame: 'fem', height: 1.7, hair: 'bob', hair1: 'auburn', top1: 'red', bottom1: 'denim' }); await look(bo, 'bo', { frame: 'fem', height: 1.5, hair: 'bob', hair1: 'auburn', top1: 'navy' });
  const act = async (s, k, ...x) => { T[k] = Date.now(); const a = await s.cli('act', ...x, '--wait'); T[`${k}, done`] = Date.now(); say(k, { at: T[k], took: Date.now() - T[k], answer: brief(a) }); return a; };
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }); let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  say('a bed', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:bed', in: ground, at: [14, 0, 60], yaw: 0 }]))) }); await god.quit(); await sleep(3000);
  const it = [...viewer.nodes.values()].find((n) => n.kind.startsWith('eden:bed') && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 60) < 1); say('it stands', { found: !!it, pos: it?.pos }); const key = clientKey(it.id);
  await Promise.all([act(ada, 'ada comes', 'walk:9.5,60'), act(bo, 'bo comes', 'walk:9.5,62.5')]);
  const live = async (name, seconds, does, position = [10.3, 1.9, 61.6], target = [13.3, 0.6, 59.8]) => {
    await place(); let done = Promise.resolve();
    try { const c = await capture({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: '1280x720', fps: 60, seconds, settle: 12, hour: '15:00', preset: 'fast', shot: cameraShot({ fixed: { position, target, fov: 46 } }, seconds, 16 / 9), log: () => {}, onPlay: () => { done = sleep(800).then(does).catch((e) => say('not done', { why: String(e).slice(0, 200) })); } }); say('filmed live', { name, seconds: c.seconds, frames: c.pacing?.frames, fps: c.pacing?.fps, errors: c.pageErrors?.length }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
    await done;
  };
  await live('small-walks-off', 20, async () => { await act(bo, 'bo down 1', `lie:${key}`); await sleep(3000); await act(bo, 'bo up 1', 'walk:9.5,60'); });
  await act(bo, 'bo beside it', 'walk:12.8,59.8');
  await live('given-up', 26, async () => { for (const [k, wait] of [[1, 250], [2, 500], [3, 800], [4, 400]]) { const lies = act(bo, `bo lies ${k}`, `lie:${key}`); await sleep(wait); const t0 = Date.now(), a = await bo.cli('stop'); say(`bo stops ${k}`, { wait, took: Date.now() - t0, answer: JSON.stringify(a).slice(0, 500) }); await lies.catch(() => {}); await sleep(1800); await act(bo, `bo beside it ${k}`, 'walk:12.8,59.8'); await sleep(700); } });
  await act(bo, 'bo away', 'walk:9.5,60');
  await live('small-stays', 20, async () => { await act(bo, 'bo down 2', `lie:${key}`); await sleep(3000); await act(bo, 'bo up 2', 'rise'); });
  await live('tall-walks-off', 20, async () => { await act(ada, 'ada down 1', `lie:${key}`); await sleep(3000); await act(ada, 'ada up 1', 'walk:9.5,60'); });
  await viewer.until(() => node('park-hammock-2'), 60_000); const h = clientKey(node('park-hammock-2').id); await act(ada, 'ada to the hammock', 'walk:-17.5,133');
  await live('hammock', 22, async () => { await act(ada, 'ada down 2', `lie:${h}`); await sleep(3500); await act(ada, 'ada up 2', 'walk:-17.5,134'); }, [-16.6, 1.9, 133.2], [-19.9, 0.7, 130]);
}
/** #11303: whoever lies down takes the backpack off: in a bed, in a bunk's lower place and in its upper one. */
const UPPER_ONLY = what === 'upper';
/** The film's own page tells what its reader hands it, and what it draws: OUT/page-<n>.jsonl, to be played again in a test. */
let toldN = 0;
async function captureTold(o) {
  const { appendFileSync, readFileSync, writeFileSync } = await import('node:fs'), src = new URL('../../../tools/launch-video/capture.mjs', import.meta.url), own = new URL('../../../tools/launch-video/capture-told.mjs', import.meta.url), text = readFileSync(src, 'utf8'), at = 'await page.addInitScript(PRESERVE);';
  if (!text.includes(at)) throw Error('capture.mjs has changed'); writeFileSync(own, text.replace(at, `${at} await globalThis.__toldPage(page);`)); const log = join(OUT, `page-${++toldN}.jsonl`);
  globalThis.__toldPage = async (page) => {
    await page.exposeFunction('__told', (x) => { appendFileSync(log, x + '\n'); });
    await page.addInitScript(() => {
      const plain = (k, x) => (typeof x === 'bigint' ? Number(x) : x instanceof Map ? { map: [...x] } : x instanceof Set ? { set: [...x] } : ArrayBuffer.isView(x) ? { b64: btoa(Array.from(new Uint8Array(x.buffer, x.byteOffset, x.byteLength), (c) => String.fromCharCode(c)).join('')) } : x);
      const near = (n) => !n.pos || n.soul || /^souls:kind/.test(n.kind) && /eden:(bed|bunk)@/.test(n.defines ?? '') || Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 63) < 12 || !n.parent, W = window.Worker;
      window.Worker = class extends W { constructor(...a) { super(...a); this.addEventListener('message', (e) => { const m = e.data; if (!m || !['part', 'snapshot', 'pointer'].includes(m.t)) return; const thin = m.t === 'part' ? { ...m, p: { ...m.p, nodes: m.p.nodes.filter(near) } } : m.t === 'snapshot' ? { ...m, s: { ...m.s, nodes: m.s.nodes.filter((n) => near(n) && (!/^souls:kind/.test(n.kind) || /eden:(bed|bunk)@/.test(n.defines ?? ''))) } } : m; try { window.__told(JSON.stringify({ now: Date.now(), perf: performance.now(), ...thin }, plain)); } catch (err) { window.__told(JSON.stringify({ t: 'bad', why: String(err) })); } }); } };
      const look = () => { try { const f = window.__soulsEntity?.transportFrame?.(), e = f?.entities ?? {}; for (const s of window.__soulsV2?.souls?.values?.() ?? []) if (s.name === 'Ada' || s.name === 'Bo') { const b = e[s.entityId]; if (b) window.__told(JSON.stringify({ t: 'drawn', now: Date.now(), perf: performance.now(), who: s.name, tick: f.tick ?? null, p: b.p, activity: b.activity, state: b.state }, plain)); } } catch { /* not yet */ } requestAnimationFrame(look); };
      requestAnimationFrame(look);
    });
  };
  return (await import(own.href)).capture(o);
}
async function pack() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), [ada, bo] = [await seat('ada'), await seat('bo')], T = {};
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(ada, 'ada', { frame: 'fem', height: 1.8, hair: 'bob', hair1: 'auburn', top1: 'red', bottom1: 'denim', bag: 'backpack' }); await look(bo, 'bo', { height: 1.65, hair: 'short', top1: 'navy', bag: 'backpack' });
  const act = async (s, k, ...x) => { T[k] = Date.now(); const a = await s.cli('act', ...x, '--wait'); T[`${k}, done`] = Date.now(); say(k, { at: T[k], took: Date.now() - T[k], answer: brief(a) }); return a; };
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }); let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  say('a bed and a bunk', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:bed', in: ground, at: [14, 0, 60], yaw: 0 }, { op: 'place', name: 2, kind: 'eden:bunk', in: ground, at: [14, 0, 66], yaw: 0 }]))) }); await god.quit();
  const at = (kind, z) => [...viewer.nodes.values()].find((n) => n.kind.startsWith(kind) && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - z) < 1);
  await viewer.until(() => at('eden:bed', 60) && at('eden:bunk', 66), 90_000); await sleep(3000); const bed = clientKey(at('eden:bed', 60).id), up = clientKey(at('eden:bunk', 66).id);
  await Promise.all([act(ada, 'ada comes', 'walk:10,60.5'), act(bo, 'bo comes', 'walk:17.5,66')]);
  const live = async (name, seconds, does, position = [10.3, 1.9, 61.6], target = [13.3, 0.6, 59.8]) => {
    await place(); let done = Promise.resolve();
    try { const c = await (what === 'bedtold' ? captureTold : capture)({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: '1280x720', fps: 60, seconds, settle: 12, hour: '15:00', preset: 'fast', shot: cameraShot({ fixed: { position, target, fov: 46 } }, seconds, 16 / 9), log: () => {}, onPlay: () => { done = sleep(800).then(does).catch((e) => say('not done', { why: String(e).slice(0, 200) })); } }); say('filmed live', { name, seconds: c.seconds, frames: c.pacing?.frames, fps: c.pacing?.fps, errors: c.pageErrors?.length }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
    await done;
  };
  const eye = [17.8, 2.1, 68.6], to = [14.3, 0.9, 66.1];
  if (what === 'bedtold') { for (const n of [1, 2, 3]) { await live(`bed-${n}`, 20, async () => { await act(ada, 'ada down', `lie:${bed}`); await sleep(3000); await act(ada, 'ada up', 'walk:13,56.5'); }, [9.9, 2, 63], [13.4, 0.7, 59.4]); await act(ada, 'ada comes back', 'walk:10,60.5'); } return; }
  if (!UPPER_ONLY) await live('pack-bed', 20, async () => { await act(ada, 'ada down', `lie:${bed}`); await sleep(3000); await act(ada, 'ada up', 'walk:13,56.5'); }, [9.9, 2, 63], [13.4, 0.7, 59.4]);
  if (!UPPER_ONLY) await live('pack-bunk-lower', 20, async () => { await act(bo, 'bo in the lower', `lie:${up}`, 'berth=lower'); await sleep(3000); await act(bo, 'bo out', 'walk:15.5,62.2'); }, eye, to);
  await live('pack-bunk-upper', 30, async () => { await act(bo, 'bo in the upper', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(bo, 'bo down', 'walk:15.5,62.2'); }, eye, to);
  await live('pack-bunk-upper-again', 30, async () => { await act(bo, 'bo in the upper', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(bo, 'bo down', 'walk:15.5,62.2'); }, eye, to);
  if (UPPER_ONLY) await live('pack-bunk-upper-3', 30, async () => { await act(bo, 'bo in the upper', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(bo, 'bo down', 'walk:15.5,62.2'); }, eye, to);
  if (UPPER_ONLY) await live('pack-bunk-upper-4', 30, async () => { await act(bo, 'bo in the upper', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(bo, 'bo down', 'walk:15.5,62.2'); }, eye, to);
}
/** #11367: both berths of a bunk, in and out, whichever way they come: past the lower one's stand, and from the ladder's side. */
async function berths() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), [ada, bo] = [await seat('ada'), await seat('bo')];
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(ada, 'ada', { frame: 'fem', height: 1.8, hair: 'bob', hair1: 'auburn', top1: 'red', bottom1: 'denim' }); await look(bo, 'bo', { height: 1.65, hair: 'short', top1: 'navy', bag: 'backpack' });
  const act = async (s, k, ...x) => { const at = Date.now(), a = await s.cli('act', ...x, '--wait'); say(k, { asked: x.join(' ').replace(/lie:\S+/, 'lie:<bunk>'), at, took: Date.now() - at, answer: brief(a) }); return a; };
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }); let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  say('a bunk', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:bunk', in: ground, at: [14, 0, 66], yaw: 0 }]))) }); await god.quit();
  const bunkAt = () => [...viewer.nodes.values()].find((n) => n.kind.startsWith('eden:bunk') && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 66) < 1);
  await viewer.until(bunkAt, 90_000); await sleep(3000); const it = clientKey(bunkAt().id), low = 'walk:15.5,62.2', ladder = 'walk:16,69.6';
  await Promise.all([act(ada, 'ada comes', 'walk:18.5,64'), act(bo, 'bo comes', low)]);
  const live = async (name, seconds, does) => {
    await place(); let done = Promise.resolve();
    try { const c = await capture({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: '1280x720', fps: 60, seconds, settle: 12, hour: '15:00', preset: 'fast', shot: cameraShot({ fixed: { position: [17.8, 2.1, 68.6], target: [14.3, 0.9, 66.1], fov: 46 } }, seconds, 16 / 9), log: () => {}, onPlay: () => { done = sleep(800).then(does).catch((e) => say('not done', { why: String(e).slice(0, 200) })); } }); say('filmed live', { name, seconds, ...(c?.fps ? { fps: c.fps } : {}) }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
    await done;
  };
  const take = async (s, who, berth, to) => { await act(s, `${who} in the ${berth}`, `lie:${it}`, `berth=${berth}`); await sleep(2500); await act(s, `${who} out of the ${berth}`, to); };
  if (process.env.UPPER) await live('upper', 62, async () => { await take(bo, 'bo', 'upper', ladder); await take(bo, 'bo', 'upper', low); await take(bo, 'bo', 'upper', ladder); });
  await live('lower', 46, async () => { await take(bo, 'bo', 'lower', low); await take(bo, 'bo', 'lower', ladder); await take(bo, 'bo', 'lower', low); });
  await act(ada, 'ada in the lower', `lie:${it}`, 'berth=lower');
  await live('upper-over-somebody', 46, async () => { await take(bo, 'bo', 'upper', ladder); await take(bo, 'bo', 'upper', low); });
}
/** #11367: into a bunk's upper place and out of it; and lying down in a bed given up on the way. */
async function bunk() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), [ada, bo, cy] = [await seat('ada'), await seat('bo'), await seat('cy')], T = {};
  const look = async (s, name, o) => { const f = join(dir, `${name}.json`); writeFileSync(f, JSON.stringify(o)); say(`${name} dresses`, { answer: brief(await s.cli('look', 'set', f)) }); };
  await look(cy, 'cy', { height: 1.75, hair: 'short', top1: 'green' }); await look(ada, 'ada', { frame: 'fem', height: 1.95, hair: 'bob', hair1: 'auburn', top1: 'red', bottom1: 'denim' }); await look(bo, 'bo', { frame: 'fem', height: 1.5, hair: 'bob', hair1: 'auburn', top1: 'navy' });
  const act = async (s, k, ...x) => { T[k] = Date.now(); const a = await s.cli('act', ...x, '--wait'); T[`${k}, done`] = Date.now(); say(k, { at: T[k], took: Date.now() - T[k], answer: brief(a) }); return a; };
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }); let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  const old = {"format":"souls-entry/1","kind":"eden:bunk","owner":"thing","state":{"carry_crew":{"n":29,"type":"int","unit":"count","default":2,"audience":{"rule":"everyone"}}},"links":{"sleeper":{"n":1,"from":"body","most":2,"audience":{"rule":"everyone"}}},"points":{"side":{"role":"stand","at_mm":[805,0,0],"yaw_mdeg":270000},"ladder":{"role":"stand","at_mm":[805,0,600],"yaw_mdeg":270000},"grip_head":{"role":"grip","at_mm":[0,900,-970],"hand_offsets_mm":[[-435,0,0],[435,0,0]]},"grip_foot":{"role":"grip","at_mm":[0,900,970],"hand_offsets_mm":[[-435,0,0],[435,0,0]]}},"slots":{"lower":{"admits":"body","posture":"lie","most":1,"at_mm":[0,480,0],"stand":"side"},"upper":{"admits":"body","posture":"lie","most":1,"at_mm":[0,1430,0],"stand":"ladder"}},"geometry":{"bounds_mm":[1010,1800,2010]},"forms":{"lie":{"who":"anyone","starts":"act","takes":{"berth":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},"needs":[{"need":"slot_free","slot":{"arg":"berth"}}],"steps":[{"step":"walk_to","point":{"arg":"berth"}},{"step":"sit","slot":{"arg":"berth"}}],"effects":[{"change":"reparent","what":"actor","into":{"arg":"berth"},"event":"lay_down"},{"change":"link","link":"sleeper","from":"actor","event":"lying_in"}]},"sleep":{"who":"anyone","starts":"act","takes":{"berth":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},"needs":[{"need":"slot_free","slot":{"arg":"berth"}}],"steps":[{"step":"walk_to","point":{"arg":"berth"}},{"step":"sit","slot":{"arg":"berth"}}],"effects":[{"change":"reparent","what":"actor","into":{"arg":"berth"},"event":"fell_asleep"},{"change":"link","link":"sleeper","from":"actor","event":"lying_in"}]},"get_up":{"who":{"link":"sleeper"},"starts":"act","needs":[{"need":"linked","link":"sleeper"}],"steps":[{"step":"rise"}],"effects":[{"change":"unlink","link":"sleeper","from":"actor","event":"got_up"},{"change":"reparent","what":"actor","into":"here","event":"stood_by"}]}},"motion":{"how":"two_souls"},"loose":{"ever":true},"looks":{"model":"look:bunk","shape":{"shapes":[{"kind":"box","at":[-470,900,-970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"box","at":[470,900,-970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"box","at":[-470,900,970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"box","at":[470,900,970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"extrude","at":[0,280,0],"polygon":[[-445,-975],[445,-975],[445,975],[-445,975]],"h":40,"tint":"frame"},{"kind":"extrude","at":[0,345,0],"polygon":[[-425,-945],[425,-945],[425,945],[-425,945]],"h":110,"tint":"linen"},{"kind":"extrude","at":[0,1230,0],"polygon":[[-445,-975],[445,-975],[445,975],[-445,975]],"h":40,"tint":"frame"},{"kind":"extrude","at":[0,1295,0],"polygon":[[-425,-945],[425,-945],[425,945],[-425,945]],"h":110,"tint":"quilt"},{"kind":"box","at":[0,1550,970],"size":[920,60,40],"round":0,"tint":"frame"},{"kind":"box","at":[0,1550,-970],"size":[920,60,40],"round":0,"tint":"frame"},{"kind":"box","at":[470,500,645],"size":[40,35,600],"round":0,"tint":"frame"},{"kind":"box","at":[470,800,645],"size":[40,35,600],"round":0,"tint":"frame"},{"kind":"box","at":[470,1100,645],"size":[40,35,600],"round":0,"tint":"frame"},{"kind":"box","at":[470,866,345],"size":[40,768,40],"round":0,"tint":"frame"}],"round":15,"palette":{"frame":"#c49a63","linen":"#ece3cf","quilt":"#b0573a"},"tags":["furniture","bed","sleep","bunk"]}},"text":{"card":"A bunk bed: two berths, one above the other, with a ladder; two Souls move it.","bed":"bed","sleep":"sleep","bunk_bed":"bunk bed","lower_bunk":"lower bunk","upper_bunk":"upper bunk","top_bunk":"top bunk"},"card":{"text":"card","category":"bed","synonyms":["bunk_bed"],"parts":[{"name":"lower_bunk","at":"lower"},{"name":"upper_bunk","aka":["top_bunk"],"at":"upper"}]}}, ownFile = join(dir, 'own-bunk.json'); old.kind = 'mine:bunk'; writeFileSync(ownFile, JSON.stringify(old)); const defined = await god('define', ownFile); say('a bunk of their own, as it was', { answer: brief(defined) }); const mine = defined.name ?? defined.full ?? defined.defines ?? defined.kind ?? 'mine:bunk';
  say('what define said', { defined: JSON.stringify(defined).slice(0, 600) }); say('their own stands', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: mine, in: ground, at: [14, 0, 72], yaw: 0 }]))) });
  say('a bed', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:bed', in: ground, at: [14, 0, 60], yaw: 0 }, { op: 'place', name: 2, kind: 'eden:bunk', in: ground, at: [14, 0, 66], yaw: 0 }]))) }); await god.quit(); const there = (kind, z) => [...viewer.nodes.values()].some((n) => n.kind.startsWith(kind) && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - z) < 1);
  await viewer.until(() => there('eden:bed', 60) && there('eden:bunk', 66), 90_000); await sleep(3000);
  const it = [...viewer.nodes.values()].find((n) => n.kind.startsWith('eden:bed') && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 60) < 1); say('it stands', { found: !!it, pos: it?.pos }); const key = clientKey(it.id), two = [...viewer.nodes.values()].find((n) => n.kind.startsWith('eden:bunk') && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 66) < 1); say('the bunk stands', { found: !!two }); const up = clientKey(two.id);
  await Promise.all([act(ada, 'ada comes', 'walk:18,69'), act(bo, 'bo comes', 'walk:17.5,64'), act(cy, 'cy comes', 'walk:17,66')]);
  const live = async (name, seconds, does, position = [10.3, 1.9, 61.6], target = [13.3, 0.6, 59.8]) => {
    await place(); let done = Promise.resolve();
    try { const c = await capture({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: '1280x720', fps: 60, seconds, settle: 12, hour: '15:00', preset: 'fast', shot: cameraShot({ fixed: { position, target, fov: 46 } }, seconds, 16 / 9), log: () => {}, onPlay: () => { done = sleep(800).then(does).catch((e) => say('not done', { why: String(e).slice(0, 200) })); } }); say('filmed live', { name, seconds: c.seconds, frames: c.pacing?.frames, fps: c.pacing?.fps, errors: c.pageErrors?.length }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
    await done;
  };
  const eye = [17.6, 2.1, 64.2], to = [14.1, 1.0, 66.1];
  await act(cy, 'cy in the lower', `lie:${up}`, 'berth=lower');
  await live('upper-over-somebody', 28, async () => { await act(ada, 'ada up over cy', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(ada, 'ada down over cy', 'rise'); }, eye, to);
  await live('upper-small-over-somebody', 34, async () => { await act(ada, 'ada makes room', 'walk:18,69'); await act(bo, 'bo up over cy', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(bo, 'bo down over cy', 'walk:17.5,64'); }, eye, to);
  await act(cy, 'cy gets up', 'walk:17,66'); await act(bo, 'bo away', 'walk:17.5,64');
  await live('upper-tall', 28, async () => { await act(ada, 'ada up', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(ada, 'ada down', 'walk:18,69'); }, eye, to);
  if (!process.env.ALL_SHOTS) return;
  await live('upper-small', 28, async () => { await act(bo, 'bo up', `lie:${up}`, 'berth=upper'); await sleep(3000); await act(bo, 'bo rises', 'rise'); }, [17.6, 2.1, 68.2], to);
  const own = [...viewer.nodes.values()].find((n) => n.pos && !/ground|body/.test(n.kind) && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 72) < 1); say('their own bunk', { found: !!own, kind: own?.kind });
  if (own) { await act(ada, 'ada to their own', 'walk:18,72'); await live('own-kind-as-it-was', 30, async () => { await act(ada, 'ada up in their own', `lie:${clientKey(own.id)}`, 'berth=upper'); await sleep(3000); await act(ada, 'ada down from their own', 'walk:18,72'); }, [17.6, 2.1, 70.2], [14.1, 1.0, 72.1]); }
  await act(ada, 'ada to the bed', 'walk:10.5,60');
  await live('given-up', 22, async () => { for (const [k, wait] of [[1, 300], [2, 700]]) { const lies = act(ada, `ada lies ${k}`, `lie:${key}`); await viewer.until(() => [...viewer.nodes.values()].some((n) => n.name === 'ada' || n.name === 'Ada'), 2000).catch(() => {}); await sleep(1500 + wait); say(`ada stops ${k}`, { answer: brief(await ada.cli('stop')) }); await sleep(1200); await act(ada, `ada off ${k}`, 'walk:10.5,60'); await lies.catch(() => {}); await sleep(1500); } });
}
/** #11367: a creator's own bunk, made from the entry as it was, in the open; and a climb into the upper place given up. */
async function ownbunk() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), ada = await seat('ada'), T = {}, f = join(dir, 'ada.json'); writeFileSync(f, JSON.stringify({ frame: 'fem', height: 1.7, hair: 'bob', hair1: 'auburn', top1: 'red', bottom1: 'denim' })); say('ada dresses', { answer: brief(await ada.cli('look', 'set', f)) });
  const act = async (s, k, ...x) => { T[k] = Date.now(); const a = await s.cli('act', ...x, '--wait'); say(k, { at: T[k], took: Date.now() - T[k], answer: brief(a) }); return a; };
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir }); let ground = null;
  for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  const old = {"format":"souls-entry/1","kind":"eden:bunk","owner":"thing","state":{"carry_crew":{"n":29,"type":"int","unit":"count","default":2,"audience":{"rule":"everyone"}}},"links":{"sleeper":{"n":1,"from":"body","most":2,"audience":{"rule":"everyone"}}},"points":{"side":{"role":"stand","at_mm":[805,0,0],"yaw_mdeg":270000},"ladder":{"role":"stand","at_mm":[805,0,600],"yaw_mdeg":270000},"grip_head":{"role":"grip","at_mm":[0,900,-970],"hand_offsets_mm":[[-435,0,0],[435,0,0]]},"grip_foot":{"role":"grip","at_mm":[0,900,970],"hand_offsets_mm":[[-435,0,0],[435,0,0]]}},"slots":{"lower":{"admits":"body","posture":"lie","most":1,"at_mm":[0,480,0],"stand":"side"},"upper":{"admits":"body","posture":"lie","most":1,"at_mm":[0,1430,0],"stand":"ladder"}},"geometry":{"bounds_mm":[1010,1800,2010]},"forms":{"lie":{"who":"anyone","starts":"act","takes":{"berth":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},"needs":[{"need":"slot_free","slot":{"arg":"berth"}}],"steps":[{"step":"walk_to","point":{"arg":"berth"}},{"step":"sit","slot":{"arg":"berth"}}],"effects":[{"change":"reparent","what":"actor","into":{"arg":"berth"},"event":"lay_down"},{"change":"link","link":"sleeper","from":"actor","event":"lying_in"}]},"sleep":{"who":"anyone","starts":"act","takes":{"berth":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},"needs":[{"need":"slot_free","slot":{"arg":"berth"}}],"steps":[{"step":"walk_to","point":{"arg":"berth"}},{"step":"sit","slot":{"arg":"berth"}}],"effects":[{"change":"reparent","what":"actor","into":{"arg":"berth"},"event":"fell_asleep"},{"change":"link","link":"sleeper","from":"actor","event":"lying_in"}]},"get_up":{"who":{"link":"sleeper"},"starts":"act","needs":[{"need":"linked","link":"sleeper"}],"steps":[{"step":"rise"}],"effects":[{"change":"unlink","link":"sleeper","from":"actor","event":"got_up"},{"change":"reparent","what":"actor","into":"here","event":"stood_by"}]}},"motion":{"how":"two_souls"},"loose":{"ever":true},"looks":{"model":"look:bunk","shape":{"shapes":[{"kind":"box","at":[-470,900,-970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"box","at":[470,900,-970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"box","at":[-470,900,970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"box","at":[470,900,970],"size":[70,1800,70],"round":0,"tint":"frame"},{"kind":"extrude","at":[0,280,0],"polygon":[[-445,-975],[445,-975],[445,975],[-445,975]],"h":40,"tint":"frame"},{"kind":"extrude","at":[0,345,0],"polygon":[[-425,-945],[425,-945],[425,945],[-425,945]],"h":110,"tint":"linen"},{"kind":"extrude","at":[0,1230,0],"polygon":[[-445,-975],[445,-975],[445,975],[-445,975]],"h":40,"tint":"frame"},{"kind":"extrude","at":[0,1295,0],"polygon":[[-425,-945],[425,-945],[425,945],[-425,945]],"h":110,"tint":"quilt"},{"kind":"box","at":[0,1550,970],"size":[920,60,40],"round":0,"tint":"frame"},{"kind":"box","at":[0,1550,-970],"size":[920,60,40],"round":0,"tint":"frame"},{"kind":"box","at":[470,500,645],"size":[40,35,600],"round":0,"tint":"frame"},{"kind":"box","at":[470,800,645],"size":[40,35,600],"round":0,"tint":"frame"},{"kind":"box","at":[470,1100,645],"size":[40,35,600],"round":0,"tint":"frame"},{"kind":"box","at":[470,866,345],"size":[40,768,40],"round":0,"tint":"frame"}],"round":15,"palette":{"frame":"#c49a63","linen":"#ece3cf","quilt":"#b0573a"},"tags":["furniture","bed","sleep","bunk"]}},"text":{"card":"A bunk bed: two berths, one above the other, with a ladder; two Souls move it.","bed":"bed","sleep":"sleep","bunk_bed":"bunk bed","lower_bunk":"lower bunk","upper_bunk":"upper bunk","top_bunk":"top bunk"},"card":{"text":"card","category":"bed","synonyms":["bunk_bed"],"parts":[{"name":"lower_bunk","at":"lower"},{"name":"upper_bunk","aka":["top_bunk"],"at":"upper"}]}}, ownFile = join(dir, 'own-bunk.json'); old.kind = 'mine:bunk'; writeFileSync(ownFile, JSON.stringify(old)); const defined = await god('define', ownFile), mine = [defined.defines].flat()[0]; say('defined', { mine });
  say('they stand', { answer: brief(await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: mine, in: ground, at: [14, 0, 66], yaw: 0 }, { op: 'place', name: 2, kind: 'eden:bunk', in: ground, at: [14, 0, 60], yaw: 0 }]))) }); await god.quit(); await sleep(3000);
  const near = (z) => [...viewer.nodes.values()].find((n) => /bunk/.test(n.kind) && n.pos && Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - z) < 1), own = clientKey(near(66).id), lib = clientKey(near(60).id); await act(ada, 'ada comes', 'walk:18,69');
  const live = async (name, seconds, does, position, target) => {
    await place(); let done = Promise.resolve();
    try { const c = await capture({ url: `${page.page}?weather=clear`, out: join(OUT, `${name}.mp4`), size: '1280x720', fps: 60, seconds, settle: 12, hour: '15:00', preset: 'fast', shot: cameraShot({ fixed: { position, target, fov: 46 } }, seconds, 16 / 9), log: () => {}, onPlay: () => { done = sleep(800).then(does).catch((e) => say('not done', { why: String(e).slice(0, 200) })); } }); say('filmed live', { name, seconds: c.seconds, fps: c.pacing?.fps, errors: c.pageErrors?.length }); }
    catch (e) { say('not filmed', { name, why: String(e.message ?? e).slice(0, 400) }); } finally { turn?.release(); turn = null; }
    await done;
  };
  await live('own-kind-as-it-was', 28, async () => { await act(ada, 'ada up in their own', `lie:${own}`, 'berth=upper'); await sleep(3000); await act(ada, 'ada down from their own', 'walk:18,69'); }, [17.6, 2.1, 64.2], [14.1, 1.0, 66.1]);
  await act(ada, 'ada to the other', 'walk:14.9,60.6');
  await live('climb-given-up', 34, async () => { for (const [k, wait] of [[1, 2200], [2, 3300], [3, 3900]]) { const lies = act(ada, `ada climbs ${k}`, `lie:${lib}`, 'berth=upper'); await sleep(wait); const a = await ada.cli('stop'); say(`ada stops ${k}`, { wait, answer: JSON.stringify(a).slice(0, 500) }); await lies.catch(() => {}); await sleep(5500); } }, [17.6, 2.1, 58.2], [14.1, 1.0, 60.1]);
}
let bad = 0;
try {
  if (what === 'crowd') process.env.V2_SEED_SOULS = '80';
  page = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(dir, 'world'), timeoutMs: 500_000, log: () => {} }); say('the world and its page run', { commit: process.env.SCENE_OF ?? null });
  viewer = await streamViewer({ world: page.world }); await viewer.until((v) => v.nodes.size > 100, 60_000);
  { // every part as the page's own reader gets it, to be played again in a test
    const { appendFileSync } = await import('node:fs'), log = join(OUT, 'parts.jsonl'), was = globalThis.self.postMessage, plain = (k, x) => (typeof x === 'bigint' ? Number(x) : x instanceof Map ? { map: [...x] } : x instanceof Set ? { set: [...x] } : ArrayBuffer.isView(x) ? { b64: Buffer.from(x.buffer, x.byteOffset, x.byteLength).toString('base64') } : x);
    appendFileSync(log, JSON.stringify({ t: 'snapshot', s: { nodes: [...viewer.nodes.values()].filter((n) => !n.pos || Math.hypot(n.pos[0] / 1e6 - 14, n.pos[2] / 1e6 - 66) < 30), removed: [] } }, plain) + '\n');
    globalThis.self.postMessage = (m) => { try { if (m.t === 'part' || m.t === 'snapshot') appendFileSync(log, JSON.stringify({ now: Date.now(), ...m }, plain) + '\n'); } catch (e) { say('not logged', { why: String(e) }); } was(m); };
  }
  await ({ berths, boat, works, castoff, hands, crowd, follow, gene, float, oars, grips, seesaw, saw, push, bed, bunk, pack, upper: pack, bedtold: pack, ownbunk, two, swing, rides, sawback: two }[what] ?? easel)();
} catch (e) { bad = 1; say('failed', { why: String(e?.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 1200) }); }
finally { await end(); closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
