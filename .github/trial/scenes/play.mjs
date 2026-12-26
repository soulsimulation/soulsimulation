// TRIAL, never merged: two scenes of a fresh Eden world with scripted Souls, seen on its page as they happen, then again
// from the world's history: a picture saved on an easel, and a rowing boat rowed over the lake.
//   node .github/trial/scenes/play.mjs easel|works|boat
import { copyFileSync, mkdirSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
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

const what = process.argv[2] ?? 'easel', dir = what === 'trips' && process.env.TMPDIR ? join(process.env.TMPDIR, 'scene') : resolve(`.local/scene-${what}`), OUT = process.env.LOOKS_OUT ?? dir;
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
const SPOTS = { ...Object.fromEntries(Object.entries(EASELS).map(([n, [x, z]]) => [n, [/easel/, x, z]])), 'land-west-lake-rowboat': [/rowing_boat/, -130, 23] }, ids = new Map();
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
  turn = await take({ who: process.env.LOOKS_LANE ?? 'l4', run: process.env.LOOKS_RUN ?? '', only: 0 }); process.env.LOOKS_CARD = String(turn.card); say('browser place', { card: turn.card });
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
  // where it is at a moment: on the newest course that has begun by then (a course says where it stands before it begins)
  const spot = (c, m) => Array.from(courseAt(c, BigInt(Math.round(m)) * 1000n)).slice(0, 3).map((x) => Number(x) / 1e6), home = where();
  const begins = (k) => { const { at, c } = courses[k]; if (courses[k].from) return courses[k].from; const a = spot(c, at - 15_000); let m = at - 15_000; while (m < at + 15_000 && Math.hypot(spot(c, m)[0] - a[0], spot(c, m)[2] - a[2]) < 0.01) m += 20; return courses[k].from = m; };
  const pos = (m) => { for (let k = courses.length - 1; k >= 0; k--) if (begins(k) <= m) return spot(courses[k].c, m); return home; };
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
/** How a boat lies: its hull's lowest point, its rim and the drawn water, in every picture; moored, boarded, left, boarded again and rowed off. One more stands on dry land. */
/** Four trips into the boat below the jetty and out: what the page has of each body, beside what a plain reader of the same stream has. */
async function trips() {
  const NAME = 'land-west-lake-rowboat', sol = await seat('sol'), mia = await seat('mia');
  await viewer.until(() => node(NAME), 60_000); const b = clientKey(node(NAME).id), marks = [], mark = (what) => { marks.push([what, Date.now()]); };
  // the plain reader: every sample and every node of the two bodies, when it was read
  const read = [], who = new Map([[sol.is, 'Sol'], [mia.is, 'Mia']]), nameOf = (id) => who.get(id) ?? who.get(clientKey(id)) ?? null, inner = globalThis.self, post = inner.postMessage;
  inner.postMessage = (m) => {
    if (m.t === 'part') {
      for (const [id, frame, slot, at, x, y, z] of m.p.samples ?? []) { const n = nameOf(id); if (n) read.push([Date.now(), n, 's', at, +(x / 1e6).toFixed(3), +(y / 1e6).toFixed(3), +(z / 1e6).toFixed(3), slot ?? null, clientKey(node(NAME)?.id ?? '') === clientKey(frame) ? 'boat' : 'ground']); }
      for (const q of m.p.nodes ?? []) { const n = nameOf(q.id); if (n) read.push([Date.now(), n, 'n', q.at ?? m.p.to, ...(q.pos ?? []).map((x) => +(x / 1e6).toFixed(3)), q.slot ?? null, clientKey(q.parent ?? '') === b ? 'boat' : 'ground']); }
      read.push([Date.now(), null, 'p', m.p.to]);
    } else if (m.t !== 'part') read.push([Date.now(), null, m.t, m.t === 'pointer' ? m.p?.newestTo ?? null : null]);
    post(m);
  };
  await sol.cli('act', 'walk:-125.5,24.3', '--wait'); await mia.cli('act', 'walk:-124,27.6', '--wait'); await place(); await start();
  let walking = true; const pace = (async () => { for (let k = 0; walking; k++) { await mia.cli('act', `walk:${k % 2 ? '-124' : '-118'},${k % 2 ? 27.2 : 26.4}`, '--wait').catch(() => {}); } })();
  const heard = [];
  const look = async () => {
    const a = await open({ eye: [-118, 3.4, 18], at: [-127, -0.4, 24.4] });
    a.p.on('console', (m) => { if (['error', 'warning'].includes(m.type())) heard.push([Date.now(), m.text().replace(/\w+:\/\/\S+/g, '<url>').slice(0, 300)]); }); a.p.on('pageerror', (e) => heard.push([Date.now(), 'pageerror ' + String(e.message).slice(0, 300)])); a.p.on('requestfailed', (r) => heard.push([Date.now(), 'failed ' + r.resourceType() + ' ' + r.failure()?.errorText]));
    await a.p.evaluate(() => {
      const s = window.__soulsEntity, rec = window.__rec = { rows: [], stop: false }; let drew = -1, last = 0;
      const step = () => {
        if (rec.stop) return; requestAnimationFrame(step); const now = Date.now(); if (s.renderer.info.render.frame === drew || now - last < 90) return; drew = s.renderer.info.render.frame; last = now;
        const V = window.__soulsV2, T = s.transportFrame?.(), of = (n) => { const x = [...(V?.souls?.values?.() ?? [])].find((q) => q.name === n), f = x && T?.entities?.[x.entityId]; return f ? [...f.p.map((c) => +c.toFixed(3)), f.state?.seatIn ? 1 : 0, f.activity ?? null] : null; };
        rec.rows.push([now, V?.newestTo ?? null, T?.tick ?? null, V?.parts ?? null, V?.error ?? null, of('Sol'), of('Mia')]);
      };
      requestAnimationFrame(step);
    });
    return a;
  };
  const rows = [], take = async (a) => { rows.push(...await a.p.evaluate(() => { const r = window.__rec.rows; window.__rec.rows = []; return r; })); };
  const save = () => writeFileSync(join(OUT, `trips-rows.json`), JSON.stringify({ marks, heard, rows, read, errors: viewer.errors }));
  let a = await look(); await sleep(3000);
  const wrong = async () => { await take(a); const r = rows.at(-1), t = read.findLast((x) => x[1] === 'Sol' && x[8] === 'ground'); return !r?.[5] || !t ? null : +Math.hypot(r[5][0] - t[4], r[5][2] - t[6]).toFixed(2); };
  for (let n = 1; n <= Number(process.env.TRIPS ?? 4); n++) {
    mark('boards' + n); let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt');
    mark('sits' + n); await sleep(4000); await still(a.p, 'seated-' + n);
    mark('leaves' + n); const off = await sol.cli('act', 'walk:-125.5,24.3', '--wait'); mark('ashore' + n); await sleep(4000); await still(a.p, 'ashore-' + n);
    let w = await wrong(); say('trip', { n, in: brief(on), out: brief(off), pageOffBy: w });
    if (w === null || w > 0.5) {
      mark('wrong' + n); for (let k = 0; k < 12 && (w === null || w > 0.5); k++) { await sleep(5000); w = await wrong(); }
      await still(a.p, 'later-' + n); say(w !== null && w <= 0.5 ? 'the page caught up by itself' : 'the page is still wrong after a minute', { n, pageOffBy: w, afterMs: Date.now() - marks.at(-1)[1] });
      if (w === null || w > 0.5) { mark('anew' + n); await a.close(); a = await look(); await sleep(3000); w = await wrong(); await still(a.p, 'anew-' + n); say('the page opened anew', { n, pageOffBy: w }); }
    }
    save();
  }
  // the stream stands still for HOLD seconds as a page sees it: no new part, the pointer as it was; then everything at once
  for (const hold of (process.env.HOLD ?? '').split(',').filter(Boolean).map(Number)) {
    const ctx = a.p.context(), views = /\/views\/.*everyone\//; let stale = null, from = null, kept = 0; const was = await a.p.evaluate(() => performance.timeOrigin);
    const said = async () => a.p.evaluate(() => (document.body.innerText.match(/[^\n]*(not available right now|Catching up|out of step|waiting for the world)[^\n]*/g) ?? []).join(' | '));
    await ctx.route(views, async (route) => {
      const url = route.request().url(), file = url.split('?')[0].split('/everyone/')[1] ?? '', no = () => { kept++; return route.fulfill({ status: 404, body: '', headers: stale ? { 'x-souls-pointer': stale.toString('base64') } : {} }); };
      if (file === 'pointer' || /\/pointer$/.test(file)) { if (!stale) { const q = await route.fetch(); stale = await q.body(); return route.fulfill({ response: q, body: stale }); } return route.fulfill({ status: 200, body: stale }); }
      const m = /g\/[^/]+\/(?:\d+-)?(\d+)(?:\.\w+)?$/.exec(file); if (!m) return route.continue(); if (from === null) from = Number(m[1]); return Number(m[1]) >= from ? no() : route.continue();
    });
    mark('held' + hold); const t = Date.now(), log = []; const goes = (async () => { await sol.cli('act', `ride:${b}`, '--wait'); await sleep(3000); await sol.cli('act', 'walk:-125.5,24.3', '--wait'); })().catch(() => {});
    let shot = 0; while (Date.now() - t < hold * 1000) { await sleep(1000); log.push([Date.now() - t, await said()]); if (!shot && Date.now() - t > hold * 700) { shot = 1; await still(a.p, `held-${hold}`); } }
    await ctx.unroute(views); mark('freed' + hold); await goes; const f = Date.now(); let w = null, right = null;
    for (let k = 0; k < 120; k++) { await sleep(500); log.push([Date.now() - t, await said()]); w = await wrong(); if (w !== null && w <= 0.5 && right === null) right = Date.now() - marks.at(-1)[1]; if (right !== null && k > 20) break; }
    await still(a.p, `freed-${hold}`); const words = []; for (const [at, x] of log) if (x !== words.at(-1)?.[1]) words.push([at, x]);
    say('held', { hold, kept, from, rightAfterMs: right, pageOffBy: w, sameDocument: was === await a.p.evaluate(() => performance.timeOrigin), words }); save();
  }
  walking = false; await take(a); mark('end'); save();
  // when each part of the stream was written, and what the world said meanwhile
  const at = join(dir, 'world/world/world/views'), parts = readdirSync(at, { recursive: true }).filter((f) => /everyone.*\/\d+$/.test(f)).map((f) => [Number(f.split('/').pop()), +(statSync(join(at, f)).mtimeMs / 1000).toFixed(3)]).sort((x, y) => x[1] - y[1]);
  writeFileSync(join(OUT, 'parts.json'), JSON.stringify(parts)); copyFileSync(join(dir, 'world/world/logs/worldd.log'), join(OUT, 'worldd.log.txt')); say('parts', { n: parts.length, disk: dir.startsWith('/tmp') ? 'system disk' : 'checkout' });
 say('heard', { heard: heard.slice(0, 30), readErrors: viewer.errors }); await a.close(); await end(); await Promise.race([pace, sleep(20_000)]);
}
async function float() {
  const { pairCreator } = await import('../../../tools/playtest/rack-bay/rack-bay.mjs'), NAME = 'land-west-lake-rowboat', sol = await seat('sol');
  await viewer.until(() => node(NAME), 60_000); const b = clientKey(node(NAME).id), marks = [], mark = (what) => { marks.push([what, Date.now()]); };
  let ground = null; const dry = null, free = null;
  await sol.cli('act', 'walk:-125.5,24.3', '--wait'); await place(); await start(); const a = await open({ eye: [-126.4, 0.2, 21], at: [-130, -1.6, 23.5] }), own = node(NAME).origin ?? ''; const heard = []; a.p.on('console', (m) => { if (['error', 'warning'].includes(m.type())) heard.push([Date.now(), m.text().replace(/\w+:\/\/\S+/g, '<url>').slice(0, 300)]); }); a.p.on('pageerror', (e) => heard.push([Date.now(), 'pageerror ' + String(e.message).slice(0, 300)])); a.p.on('requestfailed', (r) => heard.push([Date.now(), 'failed ' + r.resourceType() + ' ' + r.failure()?.errorText]));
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
      rec.rows.push([Date.now(), lie(s.layer.drawn.get(id)?.obj), hips?.map((x) => +x.toFixed(3)) ?? null, Number.isFinite(foot) ? +foot.toFixed(3) : null, f?.activity ?? null, f?.state?.seatIn ? 1 : 0, f?.p?.[1] ?? null, off(id), free ? off(free) : null, window.__soulsV2?.newestTo ?? null, s.transportFrame?.()?.tick ?? null, f?.p?.[0] ?? null]);
      if (dry && rec.rows.length % 30 === 1) { const o = s.layer.drawn.get(dry)?.obj; if (o) rec.dry = [lie(o), s.layer.contextGroundAt?.(o.position.x, o.position.z) ?? s.layer.groundAt(o.position.x, o.position.z)]; }
    };
    requestAnimationFrame(step);
  }, { own, made: entityId(node(NAME).id), dry: dry ? entityId(dry.id) : null, free: free ? entityId(free.id) : null });
  const board = async () => { let on = await sol.cli('act', `ride:${b}`, '--wait'); for (let k = 0; k < 4 && on?.stillRunning; k++) on = await sol.cli('receipt'); say('at the oars', { answer: brief(on) }); };
  await sleep(4000);
  for (let n = 1; n <= 4; n++) {
    mark('boards' + n); await board(); mark('sits' + n); await sleep(5000); await still(a.p, 'seated-' + n);
    mark('leaves' + n); say('steps out', { n, answer: brief(await sol.cli('act', 'walk:-125.5,24.3', '--wait')) }); mark('ashore' + n); await sleep(4000); await still(a.p, 'ashore-' + n);
  }
  mark('rows'); mark('end');
  const got = await a.p.evaluate(() => { const r = window.__rec; r.stop = true; return r; }); writeFileSync(join(OUT, 'float-rows.json'), JSON.stringify({ marks, heard, ...got }));
  const T = Object.fromEntries(marks), sum = (from, to) => { const g = got.rows.filter((r) => r[0] > from && r[0] < to && r[1]?.[2] != null).map((r) => r[1]); if (!g.length) return null; const low = g.map((x) => x[0] - x[2]), rim = g.map((x) => x[1] - x[2]); const m = (l) => [Math.min(...l), l.reduce((p, q) => p + q, 0) / l.length, Math.max(...l)].map((x) => +x.toFixed(3)); return { pictures: g.length, water: g[0][2], lowestFromWater: m(low), rimFromWater: m(rim) }; };
  say('marks', T);
  say('heard', { heard: heard.slice(0, 40) }); await a.close(); await end();
}
let bad = 0;
try {
  if (what === 'crowd') process.env.V2_SEED_SOULS = '80';
  page = await startOldPage({ template: 'worlds/templates/eden-2026.json', dir: join(dir, 'world'), timeoutMs: 500_000, log: () => {} }); say('the world and its page run', { commit: process.env.SCENE_OF ?? null });
  viewer = await streamViewer({ world: page.world }); await viewer.until((v) => v.nodes.size > 100, 60_000);
  await ({ boat, works, castoff, hands, crowd, follow, gene, float, oars, trips }[what] ?? easel)();
} catch (e) { bad = 1; say('failed', { why: String(e?.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 1200) }); }
finally { await end(); closeViewers(); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
