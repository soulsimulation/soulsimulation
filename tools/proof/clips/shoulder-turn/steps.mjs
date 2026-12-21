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
const go = async (name, to) => { const r = await ask(name, 'walk', to, '--wait'); log(`${name} to ${to}`, { ok: r.ok, code: r.code, note: r.note, answers: r.receipt?.answers?.at(-1) }); return r; };
await cast({ souls: ['Nell', 'Oren', 'Tam'].map((name) => ({ name, owner: 'admin' })) });
await Promise.all(NORTH.map(([name, to]) => go(name, to)));
// A larger body goes on only where it fits: out on the court, not among those who just arrived.
const worn = await ask('Tam', 'wear', 'pip');
for (let i = 0, end; i < 40 && end !== 'receipt' && end !== 'refused'; i++) {
  await wait(250);
  const r = await ask('Tam', 'receipt', String(worn.sequence)); end = r.receipt?.answers?.at(-1)?.answer;
  if (end === 'refused') throw Error(`kit: Tam cannot wear pip: ${JSON.stringify(r.receipt.answers.at(-1)).slice(0, 300)}`);
  if (end === 'receipt') log('Tam wears pip', r.receipt.answers.at(-1));
}
await go('Nell', GATE);

// how near two bodies are, from the world's own stream, as each part of it is played
const from = (path) => import(pathToFileURL(join(resolve(process.env.CLIP_CHECKOUT ?? '.'), path)).href);
const { streamViewer, closeViewers, pageKey } = await from('tools/playtest/observer/new-engine/stream.mjs');
const { worldAt } = await from('tools/playtest/arena/new-engine/director.mjs');
let least = Infinity, passing = null;
const viewer = await streamViewer({ world: JSON.parse(process.env.CLIP_V2), onPart: (v) => {
  const [a, b] = ['Nell', passing].map((name) => name && worldAt(v.nodes, pageKey(soul(name).info().body)));
  if (a && b) least = Math.min(least, Math.hypot(a[0] - b[0], a[2] - b[2]));
} });
await viewer.until((v) => v.node(soul('Nell').info().body));
log('Nell stands at', worldAt(viewer.nodes, pageKey(soul('Nell').info().body)));

/** `name` walks by; the nearest it came to Nell is logged. */
async function pass(name, to) {
  passing = name; least = Infinity;
  await go(name, to);
  log(`${name} came nearest Nell, m`, least);
}

export default async function steps(page, { mark }) {
  await page.waitForTimeout(1000);
  await page.keyboard.press('Control+k');
  await page.waitForTimeout(600);
  await page.keyboard.type('Nell', { delay: 120 });
  await page.waitForTimeout(500);
  await page.keyboard.press('Enter');
  await page.waitForTimeout(1500);
  const view = await page.locator('#view').boundingBox().catch(() => null), x = view ? view.x + view.width / 2 : 640, y = view ? view.y + view.height / 2 : 360;
  await page.mouse.move(x, y);
  for (let i = 0; i < 8; i++) { await page.mouse.wheel(0, -120); await page.waitForTimeout(120); }
  await page.waitForTimeout(1500);
  mark('Nell stands in the gate');
  for (const [name, to] of SOUTH) { mark(`${name} walks past her`); await pass(name, to); await page.waitForTimeout(500); }
  await page.waitForTimeout(1000);
  closeViewers();
}
