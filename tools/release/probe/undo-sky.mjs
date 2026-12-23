// Trial only, never for main: does an undo of an edit on the world's own node still work after a timer of the sky has
// written there? A fresh world, its creator's own client, real time: a storm of 5 minutes, four edits, the storm's end,
// then undo until nothing is left or it is refused twice. Run inside a checkout:
//   node undo-sky.mjs --checkout <dir> --dir <fresh>
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const opt = (k) => { const i = process.argv.indexOf(`--${k}`); return i > 0 ? process.argv[i + 1] : null; };
const checkout = resolve(opt('checkout')), dir = resolve(opt('dir'));
const from = (p) => import(pathToFileURL(join(checkout, p)).href);
process.env.SOULS_REPLICA_PKG ??= process.env.V2_REPLICA_PKG;
const { startWorld, stopWorld } = await from('tools/playtest/arena/new-engine/world.mjs');
const { pairCreator } = await from('tools/playtest/rack-bay/rack-bay.mjs');
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const t0 = Date.now();
const say = (...x) => console.log(`${((Date.now() - t0) / 1000).toFixed(0).padStart(4)} s`, ...x.map((v) => (typeof v === 'string' ? v : JSON.stringify(v))));
mkdirSync(join(dir, 'web'), { recursive: true });
writeFileSync(join(dir, 'web/index.html'), '<!doctype html><title>no page</title>');
const world = await startWorld({ template: 'worlds/templates/hello-hamlet.json', dir: join(dir, 'world'), env: { V2_WEB: join(dir, 'web') } });
say('world up');
const god = await pairCreator({ world, worldDir: world.dir, dir });
const short = (a) => { const { ok, code, detail, undone, what, left, says, names, fix, next, hint } = a ?? {}; return JSON.stringify({ ok, code, detail, undone, what, left, says, names, fix, next, hint }).slice(0, 700); };
const run = async (...w) => { const a = await god(...w); say(`$ souls-god ${w.join(' ')}\n       `, short(a)); return a; };
try {
  let nodes = [];
  for (let i = 0; i < 240 && !nodes.length; i++) { nodes = (await god('describe')).nodes ?? []; if (!nodes.length) await wait(500); }
  const ground = nodes.find((n) => /:ground$/.test(n.kind)), place = nodes.find((n) => /:place$/.test(n.kind)), root = nodes.find((n) => !n.in?.length && n.id !== ground?.id) ?? nodes[0];
  say('nodes', nodes.length, 'ground', ground?.id ?? null, 'a place', place?.name ?? place?.id ?? null, 'root', root?.id ?? null, root?.kind ?? null);
  const sky = async () => { const r = await god('describe', String(root.id)); return JSON.stringify(r).slice(0, 2600); };
  say('the world node, as described:', await sky());
  // a control: an undo on the world's node before any timer has fired
  await run('sky', '--palette', 'dawn');
  await run('undo');
  // the edits, oldest first
  await run('time', '18:00');
  const first = await run('arrival', '--clear'); const storm = await run('weather', '--kind', 'storm', '--minutes', '5');
  await run('sky', '--palette', 'dusk');
  const no = await run('arrival', 'none-such'), named = /ground\): (.*)$/.exec(no.detail ?? '')?.[1]?.split(', ').at(-1);
  await run('arrival', String(named));
  const until = Date.now() + 330_000;
  say('waiting for the storm to end');
  while (Date.now() < until) await wait(5000);
  say('the world node now:', await sky());
  let refused = 0;
  for (let i = 0; i < 9 && refused < 2; i++) { const a = await run('undo'); if (!a.ok) refused++; else refused = 0; if (a.code === 'undo.nothing') break; }
  say('the world node at the end:', await sky());
  say('ROWS', { storm: storm.ok, first: first.ok });
} catch (e) { say('PROBE FAILED', String(e?.stack ?? e).slice(0, 1500)); process.exitCode = 1; }
finally { await god.quit(); await stopWorld(world); }
try { say('worldd says:\n', readFileSync(join(dir, 'world/logs/worldd.log'), 'utf8').split('\n').slice(-15).join('\n')); } catch {}
