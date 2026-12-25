// The hour's count of a day on the clock (day.mjs), in words that need nothing else to be read: from what the two pages
// wrote down (a.jsonl, b.jsonl), the Souls' walks (walks.jsonl), and what happened (events.jsonl, hours.jsonl).
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const rows = (f) => (existsSync(f) ? readFileSync(f, 'utf8').split('\n').filter(Boolean).flatMap((l) => { try { return [JSON.parse(l)]; } catch { return []; } }) : []);
const clock = (ms) => new Date(ms).toLocaleTimeString('en-US', { timeZone: 'America/New_York', hour: 'numeric', minute: '2-digit' });
const sum = (l, f = (x) => x) => l.reduce((n, x) => n + f(x), 0);
const times = (n) => (n === 1 ? 'once' : n === 2 ? 'twice' : `${n} times`);
const metres = (mm) => (mm >= 1e6 ? `${(mm / 1e6).toFixed(1)} km` : `${Math.round(mm / 1000)} m`);
/** A minute is written about two seconds after it ended: when its middle was. */
const middle = (l) => l.wall - 32_000;
/** Less than this inside a box is its rim, mm: the boxes are whole millimetres and a way is rows 100 ms apart. */
const RIM = 10;

/** One hour's numbers. */
export function hour({ from, to }, { a, b, walks, events, things }) {
  const inIt = (t) => t >= from && t < to, A = a.filter((l) => inIt(middle(l))), B = new Map();
  for (const l of b) if (inIt(middle(l)) && l.sha) B.set(l.m, [...(B.get(l.m) ?? []), l.sha]);
  const walked = {}, late = {}, last = A.slice(-Math.min(10, Math.max(1, Math.ceil(A.length / 3))));
  for (const l of A) for (const [id, d] of Object.entries(l.walked)) walked[id] = (walked[id] ?? 0) + d;
  for (const l of last) for (const [id, d] of Object.entries(l.walked)) late[id] = (late[id] ?? 0) + d;
  const both = A.filter((l) => l.sha && B.has(l.m)), other = both.filter((l) => B.get(l.m).some((s) => s !== l.sha));
  const solid = A.flatMap((l) => l.in_solid), met = A.flatMap((l) => l.met), w = walks.filter((x) => inIt(x.wall)), no = {};
  for (const x of w) if (!x.ok) no[x.code ?? 'unknown'] = (no[x.code ?? 'unknown'] ?? 0) + 1;
  return { from, to, minutes: A.length, things: things.length, walking: Object.values(walked).filter((d) => d > 1000).length, still: Object.values(late).filter((d) => d > 300).length,
    least: Math.min(...Object.values(walked), Infinity), most: Math.max(...Object.values(walked), 0), standing: things.filter((t) => !((walked[t.id.replace(/-(\d+)$/, '.$1')] ?? walked[t.id] ?? 0) > 1000)).map((t) => t.say),
    solid: solid.filter((e) => e.deep > RIM), rim: solid.filter((e) => e.deep <= RIM).length, nearest: Math.min(...A.map((l) => l.nearest_mm ?? Infinity)), water: sum(A, (l) => l.water.length), jumps: A.flatMap((l) => l.jumps), gaps: sum(A, (l) => l.gaps), late: sum(A, (l) => l.late),
    met, inside: met.filter((e) => e.inside), soulsWent: sum(A, (l) => sum(Object.values(l.souls))), walks: w.filter((x) => x.ok).length, no,
    both: both.length, other: other.map((l) => l.m), errors: [...A, ...b.filter((l) => inIt(middle(l)))].flatMap((l) => l.errors.map((e) => `${l.name}: ${e}`)), events: events.filter((e) => inIt(e.wall) && ['restart', 'restarted', 'viewer-ended', 'world-ended', 'down'].includes(e.ev)) };
}

