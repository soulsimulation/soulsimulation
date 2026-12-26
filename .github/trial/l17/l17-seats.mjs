// Two at the front of a moored sailboat, two asleep under pulled-up covers, on a built page (#11201, lane L17).
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
export async function seats(c) {
  const { page, god, world, sleep, say, shot, out, join, facts, save, waitLive, work, SRC, PKG, ground, A } = c, w = world.world; facts.steps = [];
  const act = async (name, words) => {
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
    const r = await run('cli/souls.mjs', ['act', ...words, '--wait']); say(name, words.join(' '), (r.o + r.e).slice(-500)); facts.steps.push({ name, words, says: (r.o + r.e).slice(-900) }); save();
  };
  const place = async (kind, spots) => { for (const at of spots) { const r = await god('place', kind, '--in', ground, '--at', at.join(',')), id = r.answer?.names?.['1'] ?? r.answer?.ids?.[0]; say('place', kind, at.join(','), JSON.stringify(r.answer ?? r.out).slice(0, 300)); if (r.code === 0 && r.answer?.ok !== false && id) return { id, at }; } return null; };
  const aim = async (e, t) => { for (let k = 0; k < 2; k++) { await page.evaluate(([e, t]) => { const s = window.__soulsEntity; window.dispatchEvent(new CustomEvent('sim:fly-to', { detail: { x: t[0], y: t[1], z: t[2], distance: 5 } })); s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(k ? 300 : 2200); await page.evaluate(([e, t]) => { const s = window.__soulsEntity; s.controls.target.set(...t); s.camera.position.set(...e); s.camera.lookAt(...t); s.controls.update?.(); }, [e, t]); await sleep(400); } };
  const boat = await place('eden:sailboat', [[-9.8, 41], [-10.4, 41], [-9.4, 41], [-9.8, 38], [-11, 42], [A[0] - 4, A[1]]]), bed = await place('eden:bed', [[A[0] + 4, A[1]], [A[0] + 4, A[1] + 3], A]);
  facts.placed = { boat, bed }; save();
  await Promise.all([boat && act('Mina', [`board:${boat.id}`, `seat=${boat.id}/port`]), boat && act('Otis', [`board:${boat.id}`, `seat=${boat.id}/starboard`])]);
  await Promise.all([bed && act('Juno', [`sleep:${bed.id}`, `side=${bed.id}/left`]), bed && act('Theo', [`sleep:${bed.id}`, `side=${bed.id}/right`])]);
  const base = page.url().replace(/[?#].*/, ''); await page.goto(base + '?hour=12:00'); await waitLive(page, 120); await page.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 90_000 }); await sleep(9000);
  // where each body is by the world's word, and where its hips are drawn
  const where = () => page.evaluate(() => { const v = window.__soulsV2, t = v.takes.chunks.at(-1)?.take, s = window.__soulsEntity, hips = []; s.scene.updateMatrixWorld(true); const V = s.camera.position.constructor;
    s.scene.traverse((o) => { if (o.isBone && /hips|pelvis/i.test(o.name)) { let p = o, who = null; while (p && !(who = [...v.souls.values()].find((x) => p.name === x.entityId))) p = p.parent; hips.push([who?.name ?? '?', ...new V().setFromMatrixPosition(o.matrixWorld).toArray().map((x) => +x.toFixed(3))]); } });
    return { souls: [...v.souls.values()].map((x) => { const e = t?.entities?.[x.entityId], r = t?.tracks?.[x.entityId]?.at(-1); return { name: x.name, doing: x.doing, at: r ? [r[1] / 1000, r[2] / 1000, r[3] / 1000] : null, state: e?.human ?? e?.state ?? null }; }), hips }; });
  const views = async (tag, at, low, eyes) => { for (const [k, e] of eyes.entries()) { await aim([at[0] + e[0], e[1], at[1] + e[2]], [at[0], low, at[1]]); await sleep(6000); await shot(page, join(out, `${tag}-${k}.png`)); if (!k) { facts[tag] = await where(); save(); } } };
  if (boat) await views('boat', boat.at, 1.3, [[4.6, 2.1, -1.4], [2.8, 3, -4.6], [-3.8, 2.6, -3], [5.6, 3, 3.2]]);
  if (bed) await views('bed', bed.at, .5, [[2, 2, 1.7], [0, 3.1, .7], [-2.3, 1.5, -.5]]);
  say('boat', JSON.stringify(facts.boat).slice(0, 1500)); say('where', JSON.stringify(facts.bed).slice(0, 1500));
}
