// Souls nobody plays any more sit down and sleep, filmed close: faces and hands (#11075, lane L17).
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
export async function sleepers(c) {
  const { page, god, world, sleep, say, shot, out, join, facts, save, waitLive, work, SRC, PKG } = c, w = world.world, runs = {}; facts.steps = [];
  const near = (await god('map')).answer?.arrives ?? [0, 0]; say('weather', JSON.stringify((await god('weather', '--kind', 'clear', '--minutes', '120')).answer).slice(0, 200));
  const one = async (name, goes, stop = true) => {
    const dir = join(work, `seat-${name}`), home = join(dir, '.souls'); mkdirSync(home, { recursive: true });
    const env = { PATH: process.env.PATH, HOME: dir, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR };
    const run = (file, words, onText) => new Promise((ok) => { const p = spawn(process.execPath, [join(SRC, file), ...words], { env, cwd: dir, stdio: ['ignore', 'pipe', 'pipe'] }); let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), 90_000);
      p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, o, e }); }); });
    let approved = false;
    const paired = await run('pair/pair.mjs', ['--directory', w.directory, '--world', world.slug, '--gateway', w.gateway, '--device', name, '--label', name, '--name', name], async (o) => {
      const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.code && j?.step !== 'done'); if (!asked || approved) return; approved = true;
      const r = await fetch(new URL('/v1/pair/approve', w.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: `${name.toLowerCase()}-owner` }) }); if (r.status !== 200) say('approval', name, r.status, (await r.text()).slice(0, 200)); });
    if (paired.code) { say('pairing', name, (paired.o + paired.e).slice(-300)); return false; }
    await run('cli/souls.mjs', ['start']); await sleep(1500);
    for (const go of [goes].flat().filter(Boolean)) { const r = await run('cli/souls.mjs', ['act', go, '--wait']); say(name, go, (r.o + r.e).slice(-300)); facts.steps.push({ name, goes: go, says: (r.o + r.e).slice(-600) }); }
    if (stop) await run('cli/souls.mjs', ['stop']); runs[name] = run; return true;
  };
  const souls = (p) => p.evaluate(() => { const v = window.__soulsV2; if (!v) return []; const t = v.takes.chunks.at(-1)?.take; return [...v.souls.values()].map((s) => { const r = t?.tracks?.[s.entityId]?.at(-1), e = t?.entities?.[s.entityId]; return { name: s.name, state: s.state, doing: s.doing, draws: e?.human?.activity ?? null, at: r ? [r[1] / 1000, r[2] / 1000, r[3] / 1000] : null, yaw: r ? r[4] / 1000 : null }; }); });
  const aim = async (p, e, t) => { for (let k = 0; k < 2; k++) { await p.evaluate(([e, t]) => { const s = window.__soulsEntity; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail: { x: t[0], y: t[1], z: t[2], distance: 5 } })); s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(k ? 300 : 2200); await p.evaluate(([e, t]) => { const s = window.__soulsEntity; s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(400); } };
  // a film that keeps only the last seconds until something happens, then so many more
  const film = async (p, name, until, before, after) => { const cdp = await p.context().newCDPSession(p), kept = []; let on = true, hit = null;
    cdp.on('Page.screencastFrame', (f) => { void cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {}); if (!on) return; kept.push([f.metadata.timestamp, f.data]); while (!hit && kept.length && kept[0][0] < f.metadata.timestamp - before) kept.shift(); });
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 82, everyNthFrame: 1 }); hit = await until(); await sleep(after * 1000); on = false; await cdp.send('Page.stopScreencast').catch(() => {});
    const dir = join(out, name); mkdirSync(dir, { recursive: true }); kept.forEach((k, i) => writeFileSync(join(dir, String(i).padStart(5, '0') + '.jpg'), Buffer.from(k[1], 'base64'))); writeFileSync(join(dir, 'times.json'), JSON.stringify(kept.map((k) => k[0]))); say('film', name, kept.length, 'pictures,', kept.length ? (kept.at(-1)[0] - kept[0][0]).toFixed(1) : 0, 's', JSON.stringify(hit)); return hit; };
  const state = async (p, name) => p.evaluate((n) => { const v = window.__soulsV2; return { state: [...v.souls.values()].find((s) => s.name === n)?.state, to: v.newestTo }; }, name);
  const comes = (p, name, want, ms = 200_000) => async () => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) { const s = await state(p, name); if (want(s.state)) return s; } return null; };
  const live = async () => { await page.goto(base + '?hour=16:30'); await waitLive(page, 120); await page.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 90_000 }); await page.addStyleTag({ content: 'body *{visibility:hidden!important} canvas{visibility:visible!important}' }); await sleep(6000); };
  const base = page.url().replace(/[?#].*/, '');
  // where the drawn body has its head, hips and feet, by the page's own skeleton
  const body = (name) => page.evaluate((n) => { const v = window.__soulsV2, s = window.__soulsEntity, V = s.camera.position.constructor, me = [...v.souls.values()].find((x) => x.name === n); if (!me) return null; s.scene.updateMatrixWorld(true); const at = {};
    s.scene.traverse((o) => { if (!o.isBone || !/^(Head|FootL|FootR|UpperLegL|UpperLegR|Foot\.?[LR]|UpperLeg\.?[LR])$/.test(o.name)) return; let p = o; while (p && p.name !== me.entityId) p = p.parent; if (p) at[o.name.replace('.', '')] ??= new V().setFromMatrixPosition(o.matrixWorld).toArray(); }); return Object.keys(at).length >= 5 ? at : null; }, name);
  const mid = (a, b) => a.map((v, i) => (v + b[i]) / 2);
  /** Looks at one that sits from low in front of it: `turn` to its side, rad; `far` from it, m; `up` over the ground, m. */
  const front = async (name, turn, far, up, lift = .1) => { const b = await body(name); say('body', name, JSON.stringify(b)); if (!b) return null; const hips = mid(b.UpperLegL, b.UpperLegR), feet = mid(b.FootL, b.FootR), a = Math.atan2(feet[2] - hips[2], feet[0] - hips[0]) + turn, m = mid(b.Head, feet), low = Math.min(b.FootL[1], b.FootR[1]);
    const e = [m[0] + far * Math.cos(a), low + up, m[2] + far * Math.sin(a)], t = [m[0], low + (b.Head[1] - low) * .55 + lift, m[2]]; await aim(page, e, t); return { e, t, hips, feet }; };
  const others = ['Theo', 'Lark', 'Iris', 'Bram', 'Cleo']; let here = 0;
  await live();
  for (let k = 0; k < others.length; k += 3) here += (await Promise.all(others.slice(k, k + 3).map((n) => one(n, null)))).filter(Boolean).length;
  await one('Wren', 'walk:' + (near[0] + 6) + ',' + (near[1] + 6), true); facts.here = here + 1; save();
  await comes(page, 'Wren', (s) => s === 'asleep')(); await comes(page, 'Cleo', (s) => s === 'asleep', 120_000)(); await sleep(8000); facts.souls = await souls(page); save();
  // near, one after the other, from both sides
  for (const n of ['Wren', ...others]) { for (const [k, turn] of [[1, .55], [2, -.55]]) { const f = await front(n, turn, 1.25, .32); if (f) { await sleep(2500); await shot(page, join(out, `near-${n}-${k}.png`)); } } }
  const quiet = (s) => async () => { await sleep(s * 1000); return { at: Date.now() }; };
  // the five by the bench, low, from four sides
  const all = (await Promise.all(others.map(body))).filter(Boolean).map((b) => mid(b.UpperLegL, b.UpperLegR)); if (all.length) { const m = [0, 1, 2].map((i) => all.reduce((s, x) => s + x[i], 0) / all.length); facts.middle = m; for (const [k, a] of [[0, .4], [1, 1.9], [2, 3.5], [3, 5]]) { await aim(page, [m[0] + 3.2 * Math.cos(a), m[1] + .75, m[2] + 3.2 * Math.sin(a)], [m[0], m[1] + .2, m[2]]); await sleep(3000); await shot(page, join(out, `five-${k}.png`)); await film(page, `film-five-${k}`, quiet(.1), 1, 5); } }
  for (const n of ['Cleo', 'Theo', 'Bram', 'Iris', 'Lark']) if (await front(n, .55, 1.15, .32)) { await sleep(2500); await film(page, `film-near-${n}`, quiet(.1), 1, 5); }
  // Wren again: up, asleep once more in the same place, and away; the lens stands where it sat before
  const lay = await front('Wren', .6, 2.3, .75, .3); facts.lay = lay; save();
  await runs.Wren('cli/souls.mjs', ['start']); await comes(page, 'Wren', (x) => x !== 'asleep', 60_000)(); await sleep(3000); if (lay) await aim(page, lay.e, lay.t); await runs.Wren('cli/souls.mjs', ['stop']);
  facts.fell = await film(page, 'film-falls-asleep', comes(page, 'Wren', (s) => s === 'asleep'), 4, 9); await shot(page, join(out, 'fell.png')); save();
  await front('Wren', .55, 1.15, .32); await sleep(2500); await film(page, 'film-near-Wren', quiet(.1), 1, 6); if (lay) await aim(page, lay.e, lay.t);
  facts.woke = await film(page, 'film-wakes', async () => { await runs.Wren('cli/souls.mjs', ['start']); void runs.Wren('cli/souls.mjs', ['act', 'walk:' + (near[0] + 10) + ',' + (near[1] + 4)]); return comes(page, 'Wren', (x) => x !== 'asleep', 60_000)(); }, 3, 7).catch((e) => String(e)); await runs.Wren('cli/souls.mjs', ['stop']); save();
}
