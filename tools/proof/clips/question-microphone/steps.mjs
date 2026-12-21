// Clip kit (#8648): at Eden 2026's classroom lecture a listener brings a microphone from the stage to the question stand
// and asks with it in a hand, while the speaker stands at the lectern. Everything but the question is off camera.
import { cast, find, soul, walk } from '../_shared/cast.mjs';

const ROOM = 'Classroom in eden-classroom-1', MIC = 'stage-microphone-lead', STAND = 'classroom-conference-question';
const souls = [['Sol', 'kweku'], ['Ash', 'pip'], ['Bay', 'ghost']];
const log = (what, r) => console.error(`kit: ${new Date().toISOString()} ${what}: ${JSON.stringify(r).slice(0, 500)}`);
await cast({ souls: souls.map(([name]) => ({ name, owner: 'admin' })) });
for (const [name, preset] of souls) log(`${name} wear ${preset}`, await soul(name).cli('wear', preset).catch((e) => ({ ok: false, note: String(e.message ?? e) })));
await walk('Ash', MIC);
const mic = await find('Ash', MIC);
if (!mic) throw Error('kit: microphone not found');
log('Ash pick_up', await soul('Ash').cli('act', 'pick_up', mic.id, '--wait'));
for (const name of ['Sol', 'Bay']) await walk(name, ROOM);
const lecture = await find('Sol', 'classroom-hall-lecture');
if (!lecture) throw Error('kit: lecture not found');
log('Sol join speaker', await soul('Sol').cli('join', lecture.id, 'speaker'));
log('Bay join', await soul('Bay').cli('join', lecture.id));
await walk('Ash', STAND);
log('Ash holds', (await soul('Ash').cli('look')).holding ?? null);
log('Ash inspect microphone', await soul('Ash').cli('inspect', mic.id));

export default async function steps(page, { mark }) {
  await page.waitForTimeout(2000);
  await page.keyboard.press('Control+k');
  await page.waitForTimeout(600);
  await page.keyboard.type('Ash', { delay: 120 });
  await page.waitForTimeout(500);
  await page.keyboard.press('Enter');
  await page.waitForTimeout(1500);
  mark('follow Ash');
  const view = await page.locator('#view').boundingBox().catch(() => null), x = view ? view.x + view.width / 2 : 640, y = view ? view.y + view.height / 2 : 360;
  await page.mouse.move(x, y);
  for (let i = 0; i < 8; i++) { await page.mouse.wheel(0, 120); await page.waitForTimeout(120); }
  await page.waitForTimeout(2500);
  mark('Ash asks');
  log('Ash say', await soul('Ash').cli('say', 'May I ask one thing?'));
  await page.waitForTimeout(3500);
  // round the asker, for a view of the microphone, the stand and the lectern together
  for (const k of [1, 2, 3]) {
    await page.mouse.down(); await page.mouse.move(x + 180, y, { steps: 12 }); await page.mouse.up(); await page.mouse.move(x, y);
    await page.waitForTimeout(2500);
    mark(`view ${k}`);
  }
}
