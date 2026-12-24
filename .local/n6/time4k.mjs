// time4k.mjs <name> <facts>: how long one edit of a way across the whole 4 km ground holds the world's clock, and its check.
import { join, resolve } from 'node:path';
import { startWorld, stopWorld, creatorOf, health, short, env, sleep, stopCreators } from './lib.mjs';
import { exported } from '../../tools/worlds/extend/extend.mjs';
const [name, facts] = process.argv.slice(2), dir = join(import.meta.dirname, 'w', name), t0 = Date.now(), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
let world; try {
  world = await startWorld({ facts: resolve(facts), dir, env, readyMs: 900_000 }); say('ready');
  const c = await creatorOf(world, join(dir, 'seats')), call = (r) => c.call(r, 600_000), first = await exported(call), ground = first.nodes.find((n) => n.fields[25]);
  say(first.nodes.length, 'nodes', ground.fields[25].length, 'tiles');
  const settle = async () => { const w = health(world).written; while (health(world).written < w + 2) await sleep(100); }, sum = () => { const h = health(world).parts.commit; return h.count * h.mean_us; };
  const timed = async (what, f) => { await settle(); const a = sum(), n = Date.now(), over = health(world).over_budget, r = await f(), ms = Date.now() - n; await settle(); const h = health(world); say('TIMED', JSON.stringify({ what, ok: r.ok, code: r.code, commit_ms: Math.round((sum() - a) / 100) / 10, answer_ms: ms, check: h.edit_check, over: h.over_budget - over, detail: r.ok ? undefined : String(r.detail).slice(0, 200) }).slice(0, 700)); return r; };
  const wide = (o) => { const xs = o.map((p) => Number(p[0])), zs = o.map((p) => Number(p[1])); return Math.max(Math.max(...xs) - Math.min(...xs), Math.max(...zs) - Math.min(...zs)); };
  const ways = first.nodes.filter((n) => n.parent === ground.id && n.fields[16] && n.fields[17] !== undefined).sort((a, b) => wide(b.fields[16]) - wide(a.fields[16])).slice(0, 3);
  for (const w of ways) { const what = `${w.kind.split('@')[0]} ${Math.round(wide(w.fields[16]) / 1000)} m across, ${first.nodes.filter((n) => n.parent === w.id).length} floors`, was = Number(w.fields[17]);
    for (const [k, v] of [['its width', was + 100], ['its width again', was + 200], ['its width put back', was]]) await timed(`${what}: ${k}`, () => call({ op: 'edit', ops: [{ op: 'set', node: w.id, field: 17, value: v }] })); }
  const path = JSON.stringify([[-1980, -1980], [-700, -650], [650, 700], [1980, 1980]]);
  const made = await timed('a footpath from corner to corner: placed', () => c.god('place', 'eden:footpath', '--path', path, '--width', '8')); say('made', short(made, 300));
  const mine = (await exported(call)).nodes.find((n) => n.parent === ground.id && !first.nodes.some((b) => b.id === n.id));
  if (mine) { await timed('the footpath: its width', () => call({ op: 'edit', ops: [{ op: 'set', node: mine.id, field: 17, value: 8100 }] })); await timed('the footpath: taken away', () => call({ op: 'edit', ops: [{ op: 'remove', node: mine.id }] })); }
  await timed('a chair in the camp', () => call({ op: 'edit', ops: [{ op: 'place', name: 1, kind: 'eden:chair', in: ground.id, at: [-60000, 0, -75000], on_ground: true }] }));
} catch (e) { say('ENDS', String(e.stack ?? e).slice(0, 1500)); process.exitCode = 1; } finally { await stopCreators(); if (world) await stopWorld(world); say('stopped'); process.exit(process.exitCode ?? 0); }
