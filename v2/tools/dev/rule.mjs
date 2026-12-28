#!/usr/bin/env node
// `<folder>/rule`, beside `soul` and `god` in the folder of a local world that stays (`run.sh --copy … --dir <folder>`):
// switches a rule of one's own, an add-on (docs/development.md, "A weather rule of its own"), on and off with one command.
//
//   <folder>/rule on <name>             the add-on `v2/addons/<name>` of the checkout the world was started from
//   <folder>/rule on <folder>           one that lies elsewhere: rule.rs, its module and its own test
//   <folder>/rule on <file.wasm>        a module alone, as a friend passes it on
//   <folder>/rule off [weather]         the world's own again: every rule, or the one for that question
//   <folder>/rule                       how it stands: used since when, or skipped since when and why
//
// `on` runs the engine's own checks first (`worldd addon --check`) and changes nothing when one does not hold. Then it
// sets the rule, has run.sh start the world again (SIGUSR1), waits until the world itself says that it goes by the rule,
// and says in one line what the rule does now and when it next does something else. That comes from the module, asked for
// the days ahead by the world's clock; an answer that hangs on the world's own chance is not guessed at.
//
// Only a world on this computer has the command: it reads and writes the world's folder and signals its run.sh. The rule
// runs in the world's interpreter, as before; here it is asked in a process of its own, without imports, for 5 s at most.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, realpathSync, statSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../tools/lib/is-main.mjs';
import { canTell, holder } from './copy.mjs';
import { asWord, noted } from './stays.mjs';

/** What a rule may be asked, by the word `worldd addon` and `health.json` have for it: the file that is its own test, what
 *  it does, what the world has without one, and what is said of the days ahead. */
const QUESTIONS = {
  weather: { test: 'days.json', does: 'makes the weather', own: 'the world\'s own weather', next: ahead },
};
/** The other questions an add-on can answer, by the file that is its own test: for an engine that takes them. */
const LATER = { 'paces.json': ['pace', 'how fast a Soul goes'], 'acts.json': ['act', 'what a Soul may do'] };
const KINDS = ['clear', 'cloudy', 'rain', 'wind', 'fog', 'storm'];
const DAYS = 400, DAY = 86_400_000, SLOTS = 12;
const ADDONS = join(import.meta.dirname, '../../addons');

const json = (f) => { try { return JSON.parse(readFileSync(f, 'utf8')); } catch { return null; } };
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const refuse = (why) => { throw new Error(why); };

// ---- what the rule will do, asked of its module

/** Asks the weather rule in `file` for `days` days from day number `from`, in worlds of three seeds: a list of days for
 *  each, a day twelve kinds, or null for one it leaves to the world. Runs in a process of its own (below). */
function askDays(file, from, days) {
  const module = new WebAssembly.Module(readFileSync(file));
  return [1n, 2n, 987_654_321n].map((seed) => {
    const { exports: x } = new WebAssembly.Instance(module, {}), at = (e) => Number(x[e].value);
    return Array.from({ length: days }, (_, i) => {
      const n = from + i, d = new Date(n * DAY), words = [6, n, d.getUTCDay() || 7, d.getUTCFullYear(), d.getUTCMonth() + 1, d.getUTCDate()].map(BigInt);
      const put = new DataView(x.memory.buffer);
      [...words, seed].forEach((w, k) => put.setBigInt64(at('input') + 8 * k, w, true));
      if (x.run(8 * 7) === 0n) return null;
      const got = new DataView(x.memory.buffer);
      return Array.from({ length: SLOTS }, (_, k) => Number(got.getBigInt64(at('output') + 8 + 8 * k, true)));
    });
  });
}

