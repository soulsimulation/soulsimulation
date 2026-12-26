// TRIAL (#4932), never merged, NOT RUN YET: the outing's way into a world that runs already, tried on a throwaway world: three Souls ask with the served
// client, an operator lets each in by its code (v2/tools/ops/test-soul, as its runbook says), scripted minds drive, and each is retired alone at the end.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { worldOf } from '../../tools/launch-video/scene.mjs';
import { startWorld, stopWorld } from '../../tools/playtest/arena/new-engine/world.mjs';
import { closeViewers, streamViewer } from '../../tools/playtest/observer/new-engine/stream.mjs';

const hide = (s) => s.replace(/https?:\/\/127[^\s"]*/g, '<local>').replace(/([A-Z0-9]{4}-[A-Z0-9]{4})/g, '<code>');
const dir = mkdtempSync(join(tmpdir(), 'door-')), out = join(dir, 'run'), NAMES = ['Tansy', 'Corin', 'Piet'], say = (...x) => console.log('door:', ...x), bad = [], souls = [], seen = new Set();
const made = { template: 'worlds/templates/mars-bombay-beach.json', map: 'content/worlds/mars/map.json', rows: [{ def: 'core/open-car@1', entry: 'eden:open_car', forms: 'own' }], add: [{ op: 'place', def: 'core/open-car@1', name: 'camp-car', p: [-93.07, 29.02], r: 3.1283 }] };
const { facts } = worldOf(made, dir), world = await startWorld({ facts, dir: join(dir, 'world'), history: true }), slug = /\/w\/([^/]+)\//.exec(world.page)[1];
const op = (...a) => { const r = spawnSync(process.execPath, ['v2/tools/ops/test-soul', ...a, '--directory', new URL(world.directory).origin], { encoding: 'utf8' }); return { ok: r.status === 0, s: (r.stdout + r.stderr).trim() }; };
try {
  writeFileSync(join(dir, 'ask.txt'), 'Take the car to the town and back.\n');
  const p = spawn(process.execPath, ['tools/playtest/outing/outing.mjs', '--out', out, '--ask', join(dir, 'ask.txt'), '--names', NAMES.join(','), '--page', world.page, '--homes', dir, '--fake', '--minutes', '15', '--quiet', '120'], { env: process.env, stdio: ['ignore', 'pipe', 'pipe'] });
  let log = '', over = false; const t0 = Date.now(); for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { log += d; }); p.on('close', (c) => { over = true; say('the outing ended', c); });
  while (!over && Date.now() - t0 < 17 * 60e3) {
    for (const l of existsSync(join(out, 'codes.txt')) ? readFileSync(join(out, 'codes.txt'), 'utf8').trim().split('\n').filter(Boolean) : []) if (!seen.has(l)) { seen.add(l); const [name, code] = l.split(' '), r = op('approve', slug, code); say('approve', name, r.ok); if (r.ok) souls.push(JSON.parse(r.s).soul); else bad.push(`${name}: ${hide(r.s)}`); }
    await sleep(500);
  }
  if (!over) p.kill('SIGTERM');
  say(`its own log:\n${hide(log.slice(0, 2500))}\n...\n${hide(log.slice(-3500))}`);
  const v = await streamViewer({ world, pkg: process.env.V2_REPLICA_PKG }); await v.until((x) => x.nodes.size > 0, 60_000);
  const here = () => [...v.nodes.values()].filter((n) => NAMES.includes(n.name)).map((n) => n.name);
  say('in the world before:', here().join(' ') || 'nobody');
  for (const s of souls) say('retire', op('retire', s).ok);
  await v.until(() => !here().length, 30_000); say('in the world after:', here().join(' ') || 'nobody'); say('list', hide(op('list').s));
  if (here().length) bad.push('somebody stayed'); if (souls.length !== 3) bad.push(`${souls.length} let in`);
} finally { closeViewers(); await stopWorld(world); }
say(bad.length ? `FAIL ${bad.join('; ')}` : 'PASS'); process.exit(bad.length ? 1 : 0);
