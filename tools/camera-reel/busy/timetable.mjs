// busy/timetable.mjs — a timetable as data (#10942): who does what, where and when, for one recording of a busy world.
//
// A timetable is a JSON file (timetables/*.json; README.md has the fields). `check` says what is wrong with one in
// words; `plan` turns it into each Soul's own list of turns with the seeded small delays that keep Souls from moving
// in step. Nothing here touches a world, and nothing that happened is ever read from here: that is happened.mjs.

/** What a scene can be: the fewest and most Souls in it, and the fields it needs. `play.mjs` performs each, `happened.mjs`
 *  says from the world's own record whether it happened. */
export const PLAYS = {
  sit: { souls: [1, 12], needs: ['seats'] },
  talk: { souls: [2, 8], needs: ['at', 'lines'] },
  together: { souls: [2, 8], needs: ['activity', 'at'] },
  carry: { souls: [2, 6], needs: ['load', 'bring'] },
  ride: { souls: [1, 4], needs: ['thing', 'at'] },
  solo: { souls: [1, 1], needs: ['acts'] },
  move: { souls: [1, 4], needs: ['path'] },
};

/** Seconds of `m:ss` or a number of seconds. */
export function seconds(t) {
  if (typeof t === 'number') return t;
  const m = /^(\d+):([0-5]\d)$/.exec(String(t));
  return m ? Number(m[1]) * 60 + Number(m[2]) : NaN;
}

/** The same numbers for the same words, 0 to 1. */
export function seeded(text) {
  let h = 2166136261;
  for (const c of String(text)) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return () => { h = Math.imul(h ^ (h >>> 15), 2246822507) + 0x9e3779b9 | 0; let t = h ^ (h >>> 13); t = Math.imul(t, 3266489909); return ((t ^ (t >>> 16)) >>> 0) / 2 ** 32; };
}

const point = (p) => Array.isArray(p) && p.length === 2 && p.every(Number.isFinite);

/** What is wrong with a timetable, in words; nothing when it can be played. */
export function check(t) {
  const bad = [], names = (t.cast ?? []).map((c) => c.name), last = seconds(t.length);
  if (!t.name || !t.template || !(last > 0)) bad.push('a timetable names itself (name), its world (template) and its length');
  if (names.length < 2 || new Set(names).size !== names.length) bad.push('the cast is two or more Souls, each name once');
  for (const c of t.cast ?? []) {
    if (!/^[A-Z][a-z]+$/.test(c.name ?? '')) bad.push(`${c.name}: a name is one capitalised word`);
    if (!point(c.home)) bad.push(`${c.name}: home is [x, z] in metres`);
    if (c.joins !== undefined && !(seconds(c.joins) >= 0)) bad.push(`${c.name}: joins is a time`);
  }
  const loads = new Map((t.loads ?? []).map((l) => [l.name, l]));
  for (const l of loads.values()) if (!point(l.at)) bad.push(`load ${l.name}: at is [x, z] in metres`);
  const ids = new Set(), turns = new Map(names.map((n) => [n, []]));
  for (const s of t.scenes ?? []) {
    const say = (m) => bad.push(`${s.id}: ${m}`), play = PLAYS[s.play], from = seconds(s.from), to = seconds(s.to);
    if (!s.id || ids.has(s.id)) say('a scene has an id of its own');
    ids.add(s.id);
    if (!play) { say(`no play called ${s.play} (${Object.keys(PLAYS).join(', ')})`); continue; }
    if (!(from >= 0 && to > from && to <= last)) say('from and to are times inside the timetable');
    const who = s.who ?? [];
    if (who.length < play.souls[0] || who.length > play.souls[1]) say(`${s.play} takes ${play.souls.join(' to ')} Souls`);
    for (const f of play.needs) if (s[f] === undefined) say(`${s.play} needs ${f}`);
    if (s.at !== undefined && !point(s.at)) say('at is [x, z] in metres');
    if (s.play === 'sit' && (s.seats ?? []).length !== who.length) say('one seat for each Soul');
    if (s.bring !== undefined && !point(s.bring)) say('bring is [x, z] in metres');
    if (s.play === 'carry' && !loads.has(s.load)) say(`no load called ${s.load}`);
    if (s.joinAt && s.joinAt.length !== who.length - 1) say('joinAt has one time for each Soul after the first');
    if (s.least !== undefined && !(s.least >= 1 && s.least <= who.length)) say('least is between 1 and the Souls in it');
    for (const [n] of s.lines ?? []) if (!who.includes(n)) say(`${n} speaks and is not in it`);
    for (const n of who) {
      if (!turns.has(n)) { say(`${n} is not in the cast`); continue; }
      const joins = seconds(t.cast.find((c) => c.name === n).joins ?? 0);
      if (from < joins) say(`${n} has not joined yet`);
      turns.get(n).push({ id: s.id, from, to });
    }
  }
  for (const [n, list] of turns) {
    list.sort((a, b) => a.from - b.from);
    for (let i = 1; i < list.length; i++) if (list[i].from < list[i - 1].to) bad.push(`${n} is in ${list[i - 1].id} and ${list[i].id} at once`);
  }
  return bad;
}

/** Where `n` Souls stand about a point: round it, not evenly and not at one distance; one alone stands on it. */
export function ring(at, n, rand, r) {
  if (n === 1) return [at];
  const turn = rand() * Math.PI * 2;
  return Array.from({ length: n }, (_, i) => {
    const a = turn + ((i + (rand() - 0.5) * 0.35) / n) * Math.PI * 2, d = (n === 2 ? r : r + n * 0.08) * (0.9 + rand() * 0.25);
    return [Math.round((at[0] + Math.cos(a) * d) * 100) / 100, Math.round((at[1] + Math.sin(a) * d) * 100) / 100];
  });
}

/** The timetable with its times in seconds and each Soul's own delays: `go` (when it sets off, s after the scene's
 *  start; a scene's `late` names those who are late, and by how much), `stay` (how long before the end it leaves) and
 *  `spot` (its place, where the scene has a point). */
export function plan(t) {
  return {
    ...t, length: seconds(t.length),
    cast: t.cast.map((c) => ({ ...c, joins: seconds(c.joins ?? 0), yours: !!c.yours })),
    scenes: t.scenes.map((s) => {
      const rand = seeded(`${t.name}|${t.seed ?? 0}|${s.id}`), from = seconds(s.from), to = seconds(s.to), n = s.who.length;
      const spread = Math.min(16, (to - from) * 0.12), spots = s.at ? ring(s.at, n, rand, s.radius ?? (s.short ? 0.3 : n === 2 ? 0.6 : 1.05)) : null;
      return { ...s, from, to, joinAt: s.joinAt?.map(seconds), least: s.least ?? Math.max(PLAYS[s.play].souls[0], n > 3 ? n - 1 : n),
        souls: s.who.map((name, i) => ({ name, go: Math.round((rand() * spread + seconds(s.late?.[name] ?? 0)) * 10) / 10, stay: Math.round(rand() * spread * 0.6 * 10) / 10, gait: s.gait ?? (rand() < 0.2 ? 'jog' : 'walk'), spot: spots?.[i] ?? null })) };
    }).sort((a, b) => a.from - b.from),
  };
}

/** The timetable cut to its first `souls` Souls and `minutes`: the scenes they can still play. */
export function cut(t, { souls = Infinity, minutes = Infinity }) {
  const cast = t.cast.slice(0, souls), names = new Set(cast.map((c) => c.name)), length = Math.min(t.length, minutes * 60);
  return { ...t, length, cast, scenes: t.scenes.filter((s) => s.who.every((w) => names.has(w)) && s.to <= length) };
}
