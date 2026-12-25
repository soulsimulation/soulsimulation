// node full.mjs <eden|mars> [places|switches] [--out <folder>]   the owner's own command, `run()` of window.mjs, unseen: only the browser is made headless.
// Every key at every place, before, after and with the glow; the mouse and the walk; ten switches in a row; and the end by closing.
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'; import { createRequire } from 'node:module'; import { tmpdir } from 'node:os'; import { join, resolve } from 'node:path'; import { fileURLToPath, pathToFileURL } from 'node:url';
import { HOURS, PLACE_KEYS } from './pure.mjs'; import { WORLDS } from './worlds.mjs';
const name = process.argv[2], part = ['places', 'switches'].includes(process.argv[3]) ? process.argv[3] : null, places = part !== 'switches', switches = part !== 'places', world = WORLDS[name], i = process.argv.indexOf('--out'), out = resolve(i > 0 ? process.argv[i + 1] : process.env.LOOKS_OUT ?? './runs/full'), T0 = Date.now(), at = () => `${((Date.now() - T0) / 1000).toFixed(0)} s`;
mkdirSync(out, { recursive: true }); process.argv = process.argv.slice(0, 2); // the command is typed without anything behind it
const say = console.log.bind(console), told = [], fails = [], errors = [], rows = [], check = (what, ok, more = '') => { say(`${ok ? 'ok  ' : 'FAIL'}  ${what}${more ? `  (${more})` : ''}`); if (!ok) fails.push(what); };
const mac = process.platform === 'darwin', HOME = existsSync(new URL('./here.mjs', import.meta.url)) ? await import('./here.mjs') : null; if (HOME) process.env.PLAYWRIGHT_BROWSERS_PATH = HOME.chromium;
const need = createRequire(import.meta.url), { chromium } = need(['./node_modules/playwright-core', '../../node_modules/.pnpm/node_modules/playwright-core'].find((p) => existsSync(new URL(p, import.meta.url))) ?? 'playwright-core');
let context = null; const launch = chromium.launchPersistentContext.bind(chromium), plain = chromium.launch.bind(chromium);
chromium.launchPersistentContext = async (profile, o) => (context = await launch(profile, { ...o, headless: true })); chromium.launch = (o) => plain({ ...o, headless: true });
const release = mac ? await HOME.turn({ say }) : () => {}, dir = mkdtempSync(join(tmpdir(), 'look-full-')), LIMIT = 560_000; let given = false, void_ = false;
const giveBack = () => { if (given) return; given = true; clearTimeout(timer); release(); };
const timer = setTimeout(() => { void_ = true; say('out of time: this run is void'); giveBack(); void context?.close().catch(() => {}); }, LIMIT);
console.log = (...a) => { told.push(a.join(' ')); say('   |', ...a); };
try {
  const { run } = await import('./window.mjs'); await run(name, pathToFileURL(dir + '/try.mjs')); if (!context) throw Error('no window');
  const page = context.pages()[0]; let step = 'opening';
  page.on('pageerror', (e) => errors.push(`[${step}] ${String(e.stack ?? e).slice(0, 300)}`)); page.on('console', (m) => { const t = m.text(); if ((m.type() === 'error' || (m.type() === 'warning' && /look|shader|WebGL|THREE|program/i.test(t))) && !/Multiple instances of Three\.js|404 \(\)|favicon/.test(t)) errors.push(`[${step}] ${m.type()}: ${t.slice(0, 260)}`); });
  const open = (mode) => page.waitForFunction((m) => window.__lookWindow?.open && window.__lookWindow.state.mode === m, mode, { timeout: 100_000 });
  const facts = () => page.evaluate(() => { const W = window.__lookWindow; return { ...W.view(), mode: W.state.mode, bloom: W.state.bloom, buttons: W.state.buttons, minute: window.__tryMinute ?? null, on: window.__soulsLookNext?.on ?? null, shown: W.shown, missing: W.missing, lamps: window.__soulsLiving?.lights, seen: [...document.body.querySelectorAll('*')].filter((e) => !e.classList.contains('look-seen') && getComputedStyle(e).visibility === 'visible' && e.getClientRects().length).length }; });
  const apart = (p, q) => Math.hypot(...p.position.map((v, n) => v - q.position[n])), turned = (p, q) => Math.acos(Math.min(1, p.direction.reduce((s, v, n) => s + v * q.direction[n], 0))) * 180 / Math.PI;
  await open('before'); const first = await facts(); check('it opens with before, at noon, complete, and nothing but the world on the screen', first.mode === 'before' && first.minute === 720 && !first.missing.length && first.seen === 0, `${first.shown} s, ${first.missing}`);
  const round = async (label, hours) => {
    for (const [n, p] of world.places.entries()) { step = `${label}, ${p.name}`; await page.keyboard.press(PLACE_KEYS[n]); await page.waitForTimeout(700); await page.waitForFunction(() => window.__lookWindow.still(1500), null, { timeout: 12_000 }).catch(() => say(`      ${label}, ${p.name}: still drawing after 12 s`));
      for (const key of hours) { const [hour, minute] = HOURS[key]; await page.keyboard.press(key); await page.waitForTimeout(1300); const f = await facts(), off = Math.hypot(...f.position.map((v, m) => v - p.eye[m]));
        rows.push({ label, place: p.name, hour, off, minute: f.minute, lamps: f.lamps, right: off < 0.01 && f.minute === minute && f.missing.length === 0 && f.seen === 0 });
        await page.screenshot({ path: join(out, `${name}-${label}-${n + 1}-${hour.replace(/[^a-z]+/g, '-')}.jpg`), type: 'jpeg', quality: 88 }); } }
    const mine = rows.filter((r) => r.label === label), bad = mine.filter((r) => !r.right); check(`${label}: ${world.places.length} places, ${hours.length} hours each, by key`, !bad.length, bad.length ? JSON.stringify(bad.slice(0, 3)) : `${mine.length} pictures, ${at()}`);
  };
  const all = Object.keys(HOURS); if (places) await round('before', all);
  // the mouse and the walk, each by itself
  if (switches) {
  step = 'walking'; await page.keyboard.press(PLACE_KEYS[0]); await page.keyboard.press('Digit1'); await page.waitForTimeout(900);
  const moves = { 'drag': async (b) => { await page.mouse.move(700, 450); await page.mouse.down({ button: b ?? 'left' }); await page.mouse.move(790, 470, { steps: 6 }); await page.mouse.up({ button: b ?? 'left' }); }, 'right drag': () => moves.drag('right'), 'wheel': () => page.mouse.wheel(0, 240) };
  for (const k of ['KeyW', 'KeyS', 'KeyA', 'KeyD', 'KeyQ', 'KeyE']) moves[k.slice(3)] = async () => { await page.keyboard.down(k); await page.waitForTimeout(450); await page.keyboard.up(k); };
  moves['Shift and W'] = async () => { await page.keyboard.down('ShiftLeft'); await moves.W(); await page.keyboard.up('ShiftLeft'); };
  const still_ = []; for (const [what, f] of Object.entries(moves)) { const a = await facts(); await f(); await page.waitForTimeout(700); const b = await facts(); if (apart(a, b) < 0.02 && turned(a, b) < 0.2) still_.push(what); } check('mouse, W A S D, Q E, Shift: each moves the picture', !still_.length, still_.length ? `not: ${still_.join(', ')}` : Object.keys(moves).join(', '));
  await page.keyboard.press('KeyU'); await page.waitForTimeout(600); const u = await facts(); await page.keyboard.press('KeyU'); await page.waitForTimeout(600); const v = await facts(); check("U shows the page's buttons and hides them again", u.seen > 0 && v.seen === 0, `${u.seen} and ${v.seen}`);
  }
  // after, from where the walk has ended
  const a = await facts(); step = 'to after'; await page.keyboard.press('Space'); await open('after'); await page.waitForTimeout(1500); const b = await facts(); check('SPACE: after, at the same place, angle and hour', b.on === true && a.on !== true && apart(a, b) < 0.01 && turned(a, b) < 0.05 && a.minute === b.minute && Math.abs(a.fov - b.fov) < 0.01, `${(apart(a, b) * 100).toFixed(2)} cm, ${b.shown} s`);
  if (places) await round('after', all);
  step = 'glow'; await page.keyboard.press('KeyB'); await page.waitForTimeout(4000); check('B: the glow, without opening again', (await facts()).bloom === true); if (places) await round('glow', ['Digit3', 'Digit4']);
  await page.keyboard.press('KeyB'); await page.waitForTimeout(700); check('B again: the glow goes', (await facts()).bloom === false);
  // ten switches in a row
  if (switches) {
  const from = await facts(), times = []; let mode = 'after', wrong = []; for (let n = 0; n < 10; n++) { step = `switch ${n + 1}`; mode = mode === 'after' ? 'before' : 'after'; await page.keyboard.press('Space'); await open(mode); const f = await facts(); times.push(f.shown); if (apart(from, f) > 0.01 || turned(from, f) > 0.05 || f.minute !== from.minute || f.missing.length || f.lamps !== from.lamps) wrong.push([n + 1, mode, +apart(from, f).toFixed(3), f.minute, f.missing, f.lamps]); }
  check('ten switches in a row: the same place, hour and lamps each time', !wrong.length, wrong.length ? JSON.stringify(wrong) : `each ${Math.min(...times)} to ${Math.max(...times)} s, ${at()}`);
  say(`      before opened in ${times.filter((_, n) => n % 2 === 0).join(', ')} s; after in ${times.filter((_, n) => n % 2).join(', ')} s`);
  step = 'to before'; if (mode === 'after') { await page.keyboard.press('Space'); await open('before'); } step = 'B from before'; await page.keyboard.press('KeyB'); await open('after'); check('B from before opens after with the glow', (await facts()).bloom === true);
  }
  // the end, by closing the window
  step = 'closing'; const t = Date.now(); let ended = false; context.on('close', () => { ended = true; }); await page.close(); while (!ended && Date.now() - t < 15_000) await new Promise((r) => setTimeout(r, 100));
  check('closing the window ends the command', ended && told.includes('The window is closed.'), `${((Date.now() - t) / 1000).toFixed(1)} s`);
  const own = errors.filter((e) => !e.startsWith('[closing]')); check('no errors in the page', !own.length, [...new Set(own)].slice(0, 5).join(' | ')); check('nothing alarming said in the terminal', !told.some((l) => /did not|crashed|without waiting|gone/.test(l)), told.filter((l) => /did not|crashed|without waiting|gone/.test(l)).join(' | '));
} catch (e) { check('it ran to the end', false, `${String(e.message).split('\n')[0]} ${[...new Set(errors)].slice(0, 3).join(' | ')}`); }
finally { giveBack(); console.log = say; await context?.close().catch(() => {}); rmSync(dir, { recursive: true, force: true }); }
writeFileSync(join(out, `${name}-${part ?? 'full'}.json`), JSON.stringify({ rows, errors, told, fails }, null, 1)); say(`${name}${part ? `, ${part}` : ''}: ${void_ ? 'VOID, ' : ''}${fails.length ? `${fails.length} failed` : 'all good'}, ${at()}`); process.exit(fails.length ? 1 : 0);
