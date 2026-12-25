// TRIAL, never merged (#9142): a world's folder kept from an earlier run, served again on loopback, and takes filmed out
// of its record. No Soul joins, nothing is built.
//   node trial/n32-replay.mjs --world <the run's w-… folder> --asks <folder of asks> --out <folder>
import { mkdir, readFile, readdir } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { startOldPage } from '../tools/playtest/arena/new-engine/old-page.mjs';
import { newWorld, testOwner } from '../tools/playtest/rack-bay/staged.mjs';
import { takes } from './n32-take.mjs';

const { values: o } = parseArgs({ options: { world: { type: 'string' }, asks: { type: 'string' }, out: { type: 'string' } } });
const t0 = Date.now(), say = (what, facts = {}) => console.log('REPLAY ' + JSON.stringify({ s: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
await mkdir(resolve(o.out), { recursive: true });
let stack, owner, code = 0;
try {
  stack = await startOldPage({ template: 'worlds/templates/empty/genesis.json', dir: join(resolve(o.world), 'stack'), create: true, history: true, pinnedArtifacts: true });
  owner = testOwner(stack.base);
  const slug = await newWorld({ post: (path, body) => owner.post(path, body) }, { name: 'Joined build rehearsal', template: 'genesis', waitMs: 60_000 });
  const url = new URL(`/w/${slug}/`, stack.base); url.searchParams.set('weather', 'clear'); say('the kept world is served again');
  for (const name of (await readdir(o.asks)).filter(f => f.endsWith('.json')).sort()) {
    const ask = JSON.parse(await readFile(join(o.asks, name), 'utf8')); say('ask', { name });
    const done = await takes(ask.takes, { url: url.href, out: resolve(o.out), say, ...ask.options }); if (done.length < ask.takes.length) code = 1;
  }
} catch (e) { code = 1; say('failed', { why: String(e.stack ?? e).split('\n').slice(0, 4).join(' | ').replaceAll(process.cwd(), '.') }); }
finally { await owner?.close?.(); await stack?.stop?.(); say('closed'); }
process.exit(code);
