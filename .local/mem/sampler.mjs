// sampler.mjs <cgroup folder> <run folder>: ten times a second what the newest start of the world holds; one line a second and phase.
import { appendFileSync, readFileSync, readdirSync } from 'node:fs'; import { join } from 'node:path';
const [cg, dir] = process.argv.slice(2), read = (f) => { try { return readFileSync(f, 'utf8'); } catch { return ''; } }, mb = (b) => Math.round(b / 1048576);
let cur = null, k = 0;
const flush = () => { if (cur) appendFileSync(join(dir, 'samples.jsonl'), JSON.stringify(cur) + '\n'); cur = null; };
setInterval(() => {
  const s = readdirSync(cg).filter((f) => /^s\d+$/.test(f)).map((f) => Number(f.slice(1))).sort((a, b) => b - a)[0]; if (!s) return;
  const d = join(cg, `s${s}`), st = Object.fromEntries(read(join(d, 'memory.stat')).split('\n').map((l) => l.split(' ')).map(([a, b]) => [a, Number(b)])); if (!(st.anon >= 0)) return;
  const phase = read(join(dir, 'phase')).trim() || 'start', sec = Math.floor(Date.now() / 1000), must = st.anon + (st.kernel ?? 0) + (st.shmem ?? 0);
  if (!cur || cur.sec !== sec || cur.phase !== phase || cur.start !== s) { flush(); cur = { sec, start: s, phase, anon: 0, must: 0, file: 0, total: 0 }; }
  cur.anon = Math.max(cur.anon, mb(st.anon)); cur.must = Math.max(cur.must, mb(must)); cur.file = Math.max(cur.file, mb(st.file)); cur.total = Math.max(cur.total, mb(Number(read(join(d, 'memory.current')))));
  if (k++ % 20 === 0) { try { const h = JSON.parse(read(join(dir, 'w/world/health.json'))); cur.use = mb(h.memory.in_use_bytes); cur.held = mb(h.memory.held_bytes); cur.tick = h.ticks.count; cur.over = h.over_budget; cur.max_ms = h.ticks.max_us / 1000; } catch {} const ev = /oom_kill (\d+)/.exec(read(join(d, 'memory.events'))); if (ev?.[1] > 0) cur.killed = Number(ev[1]); }
}, 100);
process.on('SIGTERM', () => { flush(); process.exit(0); });
