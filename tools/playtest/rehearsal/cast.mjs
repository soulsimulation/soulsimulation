// A rehearsal's cast file (#9134, #8136 to #8139), `souls-rehearsal/1`: which scene, who takes part, the one line each
// owner says, and the event the world's creator posts. `castErrors` holds the rules every rehearsal under #6391
// carries, so a cast that breaks one never starts:
//   - at least half the members are live seats, and a scripted member is named in `scripted`, apart from them;
//   - an owner's line may give a Soul a role; it is to that Soul by name, and it names no command and no id;
//   - nothing starts a member's move: a seat has lines and nothing else. `stand_in` is what the fake chat of a dry run
//     does in its place, and is never read in a live run.
//
// {
//   "schema": "souls-rehearsal/1", "name": "meal", "issue": 9134, "title": "...", "judge": ["what the run must show", ...],
//   "ahead_min": 15, "lasts_min": 12, "after_min": 2.5,       // the event is posted this long ahead; how long it lasts
//                                                             // (its parts together); how long the kit watches after it
//   "things": {"meal": {"kind": "eden:shared_meal", "near": [x, z]?}},          // the first is where a member is counted
//   "event": {"text": "...", "place": "meal", "at": [x, y, z]?},                // or "programme": {title, parts: [{title, place, in_min, for_min}]}
//   "setup": [["place", "eden:bread_roll", "--in", "{meal}", "--slot", "9"]],      // the creator's commands before the event is posted; optional; `{meal_in}`: what the meal stands in
//   "homes": [["Juno", "Pip", "Wren"], ["Ash", "Moss", "Tove"]],                // one owner's homes, three Souls each
//   "seats": [{"soul": "Juno", "lines": [{"say": "Juno: ...", "at_min": -15?}], "stand_in": [step, ...]}],
//   "scripted": [{"soul": "Dov", "part": "a diner", "steps": [step, ...], "after": false?}],
//   "camera": {"from": [x, y, z], "at": [x, y, z], "fov": 55, "then": [{"at_s": 480, "from", "at", "fov"}, ...]?}   // then: cuts, in seconds from the event's start
// }
// A line's `at_min` counts from the event's start (default: as it is posted). A step is one command of the Soul's client,
// `{"at_s": 5, "do": ["act", "serve:{meal}"]}` (seconds from the event's start, `{name}` a thing's id), or `{"arrive_s": -30,
// "to": "meal", "do": [...]}`, sent as long before that as the walk there is expected to take; again while the
// world says `again` (codes); `{"at_s": 5, "until_s": 400, "turns": [[...], ...]}` sends the next command each time its
// listener says the turn is its (`think_s`: so long after), and one of `turns` may be `{"do": [...], "told": {"play_fourth_card": [[...], ...]}}`:
// a refusal that says that word is answered by those commands, one after another, in the same turn; `{"when": "event-started", "do": [...]}` is sent once its listener's lines say that (a seat
// with `"listens": true`: its fake chat keeps the client's listener running; a live seat decides that itself). A scripted Soul with `after` acts once the take is over (a check, not a member).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const SCHEMA = 'souls-rehearsal/1';
export const CASTS = join(dirname(fileURLToPath(import.meta.url)), 'casts');
/** Words an owner's line never has: a command of the client, an id, a role's or a form's own name with a colon or a dash. */
const COMMANDS = /\b(whatson|soul\.mjs|--\w+|act|inspect|pending|listener|join_\w+|\w+_\w+)\b|[0-9a-f]{12,}|[a-z]+:[a-z0-9{]/;
const num = (v) => Number.isFinite(v);

/** Every command a step may send: its `do`, or its `turns` with what each sends when `told` another act. */
export const wordsOf = (s) => (s.do ? [s.do] : (s.turns ?? []).flatMap((t) => (Array.isArray(t) || !t?.do ? [t] : [t.do, ...Object.values(t.told ?? {}).flat()])));

const stepErrors = (steps, where, things) => (steps ?? []).flatMap((s, i) => {
  const at = `${where}[${i}]`, words = wordsOf(s);
  return [
    ...(num(s.at_s) || (s.when && s.do) || (num(s.arrive_s) && s.to in things) ? [] : [`${at}: at_s, seconds from the event's start; or arrive_s and to, one of the things`]),
    ...(!!s.do === !!s.turns || !words.length || !words.every((w) => Array.isArray(w) && w.length && w.every((x) => typeof x === 'string')) ? [`${at}: "do", one command's words, or "turns", a list of them`] : []),
    ...(s.turns && !num(s.until_s) ? [`${at}: "turns" needs until_s`] : []),
    ...words.flat().flatMap((w) => [...String(w).matchAll(/\{(\w+)\}/g)].filter((m) => !(m[1] in things)).map((m) => `${at}: no thing named ${m[1]}`)),
  ];
});

/** Why a cast cannot be run, in words (empty when it can). */
export function castErrors(c) {
  const why = [], things = c?.things ?? {}, seats = c?.seats ?? [], scripted = c?.scripted ?? [];
  if (c?.schema !== SCHEMA) return [`schema: ${SCHEMA}`];
  if (!/^[a-z][a-z0-9-]*$/.test(c.name ?? '') || !Number.isInteger(c.issue) || !c.title) why.push('name, issue and title');
  if (!(Array.isArray(c.judge) && c.judge.length)) why.push('judge: what the run must show');
  for (const k of ['ahead_min', 'lasts_min', 'after_min']) if (!(c[k] > 0)) why.push(`${k}: minutes`);
  if (!Object.keys(things).length || !Object.values(things).every((t) => t.kind)) why.push('things: each with its kind');
  const places = c.event?.programme ? c.event.programme.parts.map((p) => p.place) : [c.event?.place];
  if (!!c.event?.text === !!c.event?.programme || !places.every((p) => p in things)) why.push('event: a text and its place, or a programme; each place one of the things');
  if (c.event?.programme && Math.max(...c.event.programme.parts.map((p) => p.in_min + p.for_min)) !== c.ahead_min + c.lasts_min) why.push('event: the programme ends at ahead_min + lasts_min');
  const homed = (c.homes ?? []).flat(), names = seats.map((s) => s.soul), all = [...names, ...scripted.map((s) => s.soul)];
  if (new Set(all).size !== all.length || !all.every((n) => /^[A-Z][a-z]+$/.test(n ?? ''))) why.push('each Soul once, by a plain name');
  if (homed.length !== names.length || !names.every((n) => homed.includes(n)) || (c.homes ?? []).some((h) => h.length > 3)) why.push('homes: every live seat in one, three at most in each');
  const members = scripted.filter((s) => !s.after);
  if (seats.length < members.length) why.push(`at least half the members are live seats: ${seats.length} live, ${members.length} scripted`);
  if (!scripted.every((s) => s.part && s.steps?.length)) why.push('scripted: each says its part, and its steps');
  for (const s of seats) {
    if (!s.lines?.length) why.push(`${s.soul}: an owner's line`);
    for (const l of s.lines ?? []) {
      if (!String(l.say).startsWith(`${s.soul}: `)) why.push(`${s.soul}: a line starts "${s.soul}: "`);
      if (COMMANDS.test(String(l.say).slice(s.soul.length + 1))) why.push(`${s.soul}: a line names no command and no id: "${l.say}"`);
      if (l.at_min !== undefined && !num(l.at_min)) why.push(`${s.soul}: at_min, minutes from the event's start`);
    }
    if (s.stand_in?.some((x) => x.when) && !s.listens) why.push(`${s.soul}: a step with "when" needs "listens"`);
    if (!s.stand_in?.length) why.push(`${s.soul}: stand_in, for the dry run`);
    why.push(...stepErrors(s.stand_in, `${s.soul} stand_in`, things));
  }
  for (const s of scripted) why.push(...stepErrors(s.steps, `${s.soul} steps`, things));
  why.push(...stepErrors((c.setup ?? []).map((words) => ({ at_s: 0, do: words })), 'setup', { ...things, ...Object.fromEntries(Object.keys(things).map((k) => [`${k}_in`, true])) }));
  const v = (p) => Array.isArray(p) && p.length === 3 && p.every(num);
  const views = [c.camera ?? {}, ...(c.camera?.then ?? [])];
  if (!views.every((x) => v(x.from) && v(x.at) && x.fov > 5)) why.push('camera: from, at, fov');
  if (!views.slice(1).every((x, i) => num(x.at_s) && x.at_s > (views[i].at_s ?? 0))) why.push('camera: each cut in "then" has at_s, later than the one before');
  return why;
}

/** Seconds of film before the event's start. */
export const FILM_BEFORE = 15;

/** The cast's camera as the film's: one place to stand, or a hard cut to each next one. */
export function cameraOf({ from, at, fov, then = [] }) {
  const pose = (x) => ({ position: x.from, target: x.at, fov: x.fov });
  if (!then.length) return { fixed: pose({ from, at, fov }) };
  const views = [{ from, at, fov }, ...then];
  return { path: views.flatMap((x, i) => {
    const t = i ? x.at_s + FILM_BEFORE : 0;
    return i ? [{ at: t - 0.02, ...pose(views[i - 1]) }, { at: t, ...pose(x) }] : [{ at: 0, ...pose(x) }];
  }) };
}

/** A cast by its name (one of casts/) or its file, checked. */
export function readCast(nameOrFile) {
  const file = existsSync(nameOrFile) ? nameOrFile : join(CASTS, `${nameOrFile}.json`);
  if (!existsSync(file)) throw Error(`no cast ${nameOrFile}: ${castNames().join(', ')}, or a file`);
  const cast = JSON.parse(readFileSync(file, 'utf8')), why = castErrors(cast);
  if (why.length) throw Error(`${file}: ${why.join('; ')}`);
  return cast;
}
export const castNames = () => readdirSync(CASTS).filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5)).sort();

/** The cast with other times, for a dry run: the event `ahead` minutes off (a programme's parts moved with it). */
export function soon(cast, ahead) {
  const shift = ahead - cast.ahead_min, p = cast.event.programme;
  return { ...cast, ahead_min: ahead, event: p ? { ...cast.event, programme: { ...p, parts: p.parts.map((x) => ({ ...x, in_min: x.in_min + shift })) } } : cast.event };
}

/** Minutes the machine must be quiet for: from the first line to the last look (setting the world up comes before). */
export const quietMinutes = (cast) => cast.ahead_min + cast.lasts_min + cast.after_min + (cast.scripted?.some((s) => s.after) ? 2 : 0);