const tell = (h, n, more) => {
  const out = [`### Hour ${n} (${clock(h.from)} to ${clock(h.to)} EST)`, ''];
  if (!h.minutes) return [...out, 'The page that stays open wrote nothing in this hour.', ''];
  out.push(`- **Still walking: ${h.still} of ${h.things}** at the end of the hour; ${h.walking} of ${h.things} walked in it, the least ${metres(h.least)}, the most ${metres(h.most)}.${h.standing.length ? ` Stood all hour: ${h.standing.join('; ')}.` : ''}`);
  out.push(`- **Through a wall or furniture: ${h.solid.length ? times(h.solid.length) : 'never'}**${h.solid.length ? ` (${h.solid.slice(0, 5).map((e) => `${e.on.split(' ')[0]}, ${e.deep} mm deep, ${e.steps / 10} s`).join('; ')})` : ''}. The nearest one's middle came to any: ${Number.isFinite(h.nearest) ? `${(h.nearest / 10).toFixed(0)} cm` : 'nothing was near'} (it is 18 cm from its middle to its side). Into water: ${h.water ? `${h.water / 10} s` : 'never'}.`);
  const soon = h.met.filter((e) => e.soul_just_set_out).length, stood = h.met.filter((e) => !e.soul_goes).length;
  out.push(`- **Through a Soul: ${h.inside.length ? times(h.inside.length) : 'never'}** (middles nearer than 15 cm). Touched one: ${h.met.length ? `${times(h.met.length)}, ${(sum(h.met, (e) => e.steps) / 10).toFixed(1)} s in all; ${soon} of them a Soul who had just set out, ${stood} a Soul who stood` : 'never'}.`);
  out.push(`- The Souls went ${metres(h.soulsWent)} in ${h.walks} ${h.walks === 1 ? 'walk' : 'walks'}.${Object.keys(h.no).length ? ` Not walked: ${Object.entries(h.no).map(([k, v]) => `${v} (${k})`).join(', ')}.` : ''}`);
  out.push(`- **The same on two pages: ${h.both - h.other.length} of ${h.both} minutes** that both saw whole.${h.other.length ? ` Not the same: minute ${h.other.slice(0, 10).join(', ')}.` : ''}${h.jumps.length ? ` Jumps: ${h.jumps.length}.` : ''}${h.gaps ? ` Not drawn for ${(h.gaps / 10).toFixed(1)} s in all (summed over the ${h.things}).` : ''}${h.late ? ` Corrected after it was drawn: ${times(h.late)}.` : ''}`);
  for (const e of h.events) out.push(`- ${clock(e.wall)}: ${e.ev === 'restart' ? 'the world\'s server was stopped, on purpose' : e.ev === 'restarted' ? (e.ok ? `it was up again after ${(e.ms / 1000).toFixed(1)} s` : 'IT DID NOT COME BACK') : e.ev === 'viewer-ended' ? `page ${e.name} ended and was opened again` : e.ev === 'down' ? `the day was ended (${e.why})` : 'THE WORLD ENDED'}.`);
  if (more) out.push(`- The world's server: ${more.worlddKb ? `${Math.round(more.worlddKb / 1024)} MB of memory` : 'memory not read'}, its folder ${more.worldKb ? `${Math.round(more.worldKb / 1024)} MB` : 'not read'}.`);
  if (h.errors.length) out.push(`- Said by the pages: ${h.errors.length} errors, the first: \`${h.errors[0].slice(0, 160).replaceAll('`', '')}\`.`);
  return [...out, ''];
};

/** Writes <dir>/hours.md and hours.json anew; → the text. */
export function report(dir) {
  const f = (n) => rows(join(dir, n)), events = f('events.jsonl'), begun = events.find((e) => e.ev === 'begun');
  if (!begun) return '';
  const all = { a: f('a.jsonl'), b: f('b.jsonl'), walks: f('walks.jsonl'), events, things: JSON.parse(readFileSync(join(dir, 'things.json'), 'utf8')) }, done = f('hours.jsonl');
  const until = events.find((e) => e.ev === 'down')?.wall ?? Date.now(), hours = [];
  for (let h = 0; h < begun.hours && begun.t0 + h * begun.hourMs < until; h++) hours.push(hour({ from: begun.t0 + h * begun.hourMs, to: Math.min(begun.t0 + (h + 1) * begun.hourMs, until) }, all));
  const whole = begun.hourMs === 3_600_000 ? '' : ` (a rehearsal: an "hour" here is ${begun.hourMs / 60_000} minutes)`;
  const text = [`# A day on the clock: twelve things the world moves, eight Souls${whole}`, '',
    `Begun ${new Date(begun.t0).toLocaleString('en-US', { timeZone: 'America/New_York' })} EST, for ${begun.hours} hours; written ${clock(Date.now())} EST.`, '',
    'A small village runs on one machine. Twelve robots the size of a cat live in it: eight outdoors, two in a library, two in a house, one of them upstairs. The world itself moves them. Eight Souls, led by a script, walk to and fro among them. One page watches all day; a second one is opened anew every hour. Ten times a second each notes where it draws the twelve, and measures them against every wall, piece of furniture, water and Soul the page knows of. Doors stand open.', '',
    '| Hour | Still walking | Through a wall | Into water | Through a Soul | Touched a Soul | Same on two pages |', '|---|---|---|---|---|---|---|',
    ...hours.map((h, i) => `| ${i + 1}, from ${clock(h.from)} | ${h.still} of ${h.things} | ${h.solid.length} | ${h.water} | ${h.inside.length} | ${h.met.length} | ${h.both - h.other.length} of ${h.both} min |`), '',
    ...hours.flatMap((h, i) => tell(h, i + 1, done.find((d) => d.h === i + 1)))].join('\n');
  writeFileSync(join(dir, 'hours.md.new'), `${text}\n`); renameSync(join(dir, 'hours.md.new'), join(dir, 'hours.md'));
  writeFileSync(join(dir, 'hours.json'), JSON.stringify(hours, null, 1));
  return text;
}
