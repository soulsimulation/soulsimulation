// Clip kit (#9194): two Souls, a standard body and a medium one (Pip), walk one after the other past Nell, who stands in
// the gate between Eden 2026's two tennis courts (1.2 m wide, at x 99.5, z 112.5 m), and back. The page turns the
// shoulder of each as it passes her; on main it is drawn walking straight by. The camera follows Nell, close, at normal
// speed. Places are points in metres; each walk's answer is logged.
import { cast, soul } from '../_shared/cast.mjs';

const GATE = '99.75,112.5', SOUTH = [['Oren', '98.9,118'], ['Tam', '100.1,118.6']], NORTH = [['Oren', '98.9,107'], ['Tam', '100.1,106.4']];
const log = (what, r) => console.error(`kit: ${new Date().toISOString()} ${what}: ${JSON.stringify(r).slice(0, 500)}`);
const go = async (name, to) => { const r = await soul(name).cli('walk', to, '--wait').catch((e) => ({ ok: false, note: String(e.message ?? e) })); log(`${name} to ${to}`, r); return r; };
await cast({ souls: ['Nell', 'Oren', 'Tam'].map((name) => ({ name, owner: 'admin' })) });
log('Tam wear pip', await soul('Tam').cli('wear', 'pip').catch((e) => ({ ok: false, note: String(e.message ?? e) })));
await Promise.all(NORTH.map(([name, to]) => go(name, to)));
await go('Nell', GATE);
log('Nell look', await soul('Nell').cli('look'));

export default async function steps(page, { mark }) {
  await page.waitForTimeout(2000);
  await page.keyboard.press('Control+k');
  await page.waitForTimeout(600);
  await page.keyboard.type('Nell', { delay: 120 });
  await page.waitForTimeout(500);
  await page.keyboard.press('Enter');
  await page.waitForTimeout(1500);
  const view = await page.locator('#view').boundingBox().catch(() => null), x = view ? view.x + view.width / 2 : 640, y = view ? view.y + view.height / 2 : 360;
  await page.mouse.move(x, y);
  for (let i = 0; i < 8; i++) { await page.mouse.wheel(0, -120); await page.waitForTimeout(120); }
  await page.waitForTimeout(2000);
  mark('Nell stands in the gate');
  for (const [name, to] of SOUTH) { mark(`${name} walks past her`); await go(name, to); await page.waitForTimeout(800); }
  // round to the other side, then both walk back
  await page.mouse.down(); await page.mouse.move(x + 220, y, { steps: 14 }); await page.mouse.up();
  await page.waitForTimeout(1200);
  for (const [name, to] of NORTH) { mark(`${name} walks back past her`); await go(name, to); await page.waitForTimeout(800); }
  await page.waitForTimeout(1500);
}
