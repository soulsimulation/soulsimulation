// Twelve Souls that nobody plays any more, asleep on the open ground of the camp, seen by a visitor who opens the page then (#11075, lane L17).
// The same world and the same views twice: as today (they stand) and with the change (they lie). By day and at night.
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
const NAMES = ['Wren', 'Juno', 'Otis', 'Mina', 'Theo', 'Lark', 'Iris', 'Bram', 'Cleo', 'Finn', 'Nell', 'Rufus'];
export async function sleepers(c) {
  const { page, god, browser, world, sleep, say, shot, out, join, facts, save, waitLive, work, SRC, PKG } = c, w = world.world; facts.steps = [];
  const one = async (name) => {
    const dir = join(work, `seat-${name}`), home = join(dir, '.souls'); mkdirSync(home, { recursive: true });
    const env = { PATH: process.env.PATH, HOME: dir, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR };
    const run = (file, words, onText) => new Promise((ok) => { const p = spawn(process.execPath, [join(SRC, file), ...words], { env, cwd: dir, stdio: ['ignore', 'pipe', 'pipe'] }); let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), 90_000);
      p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, o, e }); }); });
    let approved = false;
    const paired = await run('pair/pair.mjs', ['--directory', w.directory, '--world', world.slug, '--gateway', w.gateway, '--device', name, '--label', name, '--name', name], async (o) => {
      const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.code && j?.step !== 'done'); if (!asked || approved) return; approved = true;
      const r = await fetch(new URL('/v1/pair/approve', w.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: `${name.toLowerCase()}-owner` }) }); if (r.status !== 200) say('approval', name, r.status, (await r.text()).slice(0, 200)); });
    if (paired.code) { say('pairing', name, (paired.o + paired.e).slice(-300)); return false; }
    await run('cli/souls.mjs', ['start']); await sleep(1500); await run('cli/souls.mjs', ['stop']); return true;
  };
  let here = 0; for (let k = 0; k < NAMES.length; k += 3) here += (await Promise.all(NAMES.slice(k, k + 3).map(one))).filter(Boolean).length;
  say('Souls here', here); facts.here = here; save();
  const souls = (p) => p.evaluate(() => { const v = window.__soulsV2; if (!v) return []; const t = v.takes.chunks.at(-1)?.take; return [...v.souls.values()].map((s) => { const r = t?.tracks?.[s.entityId]?.at(-1), e = t?.entities?.[s.entityId]; return { name: s.name, state: s.state, doing: s.doing, draws: e?.human?.activity ?? null, at: r ? [r[1] / 1000, r[2] / 1000, r[3] / 1000] : null, yaw: r ? r[4] / 1000 : null }; }); });
  for (const until = Date.now() + 240_000; Date.now() < until; await sleep(2000)) { const s = await souls(page); if (s.length >= here && s.every((x) => x.state === 'asleep')) break; }
  const all = await souls(page); facts.steps.push({ name: 'open all along', souls: all }); save(); say('asleep', all.filter((s) => s.state === 'asleep').length, 'of', all.length);
  await sleep(6000);
  const at = all.filter((s) => s.at).map((s) => s.at), mid = (k) => [...at].sort((a, b) => a[k] - b[k])[Math.floor(at.length / 2)][k], x = mid(0), z = mid(2), y = mid(1);
  const near = [...at].sort((a, b) => Math.hypot(a[0] - x, a[2] - z) - Math.hypot(b[0] - x, b[2] - z)).slice(0, 7), far = Math.min(14, Math.max(5, ...near.map((p) => Math.hypot(p[0] - x, p[2] - z)))); facts.middle = [x, y, z, far];
  const base = page.url().replace(/[?#].*/, '');
  for (const hour of ['12:00', '21:00']) for (const today of [true, false]) {
    const tag = `${hour === '12:00' ? 'day' : 'night'}-${today ? 'today' : 'change'}`, ctx = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, locale: 'en-US' });
    if (today) await ctx.addInitScript(() => { window.__l17stand = true; });
    const p = await ctx.newPage(); await p.goto(`${base}?hour=${hour}`); await waitLive(p, 120); await p.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 90_000 }); await sleep(9000);
    await shot(p, join(out, `${tag}-1-arrival.png`)); facts.steps.push({ name: tag, souls: await souls(p) }); save();
    for (const [name, e, t] of [['2-near', [x + far * .9, y + far * .55, z + far * .9], [x, y + .3, z]], ['3-above', [x, y + far * 1.7, z + .5], [x, y, z]]]) {
      await p.evaluate(([e, t]) => { const s = window.__soulsEntity; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail: { x: t[0], y: t[1], z: t[2], distance: 12 } })); s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(2500);
      await p.evaluate(([e, t]) => { const s = window.__soulsEntity; s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(700); await shot(p, join(out, `${tag}-${name}.png`)); }
    say(tag, 'done'); await ctx.close();
  }
}
