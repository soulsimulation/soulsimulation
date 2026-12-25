// TRIAL, never merged (#7794): four real clients with fake minds build a one-floor bay and take it down again, one join
// each, with no browser; the world keeps its record and stands on. Asks laid into <out>/asks are filmed out of it.
//   node trial/n32-down.mjs --out <folder> [--until <minutes>]
import { appendFile, mkdir, mkdtemp, readFile, readdir, rename, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { setupParts } from '../tools/playtest/rack-bay/build-setup.mjs';
import { rehearse, simulatedHarness } from '../tools/playtest/rack-bay/site.mjs';
import { takes } from './n32-take.mjs';

const { values: o } = parseArgs({ options: { out: { type: 'string' }, until: { type: 'string', default: '60' } } });
const out = resolve(o.out), t0 = Date.now(), plan = 'mars:deck_single', folder = join(out, 'asks');
const say = (what, facts = {}) => console.log('FILM ' + JSON.stringify({ s: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
await mkdir(folder, { recursive: true });
const dir = await mkdtemp(join(out, 'w-')), inner = await simulatedHarness(dir, undefined, { history: true });
let busy = false, closed = false, site; const marks = { events: [] }, was = new Map();
const mark = async (what, facts = {}) => { marks.events.push({ what, at: Date.now(), ...facts }); say(what, { at: Date.now(), ...facts }); await writeFile(join(out, 'marks.json'), JSON.stringify(marks, null, 1)); };
/** Every describe the run itself asks for is written down: which part, where, in what. */
const heard = async answer => {
  if (!Array.isArray(answer?.nodes)) return answer;
  const lines = [];
  for (const n of answer.nodes) { const now = JSON.stringify([n.at?.map(v => +v.toFixed(2)), n.parent, n.slot]); if (was.get(n.id) !== now) { was.set(n.id, now); lines.push(JSON.stringify([Date.now(), n.id, String(n.kind).split('@')[0], n.title ?? null, n.at, n.parent, n.slot ?? null])); } }
  if (lines.length) await appendFile(join(out, 'moves.jsonl'), lines.join('\n') + '\n');
  return answer;
};
async function asks(page) {
  const url = new URL(page); url.searchParams.set('weather', 'clear');
  for (; !closed; await sleep(1000)) {
    const name = (await readdir(folder)).filter(f => f.endsWith('.json')).sort()[0]; if (!name) continue;
    busy = true;
    try { const ask = JSON.parse(await readFile(join(folder, name), 'utf8')); await rename(join(folder, name), join(folder, `${name}.done`)); say('ask', { name }); await takes(ask.takes, { url: url.href, out, say, ...ask.options }); }
    catch (e) { say('ask failed', { name, why: String(e.message ?? e).split('\n')[0] }); await rename(join(folder, name), join(folder, `${name}.bad`)).catch(() => {}); }
    busy = false;
  }
}
const harness = {
  async start() {
    const h = await inner.start(), god = async (...words) => heard(await h.god(...words));
    god.run = async (words, timeout) => { const r = await h.god.run(words, timeout); await heard(r.answer); return r; };
    marks.page = 'local'; void asks(h.page); return { ...h, god };
  },
  // the world stands for more takes until <out>/end or --until (minutes after the start)
  async close() { while (busy || !(await readdir(out)).includes('end') && Date.now() - t0 < Number(o.until) * 60_000) await sleep(1000); closed = true; say('closing'); await inner.close(); },
};
const result = await rehearse({ plan, list: setupParts(plan), dir, harness, takeDown: true,
  onError: e => say('failed', { step: e.step, detail: e.detail, why: String(e.message ?? e).split('\n')[0] }),
  async onReady({ site: x }) { site = x; marks.stock = site.stock; marks.planId = site.planId; await mark('the build opens'); },
  onBuilt: () => mark('all parts are in'), onLeft: () => mark('all have left the build'),
  onTakeDown: () => mark('the take-down opens'), onDown: () => mark('all parts are down') });
await writeFile(join(out, 'run.json'), JSON.stringify(result, null, 1)); say('result', { ok: result.ok, placed: result.placed, down: result.down?.parts, seconds: result.down?.seconds, failed: result.failed, refusals: result.refusals, clientErrors: result.clientErrors });
process.exit(result.ok ? 0 : 1);
