// node drive.mjs <copy folder> <world url> <label>: the test Soul stands and walks; the creator (the test person Ada)
// places a bench on it, across its next corner, and clear of it. Prints every answer.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
const [dir, world, label] = process.argv.slice(2);
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const raw = (...w) => { const r = spawnSync(join(dir, 'soul'), w, { encoding: 'utf8', timeout: 120_000 }); return `${r.stdout ?? ''}${r.stderr ? `\n[stderr] ${r.stderr}` : ''}`.trim(); };
const say = (what, text, most = 1500) => console.log(`[${label}] ${what}\n    ${String(text).slice(0, most)}`);
const run = (most, ...w) => { const t = raw(...w); say(`soul ${w.join(' ')}`, t, most); return t; };
const json = (t) => { for (const l of t.split('\n').reverse()) try { return JSON.parse(l); } catch { /* */ } return {}; };
run(600, 'act', 'life:join', '--wait');
run(1500, 'look');
const grant = `creator-${readFileSync(join(dir, 'creator'), 'utf8').trim()}`;
const asked = json(raw('god', 'pair', world, '--creator', grant));
say('god pair', JSON.stringify({ ...asked, code: asked.code ? 'given' : asked.code }), 500);
const yes = await fetch(new URL('/v1/pair/approve', world), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: 'Ada' }) });
say('approve', yes.status);
run(500, 'god', 'start');
for (let i = 0; i < 120 && !json(raw('god', 'status')).connected; i++) await sleep(500);
run(600, 'god', 'status');
const described = run(1200, 'god', 'describe');
run(1500, 'god', 'find', 'bench');
run(1500, 'god', 'map');
const ground = (() => {
  let found; const walk = (o) => { if (!o || typeof o !== 'object') return; if (typeof o.kind === 'string' && /(^|:)ground(@|$)/.test(o.kind) && o.id) found ??= o.id; Object.values(o).forEach(walk); };
  walk(json(described));
  return found ?? /([0-9a-f]{32}-\d+)[^{}]{0,120}eden:ground/.exec(described)?.[1] ?? /eden:ground[^{}]{0,200}?([0-9a-f]{32}-\d+)/.exec(described)?.[1];
})();
say('the open ground', ground);
const place = (what, x, z) => { const t0 = Date.now(), t = raw('god', 'place', 'eden:bench', '--in', ground, '--at', `${x},${z}`); say(`${what}: god place eden:bench --in <ground> --at ${x},${z}   (${Date.now() - t0} ms)`, t, 1200); return json(t); };
const undo = () => run(200, 'god', 'undo');
// 1. A Soul that stands still.
run(700, 'act', 'walk:-6,-4', '--wait');
place('STANDING STILL', -6, -4).ok && undo();
// 2. The same Soul on its way, 28 m over open lawn: across the corner it walks to next.
for (const [gx, gz] of [[-34, -6], [-6, -4], [-34, -10]]) {
  run(700, 'act', `walk:${gx},${gz}`);
  await sleep(2500);
  run(900, 'status');
  const r = place('NEXT CORNER (its goal)', gx, gz);
  run(900, 'status');
  if (r.ok) undo();
  place('CLEAR of its way', (gx - 6) / 2, 8).ok && undo();
  run(700, 'act', `walk:${gx},${gz}`, '--wait');
}
