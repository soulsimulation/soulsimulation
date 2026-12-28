#!/usr/bin/env node
// `<folder>/rule`, beside `soul` and `god` in the folder of a local world that stays (`run.sh --copy … --dir <folder>`):
// switches a rule of one's own, an add-on (docs/development.md, "A weather rule of its own"), on and off with one command.
//
//   <folder>/rule on <name>             the add-on `v2/addons/<name>` of the checkout the world was started from
//   <folder>/rule on <folder>           one that lies elsewhere: rule.rs, its module and its own test
//   <folder>/rule on <file.wasm>        a module alone, as a friend passes it on; what it is asked is found by the engine's checks
//   <folder>/rule look <any of these>   what it is, what it may do and what it will do; nothing is switched on
//   <folder>/rule off [weather|pace|act] the world's own again: every rule, or the one for that question
//   <folder>/rule                       how it stands: used since when, or skipped since when and why
//   node rule.mjs <folder> <run.sh's pid> started   run.sh alone, once the world is up: a line for each rule it asks for
//
// `on` runs the engine's own checks first (`worldd addon --check`) and changes nothing when one does not hold. Then it
// sets the rule, has run.sh start the world again (SIGUSR1), waits until the world itself says that it goes by the rule,
// and says in one line what the rule does now and when it next does something else: the engine asks a weather rule for the
// days ahead (`worldd addon --ahead`), by the world's clock. What hangs on chance, or on who does what, is not guessed at.
//
// One from elsewhere is somebody's program. It is checked in an empty folder first, and before it is set a line says that the
// file names nobody who made it, what it may decide, and its mark, to compare with whoever sent it.
//
// Only a world on this computer has the command: it reads and writes the world's folder and signals its run.sh. Nothing here
// runs a rule: only the engine does, by its limits of steps and memory, and gives it no file, network or clock.
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { isMain } from '../../../tools/lib/is-main.mjs';
import { copies } from './before.mjs';
import { canTell, holder } from './copy.mjs';
import { asWord, noted } from './stays.mjs';

/** What a rule may be asked, by the word `worldd addon` and `health.json` have for it: the file that is its own test; what it
 *  does; all it may decide, and what it is told; what the world has without one; what is said of a rule `n` that fails; and what
 *  is said of the days ahead, for the weather read off them, for the others that nobody can know. */
const WHO = 'the date, the hour, the weather, the world\'s seed, and of the body its number, its place and how many things it holds', NOR = 'nothing of this computer or the network';
const QUESTIONS = {
  weather: { test: 'days.json', does: 'makes the weather', may: 'what weather each day has', told: 'the date and the world\'s seed, and nothing of this computer, the network or a Soul', own: 'the world\'s own weather',
    fails: (n) => `skipped since ${n.skipped_since}, because ${n.because}; the world's own weather instead`, next: ahead },
  pace: { test: 'paces.json', does: 'sets how fast Souls go', may: 'how fast a Soul goes on foot, from half to twice the world\'s own pace', told: `${WHO}, so it can treat one Soul otherwise than another, and ${NOR}`, own: 'the world\'s own pace',
    fails: (n) => `it fails since ${n.skipped_since}, because ${n.because}; such a walk goes at the world's own pace`, next: 'it is asked at each walk, by who walks, where and when, so its next time cannot be said: have a Soul walk' },
  act: { test: 'acts.json', does: 'may say no to an act', may: 'whether an act of a Soul\'s is refused, and the words of the no, which every Soul may hear; never rising, leaving or putting down', told: `${WHO}, the act and the things in it, so it can treat one Soul otherwise than another, and ${NOR}`, own: 'every act as the world has it',
    fails: (n) => `it fails since ${n.skipped_since}, because ${n.because}; such an act is not refused by it`, next: 'it is asked at each act, by who does what, where and when, so its next no cannot be said: have a Soul try' },
};
const KINDS = ['clear', 'cloudy', 'rain', 'wind', 'fog', 'storm'];
const DAYS = 400, DAY = 86_400_000, SLOTS = 12;
const ADDONS = join(import.meta.dirname, '../../addons');

const json = (f) => { try { return JSON.parse(readFileSync(f, 'utf8')); } catch { return null; } };
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const refuse = (why) => { throw new Error(why); };

