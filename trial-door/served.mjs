// #11528, trial, never merged: a served world in which one Soul lies down before a house's front door and really falls asleep there
// (its agent silent, the wind-down's clocks short), and another walks out, in and out again past it.
//   node trial-door/served.mjs <checkout> <label>
import { spawn, spawnSync } from 'node:child_process';
import { appendFileSync, copyFileSync, chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const [root, label] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms)), dir = `/tmp/w/${label}`;
const say = (s) => { console.log(s); if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${s}\n\n`); };
mkdirSync('/tmp/w', { recursive: true });
// the clocks: awake a while, 40 s; then a zombie, 20 s; every walk of its own short; asleep after 100 s at the latest
const sh = join(root, 'v2/tools/dev/run.sh'), src = readFileSync(sh, 'utf8'), served = 'SERVE=("$BIN/worldd" serve';
if (src.split(served).length !== 2) throw Error('run.sh has no such line'); writeFileSync(sh, src.replace(served, `SERVE=(env WORLDD_WIND_DOWN=${process.env.CLOCKS ?? '40,20,4,8,100'} "$BIN/worldd" serve`));
const t0 = Date.now(), run = spawn('bash', ['v2/tools/dev/run.sh', '--copy', 'pond-village', '--dir', dir, '--port', '7400'], { cwd: root, detached: true, stdio: ['ignore', 'pipe', 'pipe'] }); let out = '';
for (const s of [run.stdout, run.stderr]) s.on('data', (d) => { out += d; process.stdout.write(d); });
while (!/^end /m.test(out)) { if (run.exitCode !== null || Date.now() - t0 > 2_400_000) throw Error(`run.sh: ${out.slice(-1500)}`); await sleep(300); }
const world = /^world (\S+)/m.exec(out)[1], last = (r) => { for (const l of (r.stdout ?? '').trim().split('\n').reverse()) try { return JSON.parse(l); } catch { /* not its answer */ } return { said: `${r.stdout}${r.stderr}`.slice(-300) }; };
const cli = (who, ...w) => last(spawnSync(join(dir, who), w, { encoding: 'utf8', timeout: 150_000 }));
// the second Soul: the first one's command with a home of its own, approved by the copy's own test sign-in
mkdirSync(join(dir, 'home2')); copyFileSync(join(dir, 'home/soul.mjs'), join(dir, 'home2/soul.mjs'));
writeFileSync(join(dir, 'soul2'), readFileSync(join(dir, 'soul'), 'utf8').replaceAll(join(dir, 'home'), join(dir, 'home2')).replaceAll(join(dir, 'soul') + "'", join(dir, 'soul2') + "'")); chmodSync(join(dir, 'soul2'), 0o700);
const asked = cli('soul2', 'pair', world, '--name', 'Ash'); if (!asked.code) throw Error(`no code: ${JSON.stringify(asked)}`);
const yes = await fetch('http://127.0.0.1:7401/v1/pair/approve', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked.code, confirm: true, test_person: readFileSync(join(dir, 'creator-name'), 'utf8').trim() }) }); if (!yes.ok) throw Error(`approval ${yes.status}`);
cli('soul2', 'start');
const short = (a) => JSON.stringify({ ok: a.ok, phase: a.phase, code: a.code, detail: a.detail ?? a.message ?? a.said }).slice(0, 420);
const step = (who, ...w) => { const t = Date.now(), a = cli(who, ...w); say(`- ${who === 'soul' ? 'Wren' : 'Ash'} \`${w.join(' ')}\`: ${((Date.now() - t) / 1000).toFixed(1)} s, ${short(a)}`); return a; };
const bodies = () => { const d = cli('god', 'describe'); return (d.nodes ?? []).filter((n) => /humanoid|body/.test(n.kind ?? '')).map((n) => ({ id: n.id, title: n.title ?? n.name, at: n.at, facing: n.facing, ...Object.fromEntries(Object.entries(n).filter(([k]) => /state|fields|posture|word|asleep/.test(k))) })); };
say(`## ${label}: ${/^engine .*/m.exec(out)?.[0] ?? /^copy .*/m.exec(out)?.[0]}`);
step('soul', 'act', 'life:join', '--wait'); step('soul2', 'act', 'life:join', '--wait');
const door = [35.175, 17.89]; // the front door of eden-house-1, 1.2 m wide; it opens to +z
step('soul2', 'act', `walk:${door[0]},15.8`, '--wait');
const off = Number(process.env.OFF ?? .35), z = Number(process.env.OUT ?? .75);
step('soul', 'act', `walk:${door[0] + off},${door[1] + z}`, '--wait'); step('soul', 'act', 'lie_down', '--wait'); const silent = Date.now();
const seen = () => JSON.stringify(cli('soul2', 'look')).match(/[^"{}]{0,60}asleep[^"{}]{0,60}/i)?.[0];
let word; while (!(word = seen()) && Date.now() - silent < 180_000) await sleep(5000);
say(`- after ${((Date.now() - silent) / 1000).toFixed(0)} s without a word from Wren's agent, Ash sees: ${word ? `"${word}"` : 'nobody asleep'}`);
say('- the bodies: `' + JSON.stringify(bodies()).slice(0, 900) + '`');
for (const to of [[door[0], 22], [door[0], 15.8], [door[0], 22]]) step('soul2', 'act', `walk:${to[0]},${to[1]}`, '--wait');
say('- the bodies after it: `' + JSON.stringify(bodies()).slice(0, 900) + `\`; Ash still sees: ${seen() ? 'somebody asleep' : 'nobody asleep'}`);
for (const f of ['worldd', 'world']) if (existsSync(join(dir, `logs/${f}.log`))) console.log(readFileSync(join(dir, `logs/${f}.log`), 'utf8').split('\n').filter((l) => /panic|error|asleep|unstick/i.test(l)).slice(-15).join('\n'));
process.kill(-run.pid, 'SIGINT'); await new Promise((ok) => run.on('close', ok)); process.exit(0);
