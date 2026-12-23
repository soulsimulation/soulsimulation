// What an away Soul keeps of a burst of words said to it (#9515): one world on Eden's template with 20 scripted Souls, a
// Soul whose client has quit, four others beside it who each call it by name, all at once. The words the world took
// (each speaker's receipt, with the log's own sequence) against the words the gateway kept.
//   node away-words.mjs --out d --bin d --pkg d --src <a soul checkout's src> [--rounds 4] [--lines 8]
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, openSync, readFileSync, readdirSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
const a = Object.fromEntries(process.argv.slice(2).join(' ').split('--').filter(Boolean).map((x) => { const [k, ...v] = x.trim().split(' '); return [k, v.join(' ')]; }));
const out = resolve(a.out), bin = resolve(a.bin), pkg = resolve(a.pkg), R = process.cwd(), rounds = Number(a.rounds ?? 4), lines = Number(a.lines ?? 8);
mkdirSync(join(out, 'home'), { recursive: true });
Object.assign(process.env, { SOUL_CLIENT_SRC: resolve(a.src), HOME: join(out, 'home'), V2_BIN: bin, SOULS_HOME: join(out, 'souls'), BRAIN_MODE: 'fake', SOULS_REPLICA_PKG: pkg });
const { startWorld, stopWorld } = await import(join(R, 'tools/playtest/arena/new-engine/world.mjs'));
const { pairSeat } = await import(join(R, 'tools/playtest/arena/new-engine/seat.mjs'));
const say = (s) => console.log(new Date().toISOString().slice(11, 19), s);
const world = await startWorld({ template: 'worlds/templates/eden-2026.json', dir: join(out, 'world'), env: { V2_BIN: bin } });
let driver = null, failed = false;
const files = (d) => (existsSync(d) ? readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(d, e.name)) : [join(d, e.name)])) : []);
const letGo = () => files(join(out, 'world')).filter((f) => /gatewayd.*log|run\.log$/.test(f)).map((f) => (readFileSync(f, 'utf8').match(/kept-words capture's view queue was full/g) ?? []).length).reduce((x, y) => x + y, 0);
// Whether the gateway holds this Soul's inbox to be complete: said in its file, and no gap since (a gap is not written at once).
const gaps = (call) => { const mine = files(join(out, 'world')).filter((f) => /inbox/.test(f) && f.endsWith('.json') && readFileSync(f, 'utf8').includes(call)).map((f) => f.split('/').at(-1)); return files(join(out, 'world')).filter((f) => /gatewayd.*log|run\.log$/.test(f)).flatMap((f) => readFileSync(f, 'utf8').split('\n')).filter((l) => l.includes('trial gap') && mine.some((m) => l.includes(m))).length; };
const kept = (call) => { const at = new Map(); for (const f of files(join(out, 'world')).filter((f) => /inbox/.test(f) && f.endsWith('.json'))) { let j; try { j = JSON.parse(readFileSync(f, 'utf8')); } catch { continue; } for (const i of j.items ?? []) if (i.words?.startsWith(call)) at.set(i.words, j.complete ?? j.coverage?.complete); } return at; };
try {
  say(`world up ${world.bootMs} ms`);
  const speakers = []; for (const n of ['one', 'two', 'three', 'four']) { const s = await pairSeat({ world, dir: join(out, 'seats'), label: `speaker-${n}`, pkg }); await s.join(); speakers.push(s); }
  execFileSync(process.execPath, [join(R, 'v2/tools/ops/test-soul'), 'pair', world.world, '20', '--directory', world.directory, '--out', join(out, 'souls.tokens')], { stdio: 'ignore', timeout: 300_000 });
  const d = join(out, 'd'); mkdirSync(d, { recursive: true });
  execFileSync(process.execPath, [join(R, 'v2/tools/driver/loads.mjs'), 'mix-20-uneven-gene42', '--agents', '20', '--seconds', '1800', '--seed', '1', '--out', join(d, 'schedule.txt')], { stdio: 'ignore' });
  const fd = openSync(join(d, 'driver.out'), 'a');
  driver = spawn(join(bin, 'driver'), ['--schedule', join(d, 'schedule.txt'), '--dir', d, '--tokens', join(out, 'souls.tokens'), '--remote', world.gateway, '--speech', '--reconnect'], { stdio: ['ignore', fd, fd] });
  await sleep(60_000); say(`20 scripted Souls; captures let go so far: ${letGo()}`);
  const all = { said: 0, kept: 0 };
  for (let r = 0; r < rounds; r++) {
    const name = ['Nightjar', 'Osprey', 'Linnet', 'Wagtail', 'Redstart', 'Dunnock'][r % 6];
    const away = await pairSeat({ world, dir: join(out, 'seats'), label: `away-${r}`, name, pkg }), { body } = await away.join();
    await sleep(3000);
    const near = await Promise.all(speakers.map((s) => s.cli('act', `walk:${body}`, '--wait')));
    if (!r) say(`walks: ${JSON.stringify(near).slice(0, 500)}`);
    await sleep(15_000); await away.stop(); await sleep(5000);
    const before = letGo(), t = Date.now();
    const answers = (await Promise.all(speakers.map((s, i) => Promise.all(Array.from({ length: lines }, async (_, k) => { const words = `${name}, line ${i}-${k}.`; return { words, a: await s.cli('shout', words, '--to', name) }; }))))).flat();
    const took = answers.filter(({ a: x }) => x.ok && x.sequence != null && x.to?.heard === true);
    if (!r) for (const x of [answers[0], answers.find(({ a: y }) => !y.ok)].filter(Boolean)) say(`an answer: ${JSON.stringify(x).slice(0, 700)}`);
    await sleep(75_000);   // past the time the world has to send again what was missed
    const have = kept(name), missing = took.filter(({ words }) => !have.has(words));
    if (missing.length) {
      const mine = files(join(out, 'world')).filter((f) => /inbox/.test(f) && f.endsWith('.json') && readFileSync(f, 'utf8').includes(`${name}, line`)).map((f) => f.split('/').at(-1));
      const lines = files(join(out, 'world')).filter((f) => /gatewayd.*log$/.test(f)).flatMap((f) => readFileSync(f, 'utf8').split('\n')).filter((l) => /^(trace|trial gap)/.test(l) && mine.some((m) => l.includes(m)));
      console.log(`TRACE of ${name}, the burst from ${t}:\n${lines.map((l) => l.replace(/\S*inbox\/\S+\.json/, '')).slice(-260).join('\n')}`);
      const world = files(join(out, 'world')).filter((f) => /worldd.*log$/.test(f)).flatMap((f) => readFileSync(f, 'utf8').split('\n')).filter((l) => l.startsWith('trace world'));
      console.log(`WORLD of ${name}:\n${world.slice(-400).join('\n')}`);
    }
    if (missing.length) {
      let left = missing, waited = 0;
      while (left.length && waited < 150) { await sleep(10_000); waited += 10; const now = kept(name); left = left.filter(({ words }) => !now.has(words)); }
      say(`${name}: of the ${missing.length} not kept at 75 s, ${missing.length - left.length} came within ${waited} s more, ${left.length} never`);
      const g = files(join(out, 'world')).filter((f) => /gatewayd.*log$/.test(f)).flatMap((f) => readFileSync(f, 'utf8').split('\n')).filter((l) => /^trace/.test(l) && l.includes(`${name}, line`)).length;
      say(`${name}: words that reached the gateway's capture, with those sent again: ${g}`);
    }
    all.said += took.length; all.kept += took.length - missing.length;
    say(`${name}: ${answers.length} asked in ${Date.now() - t - 75_000} ms, ${took.length} heard by it, as the world answered (sequences ${Math.min(...took.map((x) => x.a.sequence))} to ${Math.max(...took.map((x) => x.a.sequence))}), ${have.size} kept, ${missing.length} lost, inbox complete ${[...new Set(have.values())]}, gaps noted for it ${gaps(`${name}, line`)}, captures let go in the burst ${letGo() - before}${missing.length ? `; lost: ${missing.map((x) => `${x.words}@${x.a.sequence}`).join(' ')}` : ''}`);
  }
  say(`words written with a time in a second already past: ${files(join(out, 'world')).filter((f) => /\.log$/.test(f)).map((f) => (readFileSync(f, 'utf8').match(/trial late word/g) ?? []).length).reduce((x, y) => x + y, 0)}`);
  say(`in all: ${all.said} said, ${all.kept} kept, ${all.said - all.kept} lost; captures let go: ${letGo()}`);
  say(`files: ${files(join(out, 'world')).filter((f) => /inbox/.test(f)).map((f) => f.replace(out, '')).slice(0, 8)}`);
} catch (e) { failed = true; say(`failed ${e.stack}`); } finally { try { driver?.kill('SIGTERM'); } catch { /* gone */ } await stopWorld(world); process.exit(failed ? 1 : 0); }