// ---- what the rule will do, asked of its module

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
/** What the module in `file` will do in the world `w`, in words. The engine alone runs it, by its own limits (`--ahead`), a
 *  stranger's or not; what it cannot tell is said so. */
function foretell(w, question, file) {
  if (typeof QUESTIONS[question].next === 'string') return QUESTIONS[question].next;
  const zone = json(join(w.dir, 'world/world.json'))?.time_zone ?? 'America/New_York', here = local(Date.now(), zone), unsaid = 'when it next does something cannot be said';
  if (!addon(w).said.includes('--ahead')) return `${unsaid} yet: this world's engine does not tell the days ahead, a newer one does`;
  const r = addon(w, '--ahead', file, '--from', new Date(here.day * DAY).toISOString().slice(0, 10), '--days', String(DAYS));
  if (!r.ok) return `${unsaid}: ${r.said}`;
  const { by_chance: chance, days } = JSON.parse(r.said), failed = Object.entries(days).find(([, said]) => typeof said === 'string');
  if (chance) return `${unsaid}: its answers hang on the world's own chance`;
  return QUESTIONS[question].next(Object.values(days).map((said) => (Array.isArray(said) ? said : null)), here, zone) + (failed ? `; from ${failed[0]} on it fails on some days, which have ${QUESTIONS[question].own}: ${failed[1]}` : '');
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
/** And who runs it, for what changes it: `run` is its run.sh, by id and start time, null while it is stopped. */
function change(dir, startedBy) {
  const w = world(dir);
  canTell();
  const by = holder(w.dir), run = by?.alive ? { pid: by.pid, began: by.began } : null;
  // The signal ends a run.sh that is still starting. One that is through has written this command, with its own id in it.
  if (run && run.pid !== Number(startedBy)) refuse('this world is still starting: wait for its line `end`, then again');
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
  // Checking took a while, and an id whose program has ended may be another program's by now: the signal would end that one.
  const now = holder(w.dir);
  if (!now?.alive || now.pid !== w.run.pid || now.began !== w.run.began) refuse(`it is set, and counts from the world's next start: the world was stopped meanwhile (${start(w)})`);
  try { process.kill(w.run.pid, 'SIGUSR1'); } catch (e) { refuse(`it is set, and counts from the world's next start; run.sh could not be asked for one (${e.code}): an agent's sandbox may forbid it`); }
  const until = async (ms, ok) => { for (const end = Date.now() + ms; !ok();) { if (Date.now() > end) return false; await sleep(200); } return true; };
  if (!await until(60_000, () => lines(STOPPED) > stopped)) refuse(`it is set, but run.sh has not started the world again within a minute. It may still be busy starting a Soul; or it refused, and the line it printed says so (\`restart-refused\`: other programs lie where it was started from). Then stop the world and start it (${start(w)}): from then on it counts`);
  if (!await until(120_000, () => lines(UP) > up)) refuse(`it is set, but the world is not up again after 2 minutes: ${log} says why`);
  const since = Date.now();
  return until(60_000, () => (json(join(w.dir, 'world/health.json'))?.at_unix_ms ?? 0) > since && there());
}

// ---- the three things it does

/** The add-on `given` names: {file, folder, questions, build, stale, theirs}. `questions`: what it may be for, by its folder's own
 *  test; for a module alone (`folder` is null) all the engine takes, or the one `word` names. `theirs`: it does not lie among this
 *  checkout's. */
function find(given, word, w) {
  const named = /^[\w-]+$/.test(given), at = resolve(named ? join(ADDONS, given) : given);
  if (!existsSync(at)) refuse(named ? `no add-on is called ${given} in ${ADDONS}: give a name from there, or the path of a folder or a .wasm file (./${given} for one that lies here)` : `${at}: no such file or folder`);
  const alone = statSync(at).isFile(), folder = alone ? dirname(at) : at, name = basename(folder), build = `v2/addons/build.sh ${name}`;
  const file = alone ? at : join(at, `${name.replaceAll('-', '_')}.wasm`);
  if (!existsSync(file)) refuse(`${folder} has no ${basename(file)}: build it first, with its folder in v2/addons: ${build} (it needs rustup)`);
  const knows = [...addon(w).said.matchAll(/--(\w+) <file\.wasm>/g)].map((m) => m[1]);
  const takes = Object.keys(QUESTIONS).filter((q) => knows.includes(q)), tests = Object.keys(QUESTIONS).filter((q) => existsSync(join(folder, QUESTIONS[q].test)));
  if (!alone && tests.length > 1) refuse(`${folder} has ${tests.map((q) => QUESTIONS[q].test).join(' and ')}, and a rule is for one question: keep the one that is its test`);
  if (word && !QUESTIONS[word]) refuse(`a rule is for one of ${Object.keys(QUESTIONS).join(', ')}`);
  const asked = alone ? word : tests[0] ?? 'weather', questions = asked ? [asked] : takes;
  if (asked && !takes.includes(asked)) refuse(`this rule is for ${asked}, and this world's engine takes one for ${takes.join(', ') || 'nothing'} only: a newer release may`);
  const source = join(folder, 'rule.rs'), stale = !alone && existsSync(source) && statSync(source).mtimeMs > statSync(file).mtimeMs + 1000;
  return { file, folder: alone ? null : folder, questions, build, stale, theirs: dirname(realpathSync(folder)) !== realpathSync(ADDONS) };
}
/** A rule's name from its file's, as a download or a mail names one ("Storm (1).wasm"): what the engine takes for a name. */
const called = (file) => basename(file).replace(/\.wasm$/i, '').toLowerCase().replace(/[^a-z0-9_-]+/g, '_').replace(/^[^a-z]+|_+$/g, '').slice(0, 40) || 'rule';

/** Holds the engine's checks of `rule` in a folder of their own, the world untouched, and gives `then` the module that passed, a
 *  copy nobody changes meanwhile: {file, question, name, module, mend}. Refused, with which check and what to do, when one does not hold. */
async function passed(w, rule, then) {
  const at = mkdtempSync(join(tmpdir(), 'rule-')), file = join(at, `${called(rule.file)}.wasm`), { questions } = rule;
  const mend = rule.folder ? `Mend rule.rs or its ${QUESTIONS[questions[0]].test}, ${rule.build}, then this again` : 'Whoever made it can mend it';
  try {
    copyFileSync(rule.file, file);
    const own = rule.folder ? addon(w, '--check', rule.folder) : { ok: true };
    if (!own.ok) refuse(`not switched on, its own check does not hold: ${own.said}. ${mend}`);
    // as a world takes it, but in this empty folder; anew for each question
    const tried = questions.map((question) => { writeFileSync(join(at, 'world.json'), '{"format":"souls/world/1"}'); return { question, ...addon(w, '--dir', at, `--${question}`, file), ...json(join(at, 'world.json')).addons?.[question] }; });
    const taken = tried.filter((t) => t.ok);
    if (!taken.length) refuse(`not switched on, the engine does not take it: ${[...new Set(tried.map((t) => (tried.length > 1 ? `for ${t.question}, ${t.said}` : t.said)))].join('; ')}. ${mend}`);
    if (taken.length > 1) refuse(`nobody can tell what it is for, ${taken.map((t) => t.question).join(' or ')}: ask whoever sent it, and put that word behind the file`);
    return await then({ file, mend, ...taken[0] });
  } finally { rmSync(at, { recursive: true, force: true }); }
}
/** What somebody else's rule is and may do, before it is switched on. */
const stranger = ({ question, name, module }) => `${name} is somebody's program, from outside this checkout's v2/addons: its file does not say who made it, and nobody has read it for you. `
  + `All it may decide is ${QUESTIONS[question].may}; it is told ${QUESTIONS[question].told}. Its mark is ${module.slice(4, 36).match(/.{4}/g).join(' ')}: whoever sent it sees the same with \`rule look\``;

/** What it is and will do; nothing is set. */
const look = (w, given, word) => {
  const rule = find(given, word, w);
  return passed(w, rule, (ok) => `${rule.theirs ? stranger(ok) : `${ok.name} lies in this checkout's v2/addons; all it may decide is ${QUESTIONS[ok.question].may}`}.\nNothing is switched on. With it: ${foretell(w, ok.question, ok.file)}. On: ${command(w)} on ${asWord(given)}${word ? ` ${word}` : ''}`);
};

async function on(w, given, word) {
  const rule = find(given, word, w);
  return passed(w, rule, async (ok) => {
    const { name, module, mend, question } = ok, does = QUESTIONS[question], ours = () => told(w, question)?.module === module, will = foretell(w, question, ok.file);
    const already = ours() && wished(w, question)?.module === module && !told(w, question).skipped_since;
    if (rule.theirs && !already) console.log(`${stranger(ok)}.`);
    const set = already ? { ok } : inWorld(w, `--${question}`, ok.file);
    if (!set.ok) refuse(`not switched on, the engine does not take it: ${set.said}. ${mend}`);
    const old = rule.stale ? ` rule.rs is newer than its module, so this is the rule from before: ${rule.build}, then this again.` : '';
    if (!w.run) return `set: ${name} ${does.does} from the world's next start (${start(w)}): ${will}.${old}`;
    if (!already && !await again(w, ours)) refuse(`it is set and the world runs again, but does not say yet that it goes by the rule: ask ${command(w)} in a minute`);
    const now = told(w, question);
    if (now.skipped_since) refuse(`the world does not go by ${name}: ${does.fails(now)}. ${mend}, or ${command(w)} off`);
    const others = Object.keys(QUESTIONS).some((q) => q !== question && told(w, q)?.name);
    return `on${already ? ' already' : ''}: ${name} ${does.does}: ${will}. Off: ${command(w)} off${others ? ` ${question}` : ''}.${old}`;
  });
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
    return now.skipped_since ? [`Mend it and switch it on again, or ${command(w)} off`] : [`${now.name}: ${foretell(w, q, file)}`];
  });
  return [said, ...more].join('\n');
}

