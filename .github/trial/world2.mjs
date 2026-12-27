// world.mjs <dir> <port>: Eden of this checkout, seen by a viewer; writes every body and car twice a second
import { appendFileSync, existsSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const [dir, port] = process.argv.slice(2), from = (p) => import(pathToFileURL(resolve(p)).href);
const { startWorld, stopWorld } = await from('tools/playtest/arena/new-engine/world.mjs');
const { streamViewer, closeViewers } = await from('tools/playtest/observer/new-engine/stream.mjs');
const { worldAt } = await from('tools/playtest/arena/new-engine/director.mjs');
const world = await startWorld({ template: process.env.TEMPLATE ?? 'worlds/templates/eden-2026.json', dir, port: Number(port) });
const { page, directory, gateway, world: name } = world;
writeFileSync(join(dir, 'world.json'), JSON.stringify({ page, directory, gateway, world: name }));
const view = await streamViewer({ world, pkg: process.env.V2_REPLICA_PKG });
await new Promise((r) => setTimeout(r, 3000));
const cid = (id) => String(id).replace(/\.(\d+)$/, '-$1');
const carsNow = () => [...view.nodes.values()].filter((n) => /(^|[:_])(car|small_car|open_car|cabriolet)(@|$|_)/.test(String(n.kind))).map((n) => ({ id: cid(n.id), name: n.name, kind: n.kind, xyz: worldAt(view.nodes, n.id) }));
writeFileSync(join(dir, 'cars.json'), JSON.stringify(carsNow(), (_, v) => (typeof v === 'bigint' ? String(v) : v)));
console.log('ready', page);
let stopping = false;
const stop = async () => { if (stopping) return; stopping = true; closeViewers(); await stopWorld(world); process.exit(0); };
process.on('SIGTERM', stop); process.on('SIGINT', stop);
setInterval(() => {
  const at = (id) => { const b = view.node(id); return b && { id, name: b.name, xyz: worldAt(view.nodes, b.id), rot: b.rot, slot: b.slot ?? null, parent: b.parent }; };
  appendFileSync(join(dir, 'pairs.jsonl'), JSON.stringify({ seen: Date.now(), bodies: view.bodies().map((b) => at(b.id)), cars: carsNow().filter((c) => /open_car/.test(c.kind)).map((c) => ({ id: c.id, xyz: c.xyz })) }, (_, v) => (typeof v === 'bigint' ? String(v) : v)) + '\n');
  if (existsSync(join(dir, 'stop'))) void stop();
}, 500);
