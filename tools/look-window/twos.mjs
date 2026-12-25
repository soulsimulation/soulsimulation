// node twos.mjs <job.json>   the live page and the page of "after", each at the job's places and hours, as pictures.
// job: {world, modes:["before","after"], hours:{name:minute}, places:[[name,eye,at]], size?:[w,h], ask?}
import { readFileSync } from 'node:fs'; import { LAUNCH, prepare } from './window.mjs'; import { WORLDS } from './worlds.mjs';
const job = JSON.parse(readFileSync(process.argv[2], 'utf8')), out = process.env.LOOKS_OUT, [width, height] = job.size ?? [1920, 1080], t0 = Date.now(); let bad = 0;
const timer = setTimeout(() => { console.log('out of time'); process.exit(1); }, 450_000);
for (const mode of job.modes ?? ['before', 'after']) {
  const errors = [], w = await prepare(WORLDS[job.world], { say() {}, launch: { ...LAUNCH, headless: true }, viewport: { width, height }, start: { mode, bloom: false, minute: Object.values(job.hours)[0], view: { eye: job.places[0][1], at: job.places[0][2] } } });
  try {
    const page = await w.context.newPage(); page.on('pageerror', (e) => errors.push(String(e.stack ?? e).slice(0, 400))); page.on('console', (m) => { if (m.type() === 'error' || (m.type() === 'warning' && /shader|WebGL|THREE|program/i.test(m.text()))) errors.push(m.text().slice(0, 500)); });
    await page.goto(w.first(), { waitUntil: 'commit' }); await page.waitForFunction(() => window.__lookWindow?.open, null, { timeout: 110_000 });
    console.log(mode, 'open', Math.round((Date.now() - t0) / 1000), JSON.stringify(w.seen.build), JSON.stringify(await page.evaluate(() => [window.__lookWindow.missing, window.__soulsLiving?.lights])));
    if (job.ask) console.log(JSON.stringify(await page.evaluate(job.ask)));
    for (const [hour, minute] of Object.entries(job.hours)) {
      await page.evaluate((m) => { window.__lookWindow.state.minute = m; window.__tryMinute = m; }, minute); await page.waitForTimeout(3000);
      for (const [name, eye, at] of job.places) {
        await page.evaluate(([e, a]) => { const s = window.__soulsEntity; s.camera.position.fromArray(e); s.controls.target.fromArray(a); s.controls.update?.(); }, [eye, at]); await page.waitForTimeout(job.settle ?? 2200);
        await page.waitForFunction(() => window.__lookWindow.still(900), null, { timeout: 6000 }).catch(() => {});
        const info = await page.evaluate(() => { const i = window.__soulsAdaptive?.renderer?.info; return [i?.render?.calls, i?.render?.triangles, i?.memory?.geometries, i?.memory?.textures]; });
        await page.screenshot({ path: `${out}/${name}-${hour}-${mode}.png` }); console.log(mode, name, hour, JSON.stringify(info));
      }
    }
  } catch (e) { bad = 1; console.log(mode, 'failed', String(e.message).split('\n')[0]); }
  console.log(mode, errors.length ? `ERRORS ${errors.length}: ${[...new Set(errors)].slice(0, 4).join('\n')}` : 'no errors'); await w.close().catch(() => {});
}
clearTimeout(timer); process.exit(bad);
