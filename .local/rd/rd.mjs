// rd.mjs <world> <out.json>: the reader's own requests and every request of the two kept sets, asked of one paired Soul: what comes first, how long, how many bytes.
import { execFileSync } from 'node:child_process'; import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'; import { tmpdir } from 'node:os'; import { dirname, join } from 'node:path'; import { fileURLToPath } from 'node:url';
import { SET, creatorSteps, questionsOf, start } from './run.mjs'; import { todays } from '../search/run.mjs';
const here = dirname(fileURLToPath(import.meta.url)), [name, out] = process.argv.slice(2), eng = { bin: process.env.V2_BIN, pkg: process.env.V2_REPLICA_PKG }, dir = mkdtempSync(join(tmpdir(), 'rd-')), log = (...a) => console.log(...a);
const mine = JSON.parse(readFileSync(join(here, 'mine.json'), 'utf8'))[name] ?? [], more = JSON.parse(readFileSync(join(here, '../search/queries.json'), 'utf8')).queries.filter((q) => q.world === name);
const rss = (home) => { try { return execFileSync('ps', ['-eo', 'rss,args'], { encoding: 'utf8' }).split('\n').filter((l) => l.includes('daemon.mjs') && l.includes(home)).map((l) => Math.round(Number(l.trim().split(' ')[0]) / 1024)); } catch { return null; } };
const size = (d) => (existsSync(d) ? readdirSync(d, { recursive: true }).reduce((n, f) => { const s = statSync(join(d, f)); return n + (s.isFile() ? s.size : 0); }, 0) : null);
const sub = join(dir, name); mkdirSync(sub, { recursive: true }); const { world, queries, moved } = await todays(name, SET.worlds[name], questionsOf(name), sub, eng, { script: creatorSteps(SET.worlds[name], sub), origins: `names:${name}` });
const w = await start(name, sub, eng, world); let code = 0;
try {
  log(name, 'rows', w.rows.size, 'moved', !!moved); const res = [], plain = (k) => String(k ?? '').replace(/@.*$/, '').replace(/^[^:]*:/, '');
  const before = rss(w.soulHome); const ask = async (set, id, q, judge) => { const words = q.split(/\s+/).join(' '), ms = []; let a; for (let k = 0; k < 4; k++) { const t = performance.now(); a = await w.ask({ op: 'find', words }); if (k || set === 'first') ms.push(performance.now() - t); } const f = a.found ?? []; res.push({ set, id, q, right: judge(f), n: f.length, first: f.slice(0, 3).map((x) => [x.id, x.name, plain(x.kind)]), ms: +ms.sort((x, y) => x - y)[1].toFixed(2), bytes: Buffer.byteLength(JSON.stringify(a)) }); };
  const t0 = performance.now(); await w.ask({ op: 'find', words: 'the first thing asked' }); const firstMs = Math.round(performance.now() - t0);
  for (const [id, q, re] of mine) await ask('mine', id, q, (f) => (re === null ? f.length === 0 : !!f[0] && new RegExp(re, 'i').test(`${plain(f[0].kind)} | ${f[0].name}`)));
  const by = (q) => (f) => { if (q.accept === 'none' || q.expect === 'none') return f.length === 0; const ok = new Set((Array.isArray(q.accept) ? q.accept : []).map((a) => a.id ?? a)), ks = new Set(q.acceptKinds ?? []); return !!f[0] && (ok.has(f[0].id) || ks.has(String(f[0].kind).replace(/@.*$/, ''))); };
  for (const q of queries) await ask('names', q.id, q.q, by(q)); for (const q of more) await ask('search', q.id, q.q ?? q.words, by(q));
  const m = res.map((r) => r.ms).sort((a, b) => a - b); const sum = Object.fromEntries(['mine', 'names', 'search'].map((s) => { const x = res.filter((r) => r.set === s); return [s, `${x.filter((r) => r.right).length}/${x.length}`]; }));
  log('SUM', name, JSON.stringify({ right: sum, ms_first: firstMs, ms_median: m[m.length >> 1], ms_p95: m[Math.floor(m.length * 0.95)], ms_max: m.at(-1), daemon_mb_before: before, daemon_mb_after: rss(w.soulHome), kinds_folder_bytes: size(join(w.soulHome, 'souls', w.soul, 'kinds')) ?? size(join(w.soulHome, 'kinds')) }));
  for (const r of res.filter((x) => x.set === 'mine')) log('MINE', r.id, r.right ? 'right' : 'WRONG', JSON.stringify(r.q), JSON.stringify(r.first.map((x) => x.slice(1).join(' | '))));
  writeFileSync(out, JSON.stringify({ name, res }));
} catch (e) { code = 1; log('ENDS', String(e.stack ?? e).slice(0, 1500)); } finally { await w.stop().catch(() => {}); } process.exit(code);
