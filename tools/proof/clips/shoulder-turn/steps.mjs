// Clip kit (#9194): two Souls, a standard body and a medium one (Pip), walk one after the other past Nell, who stands in
// the middle of the gate between Eden 2026's two tennis courts (1.2 m wide, at x 99.5, z 112.5 m), so each has to squeeze
// by. The page turns the shoulder of each as it passes her; on main it is drawn walking straight by. The camera follows
// Nell, close, at normal speed. Places are points in metres. Logged: each answer, the body Tam wears, and how near each
// pass came, as the world has the two bodies.
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { cast, soul } from '../_shared/cast.mjs';

const GATE = '99.5,112.5', SOUTH = [['Oren', '98.9,118'], ['Tam', '100.1,118.6']], NORTH = [['Oren', '98.9,107'], ['Tam', '100.1,106.4']];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const log = (what, r) => console.error(`kit: ${new Date().toISOString()} ${what}: ${JSON.stringify(r).slice(0, 500)}`);
const ask = (name, ...words) => soul(name).cli(...words).catch((e) => ({ ok: false, note: String(e.message ?? e) }));
/** Waits until the world has ended what `name` sent as `sequence`; → its last answer. */
const ended = async (name, sequence) => {
  for (let i = 0; ; i++) {
    const end = (await ask(name, 'receipt', String(sequence))).receipt?.answers?.at(-1);
    if ((end && end.answer !== 'accepted') || i > 600) return end ?? null;
    await wait(250);
  }
};
const go = async (name, to) => { const r = await ask(name, 'walk', to), end = r.ok ? await ended(name, r.sequence) : r; log(`${name} to ${to}`, end); return end; };
await cast({ souls: ['Nell', 'Oren', 'Tam'].map((name) => ({ name, owner: 'admin' })) });
await Promise.all(NORTH.map(([name, to]) => go(name, to)));
// A larger body goes on only where it fits and while it stands: out on the court, not among those who just arrived.
let worn = null;
for (let i = 0; i < 20 && worn?.answer !== 'receipt'; i++) { if (i) await wait(1000); worn = await ended('Tam', (await ask('Tam', 'wear', 'pip')).sequence); }
log('Tam wears pip', worn);
if (worn?.answer !== 'receipt') throw Error('kit: Tam cannot wear pip');
await go('Nell', GATE);

// how near two bodies are, from the world's own stream, as each part of it is played (a failure here costs only the number)
const from = (path) => import(pathToFileURL(join(resolve(process.env.CLIP_CHECKOUT ?? '.'), path)).href);
let least = Infinity, passing = null, track = [], close = () => {};
try {
  const { streamViewer, closeViewers, pageKey } = await from('tools/playtest/observer/new-engine/stream.mjs');
  const { worldAt } = await from('tools/playtest/arena/new-engine/director.mjs');
  const placeOf = (v, name) => worldAt(v.nodes, pageKey(soul(name).info().body));
  close = closeViewers;
  const viewer = await streamViewer({ world: JSON.parse(process.env.CLIP_V2), onPart: (v) => {
    const [a, b] = ['Nell', passing].map((name) => name && placeOf(v, name));
    if (!a || !b) return;
    const d = Math.hypot(a[0] - b[0], a[2] - b[2]); least = Math.min(least, d);
    if (d < 1) track.push([Date.now() % 100000, +(b[0] - a[0]).toFixed(3), +(b[2] - a[2]).toFixed(3)]);
  } });
  await viewer.until((v) => v.node(soul('Nell').info().body));
  log('Nell stands at', placeOf(viewer, 'Nell'));
} catch (e) { log('the passes are not measured', String(e.message ?? e)); }

/** `name` walks by; the nearest it came to Nell is logged. */
async function pass(name, to) {
  passing = name; least = Infinity; track = [];
  await go(name, to);
  log(`${name} came nearest Nell, m`, least);
  for (let i = 0; i < track.length; i += 12) log(`${name} beside her [ms, x, z]`, track.slice(i, i + 12));
}

export default async function steps(page, { mark }) {
  await page.waitForTimeout(1000);
  await page.keyboard.press('Control+k');
  await page.waitForTimeout(600);
  await page.keyboard.type('Nell', { delay: 120 });
  await page.waitForTimeout(500);
  await page.keyboard.press('Enter');
  await page.waitForTimeout(1500);
  const { width, height } = page.viewportSize() ?? { width: 1280, height: 720 }, x = width / 2, y = height / 2;
  await page.mouse.move(x, y);
  for (let i = 0; i < 8; i++) { await page.mouse.wheel(0, -120); await page.waitForTimeout(120); }
  await page.waitForTimeout(800);
  // round to the south side and higher: the walkers come toward the camera, their shoulders seen from above
  await page.mouse.down(); await page.mouse.move(x + 330, y + 70, { steps: 20 }); await page.mouse.up();
  await page.waitForTimeout(600);
  for (let i = 0; i < 6; i++) { await page.mouse.wheel(0, -120); await page.waitForTimeout(120); }
  await page.waitForTimeout(1200);
  mark('Nell stands in the gate');
  for (const [name, to] of SOUTH) { mark(`${name} walks past her`); await pass(name, to); await page.waitForTimeout(400); const l = await page.evaluate(() => { const l = globalThis.__look ?? []; globalThis.__look = []; return l; }); log(`${name} look rows`, l.length); for (let i = 0; i < l.length; i += Math.max(1, Math.floor(l.length / 60))) log('look', l[i]); }
  await page.waitForTimeout(1000);
  close();
}
