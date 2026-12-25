// Unseen, in one browser turn: node try.mjs --headless [--mode before|after|bloom] [--out <folder>]
// --mode: every place at the four hours as pictures. Without: the keys as a visitor presses them, and that nothing moves.
import { execFileSync } from 'node:child_process'; import { mkdirSync, writeFileSync } from 'node:fs'; import { join, resolve } from 'node:path'; import { fileURLToPath } from 'node:url';
import { LAUNCH, prepare } from './window.mjs'; import { HOURS, PLACE_KEYS } from './pure.mjs';
/** The cards that a process below this one draws on, by the driver's own list. */
function cards() {
  const rows = execFileSync('ps', ['-eo', 'pid=,ppid='], { encoding: 'utf8' }).trim().split('\n').map((l) => l.trim().split(/\s+/).map(Number)), mine = new Set([process.pid]);
  for (let grew = true; grew;) { grew = false; for (const [pid, up] of rows) if (!mine.has(pid) && mine.has(up)) { mine.add(pid); grew = true; } }
  return execFileSync('nvidia-smi', ['-q', '-x'], { encoding: 'utf8' }).split('<gpu id=').slice(1).flatMap((g, i) => [...g.matchAll(/<pid>(\d+)<\/pid>/g)].some((m) => mine.has(+m[1])) ? [i] : []);
}
const NOISE = /Multiple instances of Three\.js|404 \(\)|favicon/, median = (a) => a.slice().sort((x, y) => x - y)[a.length >> 1];
export async function selfTest({ name, world, args, say, folder }) {
  const opt = (n, d) => { const i = args.indexOf(n); return i < 0 ? d : args[i + 1]; }, mode = opt('--mode', null), out = resolve(opt('--out', fileURLToPath(new URL('./pictures', folder)))), fails = [], errors = []; let step = 'opening';
  mkdirSync(out, { recursive: true }); const check = (what, ok, more = '') => { say(`${ok ? 'ok  ' : 'FAIL'}  ${what}${more ? `  (${more})` : ''}`); if (!ok) fails.push(what); };
  const elsewhere = process.platform !== 'darwin'; // elsewhere whoever starts this has given it its turn and its card
  const release = elsewhere ? () => {} : await (await import('./here.mjs')).turn({ say }), t0 = Date.now(); let w, timer;
  const giveBack = () => { clearTimeout(timer); release(); }; timer = setTimeout(() => { say('out of time: this run is void'); release(); void w?.close().catch(() => {}); }, elsewhere ? 560_000 : 175_000);
  try {
    w = await prepare(world, { say, launch: { ...LAUNCH, headless: true }, viewport: { width: 1920, height: 1080 }, start: mode ? { mode: mode === 'before' ? 'before' : 'after', bloom: mode === 'bloom' } : {} });
    const page = await w.context.newPage(); page.on('pageerror', (e) => errors.push(String(e.stack ?? e).slice(0, 300))); page.on('console', (m) => { const t = m.text(); if ((m.type() === 'error' || (m.type() === 'warning' && /look|shader|WebGL|THREE|program/i.test(t))) && !NOISE.test(t)) errors.push(`[${step}] ${m.type()}: ${t.slice(0, 300)}`); });
    const open = (want) => page.waitForFunction((m) => window.__lookWindow?.open && window.__lookWindow.state.mode === m, want, { timeout: 110_000 });
    page.on('framenavigated', (f) => { if (f === page.mainFrame()) step = `page ${page.url().includes('look=off') ? 'before' : 'after'}`; }); page.on('request', (q) => { if (q.isNavigationRequest() && q.frame() === page.mainFrame()) step = 'leaving'; });
    const facts = () => page.evaluate(() => { const W = window.__lookWindow, v = W.view(), r = window.__soulsAdaptive.renderer; return { ...v, mode: W.state.mode, bloom: W.state.bloom, lamps: window.__soulsLiving?.lights, minute: window.__tryMinute, on: window.__soulsLookNext?.on ?? null, shown: W.shown, missing: W.missing, wide: r.domElement.width, ratio: r.getPixelRatio(), seen: [...document.body.querySelectorAll('*')].filter((e) => getComputedStyle(e).visibility === 'visible' && e.getClientRects().length && e.tagName !== 'CANVAS').length, sound: window.__edenSound?.state?.()?.state ?? null }; });
    const shot = (file) => page.screenshot({ path: join(out, `${name}-${file}.png`) });
    await page.goto(w.first(), { waitUntil: 'commit', timeout: 60_000 }); await open(w.state.mode);
    const card = await page.evaluate(() => { const gl = document.createElement('canvas').getContext('webgl2'), x = gl?.getExtension('WEBGL_debug_renderer_info'); return x ? gl.getParameter(x.UNMASKED_RENDERER_WEBGL) : null; }); say(`drawn by ${card}, open after ${((Date.now() - t0) / 1000).toFixed(0)} s`);
    if (elsewhere) { const on = cards(); say(`ours on card ${on.join(' and ') || 'none'}`); if (!/NVIDIA/.test(card ?? '') || on.some((c) => String(c) !== process.env.LOOKS_CARD)) throw Error('not on an allowed card: closed'); }
    if (mode) {
      const rows = []; for (const [i, p] of world.places.entries()) { await page.keyboard.press(PLACE_KEYS[i]); await page.waitForTimeout(800); await page.waitForFunction(() => window.__lookWindow.still(1800), null, { timeout: 15_000 }).catch(() => say('      still drawing after 15 s')); for (const [key, [hour, m]] of Object.entries(HOURS)) if (m !== null) { await page.keyboard.press(key); await page.waitForTimeout(key === 'Digit1' ? 2600 : 1500); const f = await facts(); rows.push({ place: p.name, hour, lamps: f.lamps, off: Math.hypot(...f.position.map((v, j) => v - p.eye[j])) }); await shot(`${i + 1}-${hour.replace(' ', '-')}-${mode}`); } }
      check('every picture from its place', rows.every((r) => r.off < 0.01), `${Math.max(...rows.map((r) => r.off)).toFixed(4)} m at most`); if (world.mostLamps) check('no old building in any picture', rows.every((r) => r.lamps <= world.mostLamps), [...new Set(rows.map((r) => r.lamps))].join());
      writeFileSync(join(out, `${name}-${mode}.json`), JSON.stringify(rows, null, 1));
    } else {
      const start = await facts(); check('it starts with before, at noon', start.mode === 'before' && start.minute === 720 && !start.missing.length, `${start.shown} s ${start.missing}`); check('nothing on the screen but the world', start.seen === 0, String(start.seen)); say(`      lamps ${start.lamps}`);
      await page.keyboard.press(PLACE_KEYS[1]); await page.keyboard.press('Digit4'); await page.mouse.move(900, 500); await page.mouse.down(); await page.mouse.move(980, 520, { steps: 6 }); await page.mouse.up(); await page.keyboard.down('KeyW'); await page.waitForTimeout(500); await page.keyboard.up('KeyW'); await page.waitForTimeout(1500);
      const a = await facts(); await shot('keys-before'); await page.keyboard.press('Space'); await open('after'); await page.waitForTimeout(2500); const b = await facts(); await shot('keys-after');
      const apart = (p, q) => Math.hypot(...p.position.map((v, i) => v - q.position[i])), turned = (p, q) => Math.acos(Math.min(1, p.direction.reduce((s, v, i) => s + v * q.direction[i], 0))) * 180 / Math.PI;
      check('the walk moved the camera', Math.hypot(...a.position.map((v, i) => v - world.places[1].eye[i])) > 0.2); check('after opens at the same place and angle', apart(a, b) < 0.01 && turned(a, b) < 0.05, `${(apart(a, b) * 100).toFixed(2)} cm, ${turned(a, b).toFixed(3)} degrees`);
      check('the same hour, lens and size', b.minute === a.minute && Math.abs(b.fov - a.fov) < 0.01 && b.wide === a.wide, `${b.minute} ${b.fov} ${b.wide}`); check('the look is on in after only', b.on === true && a.on !== true, `${a.on} ${b.on}`); check('everything there', !b.missing.length, `${b.shown} s ${b.missing}`); check('as many lamps in both', b.lamps === a.lamps, `${a.lamps} ${b.lamps}`);
      await page.keyboard.press('KeyB'); step = 'glow on'; await page.waitForTimeout(5000); const c = await facts(); await shot('keys-bloom'); check('B: the glow, in place', c.bloom && apart(b, c) < 0.01);
      await page.keyboard.press('Space'); await open('before'); await page.waitForTimeout(2000); const d = await facts(); await shot('keys-back'); check('and back, at the same place', apart(a, d) < 0.01 && turned(a, d) < 0.05, `${(apart(a, d) * 100).toFixed(2)} cm`);
      say(`sound ${a.sound} | ${b.sound}; opened in ${w.seen.shown.map((s) => `${s.mode} ${s.seconds} s`).join(', ')}; frame ${median(await page.evaluate(() => window.__lookWindow.long))} ms (no speed: one turn, unrepeated)`);
    }
    check('no errors', !errors.length, errors.slice(0, 4).join(' | ')); say(`from the disk ${w.seen.hits}, from the network ${w.seen.misses}; ${((Date.now() - t0) / 1000).toFixed(0)} s`);
  } catch (e) { check('it ran to the end', false, `${String(e.message).split('\n')[0]} ${JSON.stringify(await w?.context.pages().at(-1)?.evaluate(() => [window.__lookWindow?.missing, window.__lookWindow?.log]).catch(() => null))} ${errors.slice(0, 3).join(' | ')}`); }
  finally { giveBack(); await w?.close().catch(() => {}); }
  say(fails.length ? `${fails.length} failed` : 'all good'); return fails.length ? 1 : 0;
}
