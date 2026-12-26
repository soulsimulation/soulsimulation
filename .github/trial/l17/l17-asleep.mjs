// Whether a page knows that a Soul sleeps: one open all along, one opened afterwards, and a look back (#10989, lane L17). One Soul, nobody plays it.
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
export async function asleep(c) {
  const { page, god, browser, world, sleep, say, shot, out, join, facts, save, waitLive, work, SRC, PKG } = c; facts.steps = [];
  const dir = join(work, 'seat'), home = join(dir, '.souls'); mkdirSync(home, { recursive: true });
  const env = { PATH: process.env.PATH, HOME: dir, SOULS_HOME: home, SOULS_REPLICA_PKG: PKG, BRAIN_MODE: 'fake', TMPDIR: process.env.TMPDIR };
  const run = (file, words, onText) => new Promise((ok) => { const p = spawn(process.execPath, [join(SRC, file), ...words], { env, cwd: dir, stdio: ['ignore', 'pipe', 'pipe'] }); let o = '', e = ''; const t = setTimeout(() => p.kill('SIGKILL'), 120_000);
    p.stdout.on('data', (d) => { o += d; onText?.(o); }); p.stderr.on('data', (d) => { e += d; }); p.on('close', (code) => { clearTimeout(t); ok({ code, o, e }); }); });
  const w = world.world; let approved = false;
  const paired = await run('pair/pair.mjs', ['--directory', w.directory, '--world', world.slug, '--gateway', w.gateway, '--device', 'seat', '--label', 'seat', '--name', 'Wren'], async (o) => {
    const asked = o.split('\n').map((l) => { try { return JSON.parse(l); } catch { return null; } }).find((j) => j?.code && j?.step !== 'done'); if (!asked || approved) return; approved = true;
    const r = await fetch(new URL('/v1/pair/approve', w.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'wren-owner' }) }); say('approved', r.status); });
  say('paired', paired.code, paired.code ? (paired.o + paired.e).slice(-400) : ''); if (paired.code) throw new Error('pairing');
  say('start', String((await run('cli/souls.mjs', ['start'])).o).slice(0, 200));
  const states = (p) => p.evaluate(() => { const v = window.__soulsV2; return v ? { to: v.newestTo, souls: [...v.souls.values()].map((s) => ({ name: s.name, state: s.state, doing: s.doing ?? null, activity: s.activity ?? null, all: JSON.stringify(s).slice(0, 700) })) } : null; });
  const words = (p) => p.evaluate(() => document.body.innerText.split('\n').map((l) => l.trim()).filter((l) => l.length < 160 && /asleep|zombie|\bidle\b|standing|lying|awake|wandering/i.test(l)).slice(0, 12));
  let was = null, t = Date.now(); const line = [];
  for (const until = Date.now() + 240_000; Date.now() < until;) { const s = await states(page), now = s?.souls[0]?.state ?? 'nobody'; if (now !== was) { line.push({ state: now, after: (Date.now() - t) / 1000, world: s?.to }); say('open page:', now, ((Date.now() - t) / 1000).toFixed(2)); was = now; t = Date.now(); } if (now === 'asleep') break; await sleep(60); }
  facts.steps.push({ name: 'open all along', line, souls: (await states(page))?.souls }); save(); if (was !== 'asleep') throw new Error('it never fell asleep');
  say('stop', String((await run('cli/souls.mjs', ['stop'])).o).slice(0, 160));
  await sleep(12_000); const fell = line.at(-1).world, base = page.url().replace(/#.*/, '');
  await shot(page, join(out, '1-open-all-along.png'));
  const look = async (name, file, url, wait) => { const ctx = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, locale: 'en-US' }), p = await ctx.newPage(); await p.goto(url); if (/#t=/.test(url)) await p.waitForFunction(() => /^Earlier/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? '') && window.__soulsEntity?.layer?.model?.entities?.size && !window.__soulsEntity.layer.building, null, { timeout: 90_000 }); else { await waitLive(p, 120); await p.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 90_000 }); } await sleep(wait);
    await shot(p, join(out, `${file}.png`)); const tag = await p.getByText('Wren').first().boundingBox().catch(() => null); if (tag) await p.mouse.click(tag.x + tag.width / 2, tag.y - 60); await sleep(2500);
    const r = { name, clock: await p.evaluate(() => document.querySelector('[data-viewer-status]')?.textContent ?? null), begins: await p.evaluate(() => performance.getEntriesByType('resource').map((e) => e.name).filter((n) => /\/everyone\/g\//.test(n)).map((n) => n.replace(/.*\/everyone\/g\/[^/]*\//, '')).slice(0, 6)), souls: (await states(p))?.souls, words: await words(p) }; facts.steps.push(r); save(); say(name, JSON.stringify(r).slice(0, 900)); await shot(p, join(out, `${file}-clicked.png`)); await ctx.close(); };
  // the world begins a new starting picture after so many parts (SOULS_STREAM_GENERATION_PARTS): edits make them
  const door = (await god('describe')).answer.nodes.find((n) => /:door$/.test(n.kind.split('@')[0])).id; for (let k = 0; k < 40; k++) await god('set', door, 'open', String(k % 2)); await sleep(3000); say('forty edits made');
  await look('opened afterwards', '2-opened-afterwards', base, 9000);
  await sleep(75_000); // until the recording holds it
  await look('looked back: asleep', '3-then-asleep', `${base}#t=${Math.round(fell + 6e6)}`, 5000);
  const awake = line.find((l) => l.state === 'awake'); if (awake) await look('looked back: awake', '4-then-awake', `${base}#t=${Math.round(awake.world + 8e6)}`, 5000);
}