/** For the start of a world, on any engine: how each rule it asks for stands. One that an engine no longer takes would else give
 *  way to the world's own answer without a word (#10888). → lines, or '' */
async function started(w) {
  const began = Date.now(), asks = Object.entries(json(join(w.dir, 'world/world.json'))?.addons ?? {}).filter(([, it]) => it?.name);
  if (!asks.length) return '';
  const fresh = () => (json(join(w.dir, 'world/health.json'))?.at_unix_ms ?? 0) >= began;   // not the word of the last run
  for (const end = began + 10_000; !fresh() && Date.now() < end;) await sleep(200);
  const said = addon(w).said, before = copies(w.dir).some((c) => c.why === 'before');
  const mend = (q) => `Mend it and switch it on again, or ${command(w)} off ${q}${before ? `. The world as it was before another engine ran it is kept too: ${start(w)} --back` : ''}`;
  return asks.map(([q, { name }]) => {
    const now = told(w, q), of = QUESTIONS[q];
    if (!of || !said.includes(`--${q} <file.wasm>`)) return `rule  ${name}: this engine takes no rule for ${q}; ${of?.own ?? 'the world\'s own answer'} instead, until an engine runs it that takes one`;
    if (!fresh() || !now?.name) return `rule  ${name}: the world does not say yet whether it goes by it. Ask in a minute: ${command(w)}`;
    return now.skipped_since ? `rule  ${name}: ${of.fails(now)}. ${mend(q)}` : `rule  ${name} ${of.does}`;
  }).join('\n');
}

export async function rule(dir, startedBy, [what, ...rest]) {
  if (what === 'on' && [1, 2].includes(rest.length)) return on(change(dir, startedBy), ...rest);
  if (what === 'look' && [1, 2].includes(rest.length)) return look(world(dir), ...rest);
  if (what === 'off' && rest.length < 2) return off(change(dir, startedBy), rest[0]);
  if (what === undefined) return state(world(dir));
  if (what === 'started' && !rest.length) return started(world(dir));
  return refuse('rule on <name of an add-on in v2/addons | its folder | a .wasm file>, rule look <the same>, rule off, or rule alone for how it stands');
}

if (isMain(import.meta.url)) {
  const [dir, startedBy, ...words] = process.argv.slice(2);
  try { const said = await rule(dir, startedBy, words); if (said) console.log(said); } catch (e) { console.error(`rule: ${e.message}`); process.exitCode = 1; }
}
