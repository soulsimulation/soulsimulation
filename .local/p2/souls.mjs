// souls.mjs <world.json> <folder>: ten made-up Souls (scripts, no minds) live in a camp, and all they are told is written down.
import { readFileSync, writeFileSync, appendFileSync, existsSync, mkdirSync } from 'node:fs'; import { join } from 'node:path';
import { seat, PKG, sleep, short } from './lib.mjs';
const [wf, dir] = process.argv.slice(2), world = JSON.parse(readFileSync(wf, 'utf8')); mkdirSync(dir, { recursive: true });
const NAMES = ['Abel', 'Beth', 'Carl', 'Dora', 'Emil', 'Fern', 'Gail', 'Hugo', 'Iris', 'Jack'], seats = [], out = (o) => appendFileSync(join(dir, 'told.jsonl'), JSON.stringify({ at: Date.now(), ...o }) + '\n');
const cue = () => { try { return readFileSync(join(dir, 'cue'), 'utf8').trim(); } catch { return ''; } };
process.on('SIGTERM', async () => { for (const s of seats) await s.stop().catch(() => {}); process.exit(0); });
for (const name of NAMES) { const s = await seat.pairSeat({ world, dir: join(dir, 'seats'), label: name.toLowerCase(), name, pkg: PKG }); const a = await s.join(); console.log(name, 'is in', a.body, a.body ? '' : short(a.answer, 300)); seats.push(s); }
const home = NAMES.map((_, i) => [-60 + 9 * i, -70 + 4 * (i % 3)]);
await Promise.all(seats.map((s, i) => s.cli('act', `walk:${home[i]}`, '--wait')));
writeFileSync(join(dir, 'bodies.json'), JSON.stringify(seats.map((s, i) => ({ name: NAMES[i], body: s.info().body, soul: s.soul, does: i < 3 ? 'stands' : i < 8 ? 'walks' : 'goes out' })))); writeFileSync(join(dir, 'ready'), '1');
/** What it is told since it looked last, its own state, and every so often its look at the world. */
const hear = async (s, i, st) => { const e = await s.events(st.since); const list = e.events ?? []; for (const x of list) out({ who: NAMES[i], event: x }); if (e.next !== undefined || e.cursor !== undefined) st.since = e.next ?? e.cursor; else if (list.length) st.since = list.at(-1).n ?? list.at(-1).seq ?? list.at(-1).id ?? st.since; if (e.ok === false) out({ who: NAMES[i], events_refused: e });
  const q = await s.cli('status'); const was = st.status, now = { connected: q.connected, code: q.code ?? null, ok: q.ok }; if (JSON.stringify(was) !== JSON.stringify(now)) { out({ who: NAMES[i], status: now, all: was ? q : undefined }); st.status = now; } };
await Promise.all(seats.map(async (s, i) => { const st = {}; let k = 0, mode = ''; for (; cue() !== 'end'; k++) { try {
  await hear(s, i, st); if (k % 5 === 0) out({ who: NAMES[i], look: await s.cli('look') });
  const c = cue(); let to = null; if (i >= 3 && i < 8) to = [((i * 53 + k * 97) % 200) - 130, ((i * 31 + k * 61) % 140) - 115]; if (i >= 8) { if (c !== mode) { mode = c; to = c === 'out' ? [-700 - 20 * (i - 8), 60 + 20 * (i - 8)] : c === 'border' ? [-560 - 10 * (i - 8), 60 + 20 * (i - 8)] : home[i]; } else if (c === 'out') { const w = await s.cli('status'); out({ who: NAMES[i], out: w.at ?? null }); } }
  if (to) { const t = Date.now(), a = await s.cli('act', `walk:${to}`); out({ who: NAMES[i], act: `walk:${to}`, ok: a.ok, code: a.code, detail: a.detail, reason: a.reason, phase: a.phase, ms: Date.now() - t }); }
  if (k % 6 === i % 6) { const a = await s.cli('say', `It is a fine day, says ${NAMES[i]}, ${k}.`); out({ who: NAMES[i], act: 'say', ok: a.ok, code: a.code, detail: a.detail }); }
} catch (e) { out({ who: NAMES[i], threw: String(e).slice(0, 400) }); } await sleep(7000 + 400 * i); } }));
for (const s of seats) await s.stop().catch(() => {}); console.log('all out'); process.exit(0);
