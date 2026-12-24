// Serves a world of `size` m with a sea and a lake and keeps what the page's own stream reader gives the page. Trial only.
//   V2_REPLICA_PKG=<pkg> node --import=./tools/test-harness/web-loader.mjs .trial/grab.mjs <size> <out>
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { serialize } from 'node:v8';
import { sized } from '../v2/tools/bench/large/facts.mjs';
import { startWorld, stopWorld } from '../tools/playtest/arena/new-engine/world.mjs';
const size = Number(process.argv[2]), out = resolve(process.argv[3]), dir = join(process.env.RUNNER_TEMP, `w${size}`), h = size / 2 - 10, sleep = (ms) => new Promise((r) => setTimeout(r, ms));
rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
const t = sized(JSON.parse(readFileSync('worlds/templates/mars-two.json', 'utf8')), size, 'camp');
t.batches.push({ note: 'a sea in the south, as low as the town template has it, and a lake in the north at the level a lake has by itself', ops: [
  { op: 'place', def: 'core/lake@1', name: 'sea', shape: { area: [[-h, 250], [h, 250], [h, h], [-h, h]] }, params: { level: -0.55, depth: 5.5, edge: 18 } },
  { op: 'place', def: 'core/lake@1', name: 'lake', shape: { area: [[-h, -h], [h, -h], [h, -250], [-h, -250]] } }] });
const made = join(dir, 'template.json'), facts = join(dir, 'facts.json');
writeFileSync(made, JSON.stringify(t));
execFileSync(process.execPath, ['--max-old-space-size=12000', 'v2/tools/import-eden/export/export.ts', '--template', made, '--map', 'content/worlds/mars/map.json', '--out', facts], { stdio: ['ignore', 'ignore', 'inherit'] });
const world = await startWorld({ facts, dir: join(dir, 'w'), log: join(dir, 'run.log'), readyMs: 1_500_000 });
let code = 0;
try {
  const pkg = resolve(process.env.V2_REPLICA_PKG);
  registerHooks({ resolve: (s, c, next) => (s === 'replica' ? { url: pathToFileURL(join(pkg, 'replica.js')).href, shortCircuit: true } : next(s, c)) });
  const net = globalThis.fetch;
  globalThis.fetch = async (u, o) => (String(u).startsWith('file:') ? new Response(readFileSync(fileURLToPath(String(u))), { headers: { 'content-type': 'application/wasm' } }) : net(u, o));
  const told = []; globalThis.self = { onmessage: null, postMessage: (m) => told.push(structuredClone(m)) };
  const { stream } = await (await net(`${world.page}views/world.json`)).json(), at = new URL(stream.endsWith('/') ? stream : `${stream}/`, world.page).href;
  await import('../apps/web/src/v2-engine/source/worker.ts');
  globalThis.self.onmessage({ data: { stream: at } });
  for (let i = 0; i < 1200 && !told.some((m) => (m.s ?? m.p)?.nodes?.some((n) => n.waterLevel !== undefined)); i++) await sleep(100);
  await sleep(10_000);
  const kinds = {}; for (const m of told) kinds[m.t] = (kinds[m.t] ?? 0) + 1;
  console.log(`WORLD ${size} m, messages ${JSON.stringify(kinds)}`, told.filter((m) => m.t === 'error').slice(0, 3));
  const nodes = told.flatMap((m) => (m.t === 'snapshot' ? m.s.nodes : m.t === 'part' ? m.p.nodes : [])), ground = nodes.find((n) => n.farBox || n.tiles || n.far);
  console.log(`NODES ${nodes.length}: ${JSON.stringify(Object.entries(nodes.reduce((c, n) => ((c[n.kind] = (c[n.kind] ?? 0) + 1), c), {})).sort((x, y) => y[1] - x[1]).slice(0, 25))}`);
  for (const n of nodes) if (/ground|land|world|zone|lake|water/.test(n.kind)) console.log(`NODE ${n.kind} ${Object.entries(n).filter(([, v]) => v !== undefined).map(([k, v]) => `${k}:${v?.length ?? (typeof v === 'object' ? 'o' : v)}`).join(' ')}`.slice(0, 600));
  if (ground) console.log(`GROUND ${ground.kind}: far ${ground.far?.length ?? 'none'}, farBox ${JSON.stringify(ground.farBox)}, tiles ${ground.tiles?.length ?? 'none'}`); else console.log('GROUND none');
  for (const n of nodes) if (n.waterLevel !== undefined) console.log(`WATER ${n.kind} level ${n.waterLevel} mm, outline ${n.outline?.length ?? 'none'}, line ${n.line?.length ?? 'none'}`);
  writeFileSync(out, serialize(told.filter((m) => m.t === 'snapshot' || m.t === 'part')));
} catch (e) { console.log(e); console.log(readFileSync(join(dir, 'run.log'), 'utf8').slice(-3000)); code = 1; } finally { await stopWorld(world); }
process.exit(code);
