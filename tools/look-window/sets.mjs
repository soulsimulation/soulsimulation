// node sets.mjs <job.json>   the page of "after" with several sets of values, each at the job's places and hours, as pictures.
// job: {world, hours:{name:minute}, places:[[name,eye,at]], sets:{label:values|null}, settle?}; values go over the world's own.
import { readFileSync, writeFileSync } from 'node:fs'; import { LAUNCH, prepare } from './window.mjs'; import { WORLDS } from './worlds.mjs';
const job = JSON.parse(readFileSync(process.argv[2], 'utf8')), out = process.env.LOOKS_OUT, errors = [], rows = [];
const w = await prepare(WORLDS[job.world], { say() {}, launch: { ...LAUNCH, headless: true }, viewport: { width: 1920, height: 1080 }, start: { mode: 'after', bloom: false, minute: Object.values(job.hours)[0], view: { eye: job.places[0][1], at: job.places[0][2] } } });
const timer = setTimeout(() => { console.log('out of time'); void w.close().catch(() => {}).then(() => process.exit(1)); }, 440_000);
try {
  const page = await w.context.newPage(); page.on('pageerror', (e) => errors.push(String(e.stack ?? e).slice(0, 400))); page.on('console', (m) => { const t = m.text(); if (m.type() === 'error' || (m.type() === 'warning' && /look|shader|WebGL|THREE|program/i.test(t))) errors.push(`${m.type()}: ${t.slice(0, 900)}`); });
  await page.goto(w.first(), { waitUntil: 'commit' }); await page.waitForFunction(() => window.__lookWindow?.open, null, { timeout: 110_000 });
  if (job.ask) console.log(JSON.stringify(await page.evaluate(job.ask)));
  for (const [label, values] of Object.entries(job.sets)) {
    await page.evaluate(async (v) => { const L = window.__soulsLookNext; await L.set(v !== 'off'); if (v === 'off') return; await L.values(null); if (v) await L.values(v); }, values); await page.waitForTimeout(2500);
    for (const [name, eye, at] of job.places) {
      await page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.camera.position.fromArray(e); s.controls.target.fromArray(a); s.controls.update?.(); }, [eye, at]);
      for (const [hour, minute] of Object.entries(job.hours)) {
        await page.evaluate((m) => { window.__lookWindow.state.minute = m; window.__tryMinute = m; }, minute); await page.waitForTimeout(job.settle ?? 2600);
        await page.waitForFunction(() => { const g = window.__lookGround?.(); return !g || !g.making; }, null, { timeout: 20_000 }).catch(() => console.log('the ground is still being made')); await page.waitForTimeout(400);
        await page.screenshot({ path: `${out}/${name}-${hour}-${label}.png` });
      }
    }
    if (job.askEach) console.log(label, JSON.stringify(await page.evaluate(job.askEach)));
    rows.push([label, await page.evaluate(() => window.__lookGround?.() ?? null)]);
  }
  console.log(JSON.stringify(rows)); console.log(errors.length ? `ERRORS ${errors.length}: ${[...new Set(errors)].slice(0, 4).join('\n')}` : 'no errors');
} catch (e) { console.log('failed', String(e.message).split('\n')[0], errors.slice(0, 3).join('\n')); process.exitCode = 1; } finally { clearTimeout(timer); await w.close().catch(() => {}); } process.exit();
