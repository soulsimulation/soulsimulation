// A Soul nobody plays any more falls asleep and wakes, filmed on a built page; on a deck, on a hillside and beside things; a page opened then; a look back (#11075, lane L17).
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
export async function sleepers(c) {
  const { page, god, launch, world, sleep, say, shot, out, join, facts, save, waitLive, work, SRC, PKG } = c, w = world.world, runs = {}; facts.steps = [];
  const near = (await god('map')).answer?.arrives ?? [0, 0], free = async (size) => (await god('free', size, '--near', near.join(','))).answer?.at;
  const H = await free('42x42'); say('hillside', H); if (H) say('hill', JSON.stringify((await god('land', 'hill', '--at', H.join(','), '--height', '5', '--radius', '20')).answer).slice(0, 200));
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
  const by = async (p, name) => (await souls(p)).find((s) => s.name === name);
  const look = async (p, name, k = 1, s) => { s ??= await by(p, name); if (!s?.at) return null; const a = s.yaw - .9; await aim(p, [s.at[0] + 3 * k * Math.cos(a), s.at[1] + 1.4 * k, s.at[2] + 3 * k * Math.sin(a)], [s.at[0], s.at[1] + .7, s.at[2]]); return s; };
  // from its side, at the height of its knees
  const side = async (p, name) => { const s = await by(p, name); if (!s?.at) return; const a = s.yaw + 1.57; await aim(p, [s.at[0] + 2.4 * Math.cos(a), s.at[1] + .45, s.at[2] + 2.4 * Math.sin(a)], [s.at[0], s.at[1] + .35, s.at[2]]); };
  // a film that keeps only the last seconds until something happens, then so many more
  const film = async (p, name, until, before, after) => { const cdp = await p.context().newCDPSession(p), kept = []; let on = true, hit = null;
    cdp.on('Page.screencastFrame', (f) => { void cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {}); if (!on) return; kept.push([f.metadata.timestamp, f.data]); while (!hit && kept.length && kept[0][0] < f.metadata.timestamp - before) kept.shift(); });
    await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 82, everyNthFrame: 1 }); hit = await until(); await sleep(after * 1000); on = false; await cdp.send('Page.stopScreencast').catch(() => {});
    const dir = join(out, name); mkdirSync(dir, { recursive: true }); kept.forEach((k, i) => writeFileSync(join(dir, String(i).padStart(5, '0') + '.jpg'), Buffer.from(k[1], 'base64'))); writeFileSync(join(dir, 'times.json'), JSON.stringify(kept.map((k) => k[0]))); say('film', name, kept.length, 'pictures,', kept.length ? (kept.at(-1)[0] - kept[0][0]).toFixed(1) : 0, 's', JSON.stringify(hit)); return hit; };
  const state = async (p, name) => p.evaluate((n) => { const v = window.__soulsV2; return { state: [...v.souls.values()].find((s) => s.name === n)?.state, to: v.newestTo }; }, name);
  const comes = (p, name, want, ms = 200_000) => async () => { for (const end = Date.now() + ms; Date.now() < end; await sleep(80)) { const s = await state(p, name); if (want(s.state)) return s; } return null; };
  const all = (p, names) => async () => { for (const end = Date.now() + 240_000; Date.now() < end; await sleep(80)) { const s = await souls(p); if (names.every((n) => s.find((x) => x.name === n)?.state === 'asleep')) return await state(p, names[0]); } return null; };
  const fresh = async (tag, query, fn) => { for (let go = 0; go < 2; go++) { let b; try { b = await launch(); const ctx = await b.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, locale: 'en-US' }), p = await ctx.newPage(); await p.goto(base + query); if (/#t=/.test(query)) await p.waitForFunction(() => /^Earlier/.test(document.querySelector('[data-viewer-status]')?.textContent?.trim() ?? ''), null, { timeout: 90_000 }); else await waitLive(p, 120); await p.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 90_000 }); await fn(p); await b.close(); return; } catch (e) { say('again', tag, String(e).slice(0, 200)); await b?.close().catch(() => {}); } } };
  const base = page.url().replace(/[?#].*/, '');
  // the others first, each to its place; Wren last, before the camera
  const nodes = (await god('describe')).answer.nodes, up = nodes.filter((n) => /deck|lookout|loft|platform|balcon|mezz|upper/i.test(`${n.kind} ${n.name ?? ''}`)); facts.up = up; say('up there', JSON.stringify(up).slice(0, 900));
  const kids = up.flatMap((u) => nodes.filter((n) => n.parent === u.id)); facts.kids = kids; say('in them', JSON.stringify(kids).slice(0, 900)); save();
  const others = [['Juno', ['walk:-7,7.4', ...[...kids.filter((n) => /floor/.test(n.kind)), ...up].slice(0, 4).map((n) => 'walk:' + n.id), 'walk:-11.9,7.4']], ['Otis', H ? 'walk:' + (H[0] + 9) + ',' + H[1] : null], ['Mina', H ? 'walk:' + H[0] + ',' + (H[1] - 9) : null], ['Theo', null], ['Lark', null], ['Iris', null], ['Bram', null], ['Cleo', null]];
  let here = 0; for (let k = 0; k < others.length; k += 3) here += (await Promise.all(others.slice(k, k + 3).map(([n, g]) => one(n, g)))).filter(Boolean).length;
  const wren = sleep(20_000).then(() => one('Wren', 'walk:' + (near[0] + 6) + ',' + (near[1] + 6), true));
  await page.goto(base + '?hour=12:00'); await waitLive(page, 120); await page.waitForFunction(() => window.__soulsEntity?.layer?.model?.entities?.size, null, { timeout: 90_000 }); await sleep(5000);
  await aim(page, [near[0] + 3.6, 2.9, near[1] + 4.6], [near[0] + .4, .4, near[1]]); facts.ring = await film(page, 'film-0-ring', all(page, ['Theo', 'Lark', 'Iris', 'Bram', 'Cleo']), 45, 8).catch((e) => String(e)); await shot(page, join(out, '0-ring.png')); save();
  await wren; here++; say('Souls here', here); facts.here = here; save();
  await look(page, 'Wren'); const fell = await film(page, 'film-1-falls-asleep', comes(page, 'Wren', (s) => s === 'asleep'), 5, 9); facts.fell = fell; const lay = await by(page, 'Wren'); facts.lay = lay; save();
  await comes(page, 'Cleo', (s) => s === 'asleep', 120_000)(); await sleep(5000); facts.steps.push({ name: 'open all along', souls: await souls(page) }); save(); await shot(page, join(out, '1-open-all-along.png'));
  const asleep = await film(page, 'film-2-wakes', async () => { await runs.Wren('cli/souls.mjs', ['start']); void runs.Wren('cli/souls.mjs', ['act', 'walk:' + (near[0] + 6) + ',' + (near[1] + 6)]); return comes(page, 'Wren', (x) => x !== 'asleep', 60_000)(); }, 4, 7).catch((e) => String(e)); facts.woke = asleep; save();
  await runs.Wren('cli/souls.mjs', ['stop']); await look(page, 'Wren', 1.5); await comes(page, 'Wren', (s) => s === 'asleep')(); await sleep(5000);
  facts.walked = await film(page, 'film-3-wakes-and-walks', async () => { await runs.Wren('cli/souls.mjs', ['start']); void runs.Wren('cli/souls.mjs', ['act', 'walk:' + (near[0] + 9) + ',' + (near[1] + 4)]); return comes(page, 'Wren', (x) => x !== 'asleep', 60_000)(); }, 3, 7).catch((e) => String(e)); await runs.Wren('cli/souls.mjs', ['stop']);
  await fresh('opened afterwards', '?hour=12:00', async (p) => { await sleep(9000); const all = await souls(p); facts.steps.push({ name: 'opened afterwards', souls: all }); save(); await aim(p, [near[0] + 3.6, 2.9, near[1] + 4.6], [near[0] + .4, .4, near[1]]); await shot(p, join(out, '2-ring.png')); for (const s of all) { await look(p, s.name); await shot(p, join(out, '2-after-' + s.name + '.png')); await side(p, s.name); await shot(p, join(out, '2-side-' + s.name + '.png')); } });
  await fresh('night', '?hour=21:00', async (p) => { await sleep(9000); for (const n of ['Theo', 'Juno']) { await look(p, n); await shot(p, join(out, '3-night-' + n + '.png')); } });
  await sleep(45_000); // until the recording holds it
  if (fell?.to) { await fresh('back', '#t=' + Math.round(fell.to + 6e6), async (p) => { await look(p, 'Wren', 1, lay); await shot(p, join(out, '4-back-asleep.png')); });
    await fresh('back', '#t=' + Math.round(fell.to - 9e6), async (p) => { const line = []; let go = true; void (async () => { while (go) { line.push(await p.evaluate(() => { const l = document.body.innerText.split('\n').map((x) => x.trim()), i = l.indexOf('Wren'); return [performance.now() | 0, document.querySelector('[data-viewer-status]')?.textContent ?? '', i < 0 ? null : l[i + 1]]; }).catch(() => null)); await sleep(60); } })();
      await look(p, 'Wren', 1, lay); await film(p, 'film-4-look-back', async () => { await sleep(100); return { at: await p.evaluate(() => performance.now() | 0), wall: Date.now() }; }, 1, 12); go = false; facts.back = line.filter((x, i) => x && (!i || !line[i - 1] || x[1] !== line[i - 1][1] || x[2] !== line[i - 1][2])); save(); }); }
  say('all', JSON.stringify((await souls(page)).map((s) => [s.name, s.state, s.draws])));
}
