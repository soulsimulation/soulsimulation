// Two at the front of a moored sailboat, two asleep under pulled-up covers, on a built page (#11201, lane L17).
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
export async function seats(c) {
  const { page, god, world, sleep, say, shot, out, join, facts, save, waitLive, work, SRC, PKG, ground, A } = c, w = world.world; facts.steps = [];
  const act = async (name, ...ways) => {
    const dir = join(work, `seat-${name}`), home = join(dir, '.souls'); mkdirSync(home, { recursive: true });
    const env = { PATH: process.env.PATH, HOME: dir, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR };
    const run = (file, args, onText) => new Promise((ok) => { const p = spawn(process.execPath, [join(SRC, file), ...args], { env, cwd: dir, stdio: ['ignore', 'pipe', 'pipe'] }); let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), 120_000);
      p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, o, e }); }); });
    let approved = false;
    const paired = await run('pair/pair.mjs', ['--directory', w.directory, '--world', world.slug, '--gateway', w.gateway, '--device', name, '--label', name, '--name', name], async (o) => {
      const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.code && j?.step !== 'done'); if (!asked || approved) return; approved = true;
      const r = await fetch(new URL('/v1/pair/approve', w.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: `${name.toLowerCase()}-owner` }) }); if (r.status !== 200) say('approval', name, r.status, (await r.text()).slice(0, 200)); });
    if (paired.code) { say('pairing', name, (paired.o + paired.e).slice(-300)); return; }
    await run('cli/souls.mjs', ['start']); await sleep(1500);
    for (const w of ways) { const r = await run('cli/souls.mjs', ['act', ...w, '--wait']); say(name, w.join(' '), (r.o + r.e).slice(-500)); facts.steps.push({ name, words: w, says: (r.o + r.e).slice(-900) }); save(); if (/"phase":"done"/.test(r.o)) return; await sleep(1500); }
  };
  const YAW = .6;
  // the world defines both itself, so that the page draws them from their own entries (a library name has the core kit's picture, with no part that moves)
  const own = async (file, name) => { const e = JSON.parse(readFileSync(`content/kinds/${file}.json`, 'utf8')); e.kind = `harbour:${name}`;
    // what a creator's kind may not have is left out; of the boat's places only the two at the front stay, so that the two who board sit there
    const { vehicle: _v, areas: _a, ...most } = e; if (name === 'sailboat') most.slots = { port: e.slots.port, starboard: e.slots.starboard };
    const { howtos: _h, card: _c, motion: _m, loose: _l, ...less } = most, only = (...names) => ({ ...less, forms: Object.fromEntries(Object.entries(less.forms).filter(([n]) => names.includes(n))) });
    const bare = structuredClone(only('board', 'sleep')); if (bare.forms.sleep) { bare.forms.sleep.effects = bare.forms.sleep.effects.filter((x) => x.change !== 'link'); delete bare.links; }
    for (const [k, rec] of [most, less, only('board', 'sleep', 'lie', 'get_up'), bare].entries()) { const at = join(work, `${name}-${k}.json`); writeFileSync(at, JSON.stringify(rec)); const r = await god('define', at); say('define', name, k, JSON.stringify(r.answer ?? (r.out + r.err)).slice(0, 500)); facts.steps.push({ define: name, k, code: r.code, says: JSON.stringify(r.answer ?? r.out).slice(0, 900) }); if (r.code === 0 && r.answer?.ok !== false) return `harbour:${name}`; } return `eden:${name}`; };
  const yacht = await own('vehicles/sailboat', 'sailboat'), cot = await own('rest/bed', 'bed'); facts.kinds = [yacht, cot]; save();
  const place = async (kind, spots) => { for (const at of spots) { const r = await god('place', kind, '--in', ground, '--at', at.join(',')), id = r.answer?.names?.['1'] ?? r.answer?.ids?.[0]; say('place', kind, at.join(','), JSON.stringify(r.answer ?? r.out).slice(0, 300)); if (r.code === 0 && r.answer?.ok !== false && id) return { id, at }; } return null; };
  const aim = async (e, t) => { for (let k = 0; k < 2; k++) { await page.evaluate(([e, t]) => { const s = window.__soulsEntity; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail: { x: t[0], y: t[1], z: t[2], distance: 5 } })); s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(k ? 300 : 2200); await page.evaluate(([e, t]) => { const s = window.__soulsEntity; s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(400); } };
  const boat = await place(yacht, [[-9.8, 41], [-10.4, 41], [-9.4, 41], [-9.8, 38], [-11, 42], [A[0] - 4, A[1]]]), bed = await place(cot, [[A[0] + 4, A[1]], [A[0] + 4, A[1] + 3], A]);
  const round = ([x, y, z]) => [x * Math.cos(YAW) + z * Math.sin(YAW), y, z * Math.cos(YAW) - x * Math.sin(YAW)];
  for (const x of [boat, bed]) if (x) for (const by of ['0,0', '0.02,0']) { const r = await god('move', x.id, '--by', by, '--yaw', String(YAW)); say('turn', by, JSON.stringify(r.answer ?? (r.out + r.err)).slice(0, 400)); if (r.code === 0 && r.answer?.ok !== false) { x.turned = by; break; } }
  facts.placed = { boat, bed }; save();
  // one after the other: each takes the nearest free place, and there are two
  if (boat) for (const n of ['Mina', 'Otis']) await act(n, [`board:${boat.id}`], [`board:${boat.id}`, 'seat=port'], [`board:${boat.id}`, 'seat=starboard'], [`board:${boat.id}`, 'seat=1'], [`board:${boat.id}`, 'seat=2']);
  if (bed) for (const n of ['Juno', 'Theo']) await act(n, [`sleep:${bed.id}`], [`sleep:${bed.id}`, 'side=left'], [`sleep:${bed.id}`, 'side=right']);
  // on the water, not on its bed, with the two in it: at the level the page's own ground gives there
  if (boat) { const at = await page.evaluate(([x, z]) => { const L = window.__soulsEntity.layer, g = L.model.ground(); const inside = (a) => { let c = false; for (let i = 0, j = a.length - 1; i < a.length; j = i++) if ((a[i][1] > z) !== (a[j][1] > z) && x < ((a[j][0] - a[i][0]) * (z - a[i][1])) / (a[j][1] - a[i][1]) + a[i][0]) c = !c; return c; };
      let level = g.seaLevel ?? null; for (const w of g.waters ?? []) if (w.area && inside(w.area)) level = w.level; return { level, bed: L.model.terrain.sample(x, z) }; }, boat.at); boat.water = at; say('water', JSON.stringify(at));
    if (typeof at.level === 'number') for (const y of [at.level, at.level - .05, at.level + .05]) { const r = await god('move', boat.id, '--at', [boat.at[0], y.toFixed(3), boat.at[1]].join(',')), says = JSON.stringify(r.answer ?? (r.out + r.err)).slice(0, 400); say('to the water', y, says); facts.steps.push({ water: y, says }); if (r.code === 0 && r.answer?.ok !== false) { boat.afloat = y; break; } } save(); }
  const base = page.url().replace(/[?#].*/, ''); await page.goto(base + '?hour=12:00'); await waitLive(page, 120); await page.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 90_000 }); await sleep(9000);
  // where each body is by the world's word, and where its hips are drawn
  const where = () => page.evaluate(() => { const v = window.__soulsV2, t = v.takes.chunks.at(-1)?.take, s = window.__soulsEntity, hips = []; s.scene.updateMatrixWorld(true); const V = s.camera.position.constructor;
    s.scene.traverse((o) => { if (o.isBone && /hips|pelvis/i.test(o.name)) { let p = o, who = null; while (p && !(who = [...v.souls.values()].find((x) => p.name === x.entityId))) p = p.parent; hips.push([who?.name ?? '?', ...new V().setFromMatrixPosition(o.matrixWorld).toArray().map((x) => +x.toFixed(3))]); } });
    return { souls: [...v.souls.values()].map((x) => { const e = t?.entities?.[x.entityId], r = t?.tracks?.[x.entityId]?.at(-1); return { name: x.name, doing: x.doing, at: r ? [r[1] / 1000, r[2] / 1000, r[3] / 1000] : null, state: e?.human ?? e?.state ?? null }; }), hips }; });
  // for `s` seconds, ten times a second: how high each one's hips are in the drawn thing's own frame, and how the thing itself lies
  const rides = (at, kind, s) => page.evaluate(async ([at, kind, s]) => {
    const e = window.__soulsEntity, L = e.layer, V = e.camera.position.constructor, v = window.__soulsV2; let best = null;
    for (const [id, d] of L.drawn) { if (!String(L.model.entities.get(id)?.def ?? '').includes(kind) && !String(L.model.entities.get(id)?.def ?? '').startsWith('v2-')) continue; const p = new V().setFromMatrixPosition(d.obj.matrixWorld), far = Math.hypot(p.x - at[0], p.z - at[1]); if (!best || far < best.far) best = { id, obj: d.obj, far }; }
    if (!best) return { found: null, near: [...L.drawn].map(([id, d]) => [id, String(L.model.entities.get(id)?.def ?? ''), d.obj.position.toArray().map((x) => +x.toFixed(2))]).filter((x) => Math.hypot(x[2][0] - at[0], x[2][2] - at[1]) < 3) }; const rows = {}, lies = [];
    for (let k = 0; k < s * 10; k++) { await new Promise((ok) => setTimeout(ok, 100)); await new Promise(requestAnimationFrame); e.scene.updateMatrixWorld(true); const inv = best.obj.matrixWorld.clone().invert(); lies.push([best.obj.rotation.z, best.obj.position.y]);
      e.scene.traverse((o) => { if (!o.isBone || !/hips|pelvis/i.test(o.name)) return; let p = o, who = null; while (p && !(who = [...v.souls.values()].find((x) => p.name === x.entityId))) p = p.parent; if (!who) return; const h = new V().setFromMatrixPosition(o.matrixWorld).applyMatrix4(inv); if (Math.hypot(h.x, h.z) < 3) (rows[who.name] ??= []).push([+h.x.toFixed(3), +h.y.toFixed(3), +h.z.toFixed(3)]); }); }
    const span = (a) => [Math.min(...a), Math.max(...a)].map((x) => +x.toFixed(4));
    return { id: best.id, def: String(L.model.entities.get(best.id)?.def ?? ''), state: L.model.entities.get(best.id)?.state ?? null, far: +best.far.toFixed(2), yaw: +best.obj.rotation.y.toFixed(3), roll: span(lies.map((x) => x[0])), up: span(lies.map((x) => x[1])), hips: Object.fromEntries(Object.entries(rows).map(([n, r]) => [n, { n: r.length, x: span(r.map((h) => h[0])), y: span(r.map((h) => h[1])), z: span(r.map((h) => h[2])), jumps: r.filter((h, i) => i && Math.hypot(...h.map((c, j) => c - r[i - 1][j])) > .05).length }])) };
  }, [at, kind, s]);
  const film = async (name, s) => { const cdp = await page.context().newCDPSession(page), kept = []; cdp.on('Page.screencastFrame', (f) => { void cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {}); kept.push([f.metadata.timestamp, f.data]); });
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 82, everyNthFrame: 1 }); await sleep(s * 1000); await cdp.send('Page.stopScreencast').catch(() => {});
    const dir = join(out, name); mkdirSync(dir, { recursive: true }); kept.forEach((k, i) => writeFileSync(join(dir, String(i).padStart(5, '0') + '.jpg'), Buffer.from(k[1], 'base64'))); writeFileSync(join(dir, 'times.json'), JSON.stringify(kept.map((k) => k[0]))); say('film', name, kept.length); };
  const views = async (tag, at, low, eyes) => { const y0 = await page.evaluate(([x, z]) => { const L = window.__soulsEntity.layer; let y = 0, far = 1.5; for (const [id, d] of L.drawn) if (String(L.model.entities.get(id)?.def ?? '').startsWith('v2-') || /sailboat|bed/.test(String(L.model.entities.get(id)?.def ?? ''))) { const p = d.obj.position, f = Math.hypot(p.x - x, p.z - z); if (f < far) { far = f; y = p.y; } } return y; }, at); say('stands at', tag, y0); facts[tag + 'Y'] = y0;
    const floor = tag === 'boat' ? (boat.water?.level ?? 0) + .8 : -1e3; low += y0; eyes = eyes.map(([x, y, z]) => [x, Math.max(y + y0, floor), z]); for (const [k, e] of eyes.map(round).entries()) { await aim([at[0] + e[0], e[1], at[1] + e[2]], [at[0], low, at[1]]); await sleep(6000); await shot(page, join(out, `${tag}-${k}.png`)); if (tag === 'boat') { await sleep(1000); await shot(page, join(out, `${tag}-${k}-a-second-later.png`)); if (k < 2) await film(`film-${tag}-${k}`, 9); } if (!k) { facts[tag] = await where(); facts[tag + 'Rides'] = await rides(at, tag === 'boat' ? 'sailboat' : 'bed', 24); save(); } } };
  if (boat) await views('boat', boat.at, 1.3, [[4.6, 2.1, -1.4], [2.8, 3, -4.6], [-3.8, 2.6, -3], [5.6, 3, 3.2]]);
  if (bed) await views('bed', bed.at, .5, [[2, 2, 1.7], [0, 3.1, .7], [-2.3, 1.5, -.5]]);
  say('rides', JSON.stringify([facts.boatRides, facts.bedRides]).slice(0, 2500)); say('where', JSON.stringify(facts.bed).slice(0, 1500));
}