/** The local day number and the minutes since midnight of `ms` in the time zone `zone`. */
export function local(ms, zone) {
  const part = Object.fromEntries(new Intl.DateTimeFormat('en-GB', { timeZone: zone, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric' })
    .formatToParts(ms).map((p) => [p.type, Number(p.value)]));
  return { day: Date.UTC(part.year, part.month - 1, part.day) / DAY, minute: part.hour * 60 + part.minute };
}
/** Slot `slot` (two hours each, counted from midnight of the day number `today`) in words. */
function when(slot, today, end = false) {
  // the end of a day is 24:00 of that day, not 0:00 of the next
  const day = today + Math.floor((slot - (end ? 1 : 0)) / SLOTS), hour = `${String((slot - (day - today) * SLOTS) * 2).padStart(2, '0')}:00`;
  const date = new Intl.DateTimeFormat('en-GB', { timeZone: 'UTC', weekday: 'long', day: 'numeric', month: 'long', ...(day - today > 300 && { year: 'numeric' }) }).format(day * DAY);
  return { day, hour, said: `${['today', 'tomorrow'][day - today] ?? date} ${hour}` };
}
/** What a weather rule does now and next, from its days `rows` (the first is today) and the local time now. */
export function ahead(rows, { day, minute }, zone) {
  const slots = rows.flatMap((row) => row ?? Array(SLOTS).fill(null)), now = Math.floor(minute / 120), runs = [];
  for (let i = now; i < slots.length; i++) if (runs.at(-1)?.kind === slots[i]) runs.at(-1).to = i + 1; else runs.push({ kind: slots[i], from: i, to: i + 1 });
  const word = (kind) => (kind === null ? QUESTIONS.weather.own : KINDS[kind] ?? `kind ${kind}`), [first] = runs;
  const next = runs.slice(1).find((r) => r.kind !== null) ?? runs[1];
  if (!next) return first.kind === null ? `it leaves each of the next ${rows.length} days to ${word(null)}, so nothing of it will be seen` : `${word(first.kind)} now, and nothing else for the next ${rows.length} days`;
  const from = when(next.from, day), to = when(next.to, day, true);
  const until = next.to === slots.length ? '' : ` to ${to.day === from.day ? to.hour : to.said}`;
  return `now ${word(first.kind)}; next ${word(next.kind)}, ${from.said}${until}, by the world's clock (${zone}); a creator's weather goes before it while it lasts`;
}
/** What the module in `file` will do in the world in `dir`, in words; what cannot be known is said so. */
function foretell(dir, question, file) {
  const zone = json(join(dir, 'world/world.json'))?.time_zone ?? 'America/New_York', here = local(Date.now(), zone);
  const r = spawnSync(process.execPath, ['--max-old-space-size=256', fileURLToPath(import.meta.url), '--ask', file, String(here.day), String(DAYS)], { encoding: 'utf8', timeout: 5000, killSignal: 'SIGKILL', maxBuffer: 1 << 24, env: {} });
  let seeds = null;
  try { seeds = JSON.parse(r.stdout); } catch { /* it ended without an answer */ }
  if (!seeds) return 'when it next does something cannot be said: asked for the days ahead, it gave no answer';
  if (seeds.some((s) => JSON.stringify(s) !== JSON.stringify(seeds[0]))) return 'when it next does something cannot be said: its answers hang on the world\'s own chance';
  return QUESTIONS[question].next(seeds[0], here, zone);
}

// ---- the world and its engine

/** The world in `dir` and its engine's program: {dir, worldd}. */
function world(dir) {
  dir = realpathSync(resolve(dir));
  const it = noted(dir), bin = it?.engine?.bin;
  if (!it?.born) refuse(`${dir} is no world that stays: start one with v2/tools/dev/run.sh --copy pond-village --dir <a new folder>`);
  if (!bin || !existsSync(join(bin, 'worldd'))) refuse(`the programs this world ran with are gone${bin ? ` from ${bin}` : ''}: start it again (v2/tools/dev/run.sh --dir ${asWord(dir)}), then this`);
  return { dir, worldd: join(bin, 'worldd') };
}
/** And who runs it, for what changes it: `run` is null while it is stopped. */
function change(dir, startedBy) {
  const w = world(dir);
  canTell();
  const by = holder(w.dir), run = by?.alive ? by.pid : null;
  // The signal ends a run.sh that is still starting. One that is through has written this command, with its own id in it.
  if (run && run !== Number(startedBy)) refuse('this world is still starting: wait for its line `end`, then again');
  return { ...w, run };
}
function addon(w, ...words) {
  const r = spawnSync(w.worldd, ['addon', ...words], { encoding: 'utf8', timeout: 120_000 });
  return { ok: r.status === 0, said: (r.status === 0 ? r.stdout : r.stderr || String(r.error ?? 'worldd gave no answer')).trim().replace(/^worldd addon: /, '') };
}
const inWorld = (w, ...words) => addon(w, '--dir', join(w.dir, 'world'), ...words);
/** What the running world said last of the rule it goes by for `question`: undefined for none, and for one a copy left off. */
const told = (w, question) => { const now = json(join(w.dir, 'world/health.json'))?.addons?.[question]; return now?.left_off ? undefined : now; };
const wished = (w, question) => json(join(w.dir, 'world/world.json'))?.addons?.[question];
const command = (w) => asWord(join(w.dir, 'rule')), start = (w) => `v2/tools/dev/run.sh --dir ${asWord(w.dir)}`;

/** Has run.sh start the world again and waits until `there` holds for what the new start says. */
async function again(w, there) {
  const log = join(w.dir, 'logs/worldd.log'), lines = (text) => { try { return readFileSync(log, 'utf8').split('\n').filter((l) => l.includes(text)).length; } catch { return 0; } };
  const STOPPED = 'run.sh: worldd stopped for a restart at ', UP = `listening ${join(w.dir, 'w.sock')}`, stopped = lines(STOPPED), up = lines(UP);
  try { process.kill(w.run, 'SIGUSR1'); } catch (e) { refuse(`it is set, and counts from the world's next start; run.sh could not be asked for one (${e.code}): an agent's sandbox may forbid it`); }
  const until = async (ms, ok) => { for (const end = Date.now() + ms; !ok();) { if (Date.now() > end) return false; await sleep(200); } return true; };
  if (!await until(60_000, () => lines(STOPPED) > stopped)) refuse(`it is set, but run.sh did not start the world again; the line it printed says why (\`restart-refused\`: other programs lie where it was started from). Stop the world and start it (${start(w)}): from then on it counts`);
  if (!await until(120_000, () => lines(UP) > up)) refuse(`it is set, but the world is not up again after 2 minutes: ${log} says why`);
  const since = Date.now();
  return until(60_000, () => (json(join(w.dir, 'world/health.json'))?.at_unix_ms ?? 0) > since && there());
}

// ---- the three things it does

/** The add-on `given` names: {file, folder, question, build, stale}. A module alone has no folder to check. */
function find(given, w) {
  const named = /^[a-z][a-z0-9_-]*$/.test(given) && !existsSync(given), at = resolve(named ? join(ADDONS, given) : given);
  if (!existsSync(at)) refuse(named ? `no add-on is called ${given} in ${ADDONS}: give a name from there, a folder or a .wasm file` : `${at}: no such file or folder`);
  const alone = statSync(at).isFile(), folder = alone ? dirname(at) : at, name = basename(folder), build = `v2/addons/build.sh ${name}`;
  const file = alone ? at : join(at, `${name.replaceAll('-', '_')}.wasm`);
  if (!existsSync(file)) refuse(`${folder} has no ${basename(file)}: build it first, with its folder in v2/addons: ${build} (it needs rustup)`);
  const knows = [...addon(w).said.matchAll(/--(\w+) <file\.wasm>/g)].map((m) => m[1]);
  const other = Object.keys(LATER).find((test) => existsSync(join(folder, test))), [question, of] = other ? LATER[other] : ['weather', 'the weather'];
  if (!knows.includes(question) || !QUESTIONS[question]) refuse(`this rule is for ${of}, and this world takes one for ${knows.filter((q) => QUESTIONS[q]).join(', ') || 'nothing'} only: a newer release may`);
  const source = join(folder, 'rule.rs'), stale = !alone && existsSync(source) && statSync(source).mtimeMs > statSync(file).mtimeMs + 1000;
  return { file, folder: alone ? null : folder, question, build, stale };
}

async function on(w, given) {
  const rule = find(given, w), { question } = rule, does = QUESTIONS[question];
  const mend = rule.folder ? `Mend rule.rs or its ${does.test}, ${rule.build}, then this again` : 'Whoever made it can mend it';
  if (rule.folder) { const check = addon(w, '--check', rule.folder); if (!check.ok) refuse(`not switched on, its own check does not hold: ${check.said}. ${mend}`); }
  const set = inWorld(w, `--${question}`, rule.file);
  if (!set.ok) refuse(`not switched on, the engine does not take it: ${set.said}. ${mend}`);
  const { name, module } = wished(w, question), kept = join(w.dir, 'world/addons', `${module}.wasm`), ours = () => told(w, question)?.module === module;
  const old = rule.stale ? ` rule.rs is newer than its module, so this is the rule from before: ${rule.build}, then this again.` : '';
  if (!w.run) return `set: ${name} ${does.does} from the world's next start (${start(w)}): ${foretell(w.dir, question, kept)}.${old}`;
  const already = ours() && !told(w, question).skipped_since;
  if (!already && !await again(w, ours)) refuse(`it is set and the world runs again, but does not say yet that it goes by the rule: ask ${command(w)} in a minute`);
  const now = told(w, question);
  if (now.skipped_since) refuse(`the world does not go by ${name}: skipped since ${now.skipped_since}, because ${now.because}; ${does.own} instead. ${mend}, or ${command(w)} off`);
  return `on${already ? ' already' : ''}: ${name} ${does.does}: ${foretell(w.dir, question, kept)}. Off: ${command(w)} off.${old}`;
}

async function off(w, question) {
  if (question && !QUESTIONS[question]) refuse(`off, or off ${Object.keys(QUESTIONS).join(' | ')}`);
  const which = (question ? [question] : Object.keys(QUESTIONS)).filter((q) => told(w, q)?.name || wished(w, q)?.name);
  if (!which.length) return 'off already: this world goes by no rule of its own';
  const cleared = inWorld(w, '--clear', ...(question ? [question] : []));
  if (!cleared.ok) refuse(cleared.said);
  const said = which.map((q) => QUESTIONS[q].own).join(' and ');
  if (!w.run) return `set: ${said} from its next start`;
  if (!await again(w, () => which.every((q) => !told(w, q)?.name))) refuse('it is set and the world runs again, but does not say yet that the rule is off: ask once more in a minute');
  return `off: ${said} again`;
}

function state(w) {
  const { ok, said } = inWorld(w, '--state');
  if (!ok) refuse(said);
  const more = Object.keys(QUESTIONS).flatMap((q) => {
    const now = told(w, q), file = now?.module && join(w.dir, 'world/addons', `${now.module}.wasm`);
    if (!file || !existsSync(file)) return [];
    return now.skipped_since ? [`Mend it and switch it on again, or ${command(w)} off`] : [`${now.name}: ${foretell(w.dir, q, file)}`];
  });
  return [said, ...more].join('\n');
}

export async function rule(dir, startedBy, [what, ...rest]) {
  if (what === 'on' && rest.length === 1) return on(change(dir, startedBy), rest[0]);
  if (what === 'off' && rest.length < 2) return off(change(dir, startedBy), rest[0]);
  if (what === undefined) return state(world(dir));
  return refuse('rule on <name of an add-on in v2/addons | its folder | a .wasm file>, rule off, or rule alone for how it stands');
}

if (isMain(import.meta.url)) {
  const [dir, startedBy, ...words] = process.argv.slice(2);
  if (dir === '--ask') process.stdout.write(JSON.stringify(askDays(startedBy, Number(words[0]), Number(words[1]))));
  else try { console.log(await rule(dir, startedBy, words)); } catch (e) { console.error(`rule: ${e.message}`); process.exitCode = 1; }
}
