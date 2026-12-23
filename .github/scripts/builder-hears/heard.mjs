// TRIAL, never merged: what each builder's agent is told, second by second, during one joined build.
// Four fake minds build the bay as site.mjs `rehearse` has them do; beside that each Soul is listened to in another way:
// Ada `stream --all`, Bo `stream` (as an agent runs it), Cy `wait` again and again, Di `next` again and again, and
// Ada also `look`, Bo also `status`, every five seconds. Each line is printed with its second.
import { execFile, spawn } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { rehearse, simulatedHarness } from '../../../tools/playtest/rack-bay/site.mjs';
import { setupParts } from '../../../tools/playtest/rack-bay/build-setup.mjs';

const plan = 'mars:deck_single', dir = join(process.cwd(), '.local', 'heard'), t0 = Date.now(), rows = [];
mkdirSync(dir, { recursive: true, mode: 0o700 });
let zero = t0, over = false;
const children = [], loops = [];
const put = (who, how, text) => { const l = String(text).trim(); if (l) rows.push({ at: Date.now(), who, how, bytes: Buffer.byteLength(l), text: l }); };
const envOf = (folder) => ({ PATH: process.env.PATH, HOME: folder, SOULS_HOME: join(folder, '.souls'), BRAIN_MODE: 'fake' });
const once = (seat, words, timeout = 70_000) => new Promise((ok) => execFile(process.execPath, [seat.file, ...words],
  { cwd: seat.folder, env: envOf(seat.folder), timeout, maxBuffer: 8e6 }, (_, out) => ok(String(out ?? ''))));
function stream(who, seat, words) {
  const c = spawn(process.execPath, [seat.file, ...words], { cwd: seat.folder, env: envOf(seat.folder), stdio: ['ignore', 'pipe', 'ignore'] });
  let left = '';
  c.stdout.on('data', (d) => { const parts = (left + d).split('\n'); left = parts.pop(); for (const p of parts) put(who, words.join(' '), p); });
  children.push(c);
}
const again = (who, seat, words, every) => loops.push((async () => {
  while (!over) { put(who, words.join(' '), await once(seat, words)); await new Promise((ok) => setTimeout(ok, every)); }
})());

const harness = await simulatedHarness(dir), seats = {};
const report = await rehearse({ plan, list: setupParts(plan), dir, harness: {
  async start() {
    const s = await harness.start();
    return { ...s, async addSeat(label) { const seat = await s.addSeat(label); seats[label] = seat; return seat; } };
  },
  close: async () => {
    over = true;
    for (const c of children) c.kill('SIGTERM');
    await Promise.race([Promise.all(loops), new Promise((ok) => setTimeout(ok, 35_000))]);
    try { records(); } catch (e) { console.log(`records: ${e.message}`); }
    return harness.close();
  },
}, onReady: async () => {
  zero = Date.now();
  stream('Ada', seats.Ada, ['stream', '--all']); again('Ada', seats.Ada, ['look'], 5000);
  stream('Bo', seats.Bo, ['stream']); again('Bo', seats.Bo, ['status'], 5000);
  again('Cy', seats.Cy, ['wait', '30'], 200);
  again('Di', seats.Di, ['next', '--within', '30s'], 200);
}, onBuilt: async () => { put('all', 'mark', '=== every part and joint is in; the leaves come next'); await new Promise((ok) => setTimeout(ok, 20_000)); },
onLeft: async () => { put('all', 'mark', '=== all have left'); await new Promise((ok) => setTimeout(ok, 10_000)); },
onError: (e) => console.log(String(e.stack ?? e).slice(0, 800)) });

function records() {
  for (const who of ['Ada', 'Bo', 'Cy', 'Di']) {
    const souls = join(seats[who].folder, '.souls', 'souls');
    for (const id of readdirSync(souls)) for (const f of ['daemon.log', 'trace.jsonl']) {
      const file = join(souls, id, 'runtime', f);
      if (!existsSync(file)) { console.log(`${who} ${f}: none in ${readdirSync(join(souls, id)).join(' ')}`); continue; }
      const lines = readFileSync(file, 'utf8').split('\n').filter(Boolean);
      console.log(`##[group]${who} ${f}: ${lines.length} lines`);
      if (f === 'daemon.log') for (const l of lines.slice(-90)) console.log(l.slice(0, 260));
      else { // what each command cost its reader
        const by = {};
        for (const l of lines) { let r; try { r = JSON.parse(l); } catch { continue; } if (r.k !== 'cmd') continue; const o = (by[r.op] ??= { n: 0, bytes: 0 }); o.n++; o.bytes += r.bytes ?? 0; }
        console.log(JSON.stringify(by));
        for (const l of lines.filter((x) => !x.includes('"k":"cmd"')).slice(-60)) console.log(l.slice(0, 260));
      }
      console.log('##[endgroup]');
    }
  }
}

console.log(`report ${JSON.stringify(report)}`);
const sec = (at) => ((at - zero) / 1000).toFixed(1).padStart(6);
const said = (how) => rows.filter((r) => r.how === how || (how === 'mark' && r.how === 'mark'));
for (const [who, how] of [['Ada', 'stream --all'], ['Bo', 'stream'], ['Cy', 'wait 30'], ['Di', 'next --within 30s']]) {
  const mine = rows.filter((r) => (r.who === who && r.how === how) || r.how === 'mark');
  console.log(`##[group]${who}: ${how}: ${mine.length} lines, ${mine.reduce((n, r) => n + r.bytes, 0)} bytes`);
  let last = 0;
  for (const r of mine) { const s = (r.at - zero) / 1000; if (s - last > 20) console.log(`       ... ${Math.round(s - last)} s with nothing ...`); last = s; console.log(`${sec(r.at)} ${r.text.slice(0, 1500)}`); }
  console.log('##[endgroup]');
}
for (const [who, how] of [['Ada', 'look'], ['Bo', 'status']]) {
  const mine = said(how).filter((r) => r.who === who);
  console.log(`##[group]${who}: ${how}: ${mine.length} answers, ${mine.reduce((n, r) => n + r.bytes, 0)} bytes; only what changed is printed`);
  let before = {};
  for (const r of mine) {
    let o; try { o = JSON.parse(r.text); } catch { console.log(`${sec(r.at)} ${r.text.slice(0, 400)}`); continue; }
    const news = Object.entries(o).filter(([k, v]) => !['clientNowUtc', 'age', 'busy', 'at', 'clock', 'here'].includes(k) && JSON.stringify(v) !== JSON.stringify(before[k]));
    before = o;
    console.log(`${sec(r.at)} (${r.bytes} B) ${news.map(([k, v]) => `${k}: ${JSON.stringify(v).slice(0, 700)}`).join(' | ')}`);
  }
  if (mine.length) console.log(`one whole answer: ${mine[Math.floor(mine.length / 2)].text.slice(0, 6000)}`);
  console.log('##[endgroup]');
}
process.exit(report.ok ? 0 : 1);
