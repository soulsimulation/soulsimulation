// TRIAL, never merged: a page opened while a car drives, and the stream of that opening, whole (a local world, stand-ins).
import { mkdirSync, readFileSync, rmSync, writeFileSync, appendFileSync, copyFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { createRequire } from 'node:module';
import { setTimeout as sleep } from 'node:timers/promises';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { pairSeat } from '../../tools/playtest/arena/new-engine/seat.mjs';
import { pairCreator } from '../../tools/playtest/rack-bay/rack-bay.mjs';
const { chromium } = createRequire(process.cwd() + '/apps/web/package.json')('@playwright/test');
const dir = resolve('.local/late'), OUT = process.env.LATE_OUT; rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true }); mkdirSync(OUT, { recursive: true });
const t0 = Date.now(), say = (note, f = {}) => { const l = JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), note, ...f }); console.log('LATE ' + l); appendFileSync(join(OUT, 'late.jsonl'), l + '\n'); };
const t = JSON.parse(readFileSync('worlds/templates/mars-camp.json', 'utf8'));
for (const b of t.batches) for (const o of b.ops ?? []) { if (o.name === 'desert-scatter-2') o.shape = { area: [[-34, 54], [24, 54], [24, 74], [-34, 74]] }; if (o.name === 'desert-scatter-4') o.shape = { area: [[34, -32], [90, -32], [90, 30], [34, 30]] }; }
const template = join(dir, 'template.json'); writeFileSync(template, JSON.stringify(t));
let bad = 0, page, going = true, b; const seats = [];
try {
  page = await startOldPage({ template, dir: join(dir, 'world'), pinnedArtifacts: true, timeoutMs: 900_000, log: (s) => say('start', { s: String(s).slice(0, 200) }) }); say('page', {});
  const god = await pairCreator({ world: page.world, worldDir: page.world.dir, dir });
  let ground = null; for (let i = 0; i < 60 && !ground; i++) { ground = ((await god('describe')).nodes ?? []).find((n) => /ground/.test(n.kind ?? ''))?.id ?? null; if (!ground) await sleep(500); }
  const put = await god('batch', JSON.stringify([{ op: 'place', name: 1, kind: 'eden:open_car', in: ground, at: [30, 0, 42] }])); say('a car put down by the creator', { put: JSON.stringify(put).slice(0, 400) });
  const seat = async (name) => { const s = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: name.toLowerCase(), name }); seats.push(s); await s.cli('profile', 'name', name); say(`${name} joined`, { body: (await s.join()).body }); return s; };
  const ada = await seat('Ada'), bo = await seat('Bo');
  let car; for (let i = 0; i < 40 && !car; i++) { const f = (await ada.cli('find', 'car')).found ?? []; car = f.find((r) => /open_car/.test(r.kind))?.id; if (!car) await sleep(1000); } say('car', { car });
  b = await chromium.launch({ headless: true, channel: 'chromium', args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const open = async (name, view = 'eye=-10,14,75&at=-10,1,42') => {
    const c = await b.newContext({ viewport: { width: 640, height: 360 }, serviceWorkers: 'block' }), p = await c.newPage(), at = Date.now(); let k = 0; mkdirSync(join(OUT, name), { recursive: true });
    c.on('response', async (r) => { const u = new URL(r.url()); if (!/\/(views|stream|v2)\//.test(u.pathname) || /\.(js|css|glb|wasm|png|jpg|ktx2)$/.test(u.pathname)) return; const i = k++; try { const body = await r.body(); writeFileSync(join(OUT, name, `${String(i).padStart(4, '0')}.bin`), body); appendFileSync(join(OUT, name, 'index.jsonl'), JSON.stringify({ i, ms: Date.now() - at, wall: Date.now(), status: r.status(), path: u.pathname, bytes: body.length }) + '\n'); } catch { /* the page went */ } });
    await p.goto(`${page.page}?hour=12:00&weather=clear&${view}`, { waitUntil: 'domcontentloaded' }); say(`${name}: opened`, { wall: at });
    await p.waitForFunction(() => !!window.__soulsV2?.souls?.size && !!window.__soulsEntity?.layer?.drawn?.size, null, { timeout: 180_000 }).catch(() => say(`${name}: no layer`));
    return p;
  };
  const look = async (p, name) => say(name, await p.evaluate(() => { const L = window.__soulsEntity.layer, v = (q) => q && (Array.isArray(q) ? q : [q.x, q.y, q.z]).map((n) => +n.toFixed(1)); const cars = [...(L.drawn ?? [])].filter(([id]) => /^e_v/.test(id)).map(([id, d]) => [id, v(L.overrides?.get(id)) ?? v(d.obj.position)]);
    return { cars, tick: window.__soulsV2.takes?.serverTick, souls: [...window.__soulsV2.souls.values()].filter((x) => /Ada|Bo/.test(x.name)).map((x) => JSON.parse(JSON.stringify(x, (key, q) => (typeof q === 'bigint' ? String(q) : typeof q === 'object' && q && key && !Array.isArray(q) ? '{}' : q)))) }; }).catch((e) => ({ why: String(e).slice(0, 200) })));
  const early = await open('early'); await look(early, 'early, before anybody gets in');
  const wheel = await ada.cli('act', `ride:${car}`, '--wait'); say('ada takes the wheel', { wall: Date.now(), a: JSON.stringify(wheel).slice(0, 400) }); if (wheel?.ok !== true) throw Error('nobody drives');
  say('bo gets on', { a: JSON.stringify(await bo.cli('act', `board:${car}`, '--wait')).slice(0, 300) });
  const stood = await open('stood', 'eye=36,3.2,48&at=30,1,42');
  for (let i = 0; i < 8; i++) { await look(stood, 'stood, opened with the driver in the standing car'); await look(early, 'early, beside stood'); await stood.screenshot({ path: join(OUT, `stood-${i}.png`) }).catch(() => {}); if (i === 0) await early.screenshot({ path: join(OUT, 'early-beside-stood.png') }).catch(() => {}); await sleep(4000); }
  const drive = (async () => { for (let i = 0; going; i++) { const a = await ada.cli('act', `drive:${i % 2 ? '30,42' : '-48,42'}`, '--wait'); if (i < 3 || a?.ok !== true) say('drive', { i, a: JSON.stringify(a).slice(0, 260) }); if (a?.ok !== true) await sleep(2000); } })();
  const spot = () => early.evaluate(() => { const L = window.__soulsEntity.layer; for (const [id, d] of L.drawn) if (/^e_v/.test(id)) { const o = L.overrides?.get(id) ?? d.obj.position; return Array.isArray(o) ? o : [o.x, o.y, o.z]; } return null; });
  let moved = 0; for (let i = 0; i < 40 && moved < 5; i++) { const q = await spot(); moved = q ? Math.hypot(q[0] - 30, q[2] - 42) : 0; if (moved < 5) await sleep(1000); }
  await look(early, 'early, while it drives'); if (moved < 5) throw Error('the car did not go'); say('it goes', { wall: Date.now(), metres: +moved.toFixed(1) });
  for (let i = 0; i < 4; i++) { await look(stood, 'stood, now it drives'); await stood.screenshot({ path: join(OUT, `stood-drives-${i}.png`) }).catch(() => {}); await sleep(3000); } await stood.context().close();
  const names = (p) => p.evaluate(() => { const v = window.__soulsV2, L = window.__soulsEntity.layer, c = v.takes?.chunks?.at(-1), t = c?.take, w = (o) => { o.updateWorldMatrix(true, false); return [12, 13, 14].map((i) => +o.matrixWorld.elements[i].toFixed(2)); };
    const ids = Object.keys(t?.tracks ?? {}), drawn = [...(L.drawn ?? [])].filter(([id]) => /^(e_v|v2_)/.test(id)).map(([id, d]) => [id, w(d.obj)]);
    return { now: Math.round(performance.now()), last: c?.fromTick, server: v.takes?.serverTick, tracks: ids.map((id) => [id.slice(0, 40), !!L.drawn?.has(id), JSON.stringify(t.tracks[id]).slice(0, 90)]), seats: (t?.changes ?? []).filter((x) => x[2] === 'seatIn').map((x) => [x[1].slice(-4), x[3]]), drawn }; }).catch((e) => ({ why: String(e).slice(0, 200) }));
  for (const name of ['late1', 'late2', 'late3']) { const p = await open(name, name === 'late1' ? 'eye=-10,24,82&at=-9,1,46' : 'eye=-10,14,68&at=-9,1,46'); for (let i = 0; i < 24; i++) { say(name + ' names', { i, ...(await names(p)) }); await p.screenshot({ path: join(OUT, `${name}-${String(i).padStart(2, '0')}.png`) }).catch(() => {}); if (i > 11) await sleep(700); } await look(early, `early, beside ${name}`); await p.context().close(); }
  going = false; await Promise.race([drive, sleep(20_000)]);
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).slice(0, 1200) }); }
finally { going = false; await b?.close().catch(() => {}); for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
process.exit(bad);
