// camera-reel/replay/truth.mjs: what truly happened in a recording, half a second at a time, with every end known. The page's
// own class says what goes on (camera/happenings.ts); here it is told everything before it is asked. The worth of a Soul, of a
// scene and of an event are defined in README.md, "Definitions".
import { TALK_QUIET_US, endOf } from '../../../../apps/web/src/camera/happenings.ts';
import { WorldFacts } from '../../../../apps/web/src/camera/world-facts.ts';
import { instrumentOf } from '../../../../apps/web/src/v2-engine/take-bodies.ts';

export const GRID = .5;
/** README.md, "Worth": how much a Soul does. `brief`: anything under BRIEF_S; `alone`: an act, or a line outside a talk; `shared`: in a talk
 *  or a joint activity; `busy`: says a line in a talk, or moves in a joint activity; `way`: walks, or is on its way to do something; `play`: an instrument is active, sitting is not; `ride`: is
 *  carried along by a balloon, a car, a boat, an animal; `idle`: sits or stands awake. */
export const WORTH = { idle: .5, way: 1, brief: 1, alone: 2, shared: 2, ride: 2, play: 2.5, busy: 3 };
/** From this worth on a Soul does something. */
export const DOES = 1;
/** With hindsight a talk goes on while its people's next line comes within this long (the page itself waits 8 s; 45 s is
 *  the recorder's own number, people at a table let half a minute go by). */
export const TALK_S = 45, HEARS_M = 5;
export const BRIEF_S = 4, HALF_S = 20, LEAST = .7, NEAR_M = 4, GIVE_S = 3;

/** Everything that went on, each once: `{ what, name, who: Set, when, since, begun, end, ended }` in seconds of the recording. `when`:
 *  of each body, the spells it took part, as the parts tell it (half a second at a time). */
export function happened(rec) {
  const facts = new WorldFacts(), h = facts.happenings, all = new Map(), last = rec.toUs / 1e6, s = (us) => us === null ? null : (us - rec.fromUs) / 1e6;
  facts.snapshot(rec.first); // (by its places the class knows who hears a line that names nobody, and so who talks)
  const see = (list, from, to) => { for (const x of list) {
    let e = all.get(x.id); const made = !e; if (!e) all.set(x.id, e = { x, when: new Map(), seen: -Infinity });
    for (const b of x.who) { const w = e.when.get(b) ?? [], l = w.at(-1); if (l && l[1] >= e.seen) l[1] = to; else w.push([made ? -Infinity : from, to]); e.when.set(b, w); }
    e.seen = to;
  } };
  see(h.now(rec.fromUs), rec.fromUs, rec.fromUs);
  // whom a thing holds that carries it along, or that is an instrument (the page's own word for it), half a second at a time. Read from the records
  // themselves: a body's record says more than the samples of its walk in the same half second
  const things = new Map(), inside = new Map(), held = new Map(), stays = [];
  const meet = (nodes) => { for (const n of nodes) { if (/(^|:)body(@|$)/.test(n.kind)) inside.set(n.id, n.parent); else things.set(n.id, { kind: n.kind, moving: !!(n.course || n.seats) }); } };
  const holds = (from, to) => { for (const [b, id] of inside) {
    const t = things.get(id), what = !t ? null : t.moving ? 'ride' : instrumentOf(t.kind) ? 'play' : null, was = held.get(b);
    if (was && what && was.target === id) continue;
    if (was) { was.until = from; held.delete(b); }
    if (what) { const x = { what, target: id, b, from, until: Infinity }; held.set(b, x); stays.push(x); }
  } };
  meet(rec.first.nodes); holds(rec.fromUs, rec.fromUs);
  for (const p of rec.parts) { facts.part(p); for (const [id, parent] of p.samples ?? []) if (inside.has(id)) inside.set(id, parent); meet(p.nodes); holds(p.from, p.to); const now = h.now(p.to), here = new Set(now); see([...now, ...h.begun(p.from - 1, p.to).filter((x) => !here.has(x))], p.from, p.to); }
  const items = [...all.values()].map(({ x, when, seen }) => {
    const e = endOf(x), over = Number.isFinite(e) && e < rec.toUs;
    // (who is in it at its last part stays to its end)
    return { what: x.what, name: x.name, who: new Set(when.keys()), when: new Map([...when].map(([b, w]) => [b, w.map(([a, z]) => [s(a), z >= seen ? Infinity : s(z)])])), target: x.target, since: s(x.since) ?? -Infinity, begun: s(x.begun), instrument: x.what === 'act' && !!instrumentOf(things.get(x.target)?.kind), end: over ? s(e) : last - rec.fromUs / 1e6, ended: over, quiet: x.what === 'talk' && !x.ended };
  });
  // a talk is over with its last line, not when the quiet after it has been long enough to say so
  const lines = items.filter((i) => i.what === 'line');
  for (const t of items) if (t.what === 'talk') {
    t.lines = lines.filter((l) => l.since >= t.since - .01 && l.since <= t.end && [...l.who].every((b) => t.who.has(b)));
    if (t.quiet && t.ended) t.end = Math.max(t.since, t.end - TALK_QUIET_US / 1e6);
    else if (t.quiet && t.lines.length) { const e = Math.max(...t.lines.map((l) => l.end)); if (e < t.end) { t.end = e; t.ended = true; } }
  }
  const long = last - rec.fromUs / 1e6, state = (what, b, since, end, target = null) => items.push({ what, name: null, who: new Set([b]), when: new Map([[b, [[-Infinity, Infinity]]]]), target, since, begun: since, end: Math.min(end, long), ended: end < long });
  for (const x of stays) state(x.what, x.b, x.from <= rec.fromUs ? -Infinity : s(x.from), Number.isFinite(x.until) ? s(x.until) : Infinity, x.target);
  // asleep: it lies down, or the world says so
  for (const i of [...items]) if (i.what === 'seat' && /^(lie|sleep)/.test(i.name ?? '')) state('asleep', [...i.who][0], i.begun ?? i.since, i.ended ? i.end : Infinity);
  const down = new Map(); for (const w of rec.sleeps ?? []) { if (w.asleep) { if (!down.has(w.body)) down.set(w.body, s(w.at)); } else if (down.has(w.body)) { state('asleep', w.body, down.get(w.body), s(w.at)); down.delete(w.body); } }
  for (const [b, t] of down) state('asleep', b, t, Infinity);
  return items;
}

/** The talks as they were, with hindsight: talks and single lines become one talk while the next line of the same people comes within TALK_S,
 *  and a talk ends with its last line. The same people: all of the next are in it already; or one of them is, and those of both stand
 *  together (each within HEARS_M of another of them). Who is in it, listening too, stays in it until it ends, he walks off or does something else. `place(body, t)` → [x, y, z] or null. */
export function wholeTalks(items, place) {
  const lines = items.filter((i) => i.what === 'line'), inTalk = new Set(items.flatMap((i) => i.what === 'talk' ? i.lines ?? [] : []));
  const units = [...items.filter((i) => i.what === 'talk').map((i) => ({ i, who: new Set(i.who), lines: i.lines ?? [], since: i.since, end: i.lines?.length ? Math.max(...i.lines.map((l) => l.end)) : i.end })),
    ...lines.filter((l) => !inTalk.has(l)).map((l) => ({ i: null, who: new Set(l.who), lines: [l], since: l.since, end: l.end }))].sort((a, b) => a.since - b.since);
  const apart = (a, b, t) => { const p = place(a, t), q = place(b, t); return p && q && Math.abs(p[1] - q[1]) < 2.5 ? Math.hypot(p[0] - q[0], p[2] - q[2]) : Infinity; };
  const together = (who, t) => { const all = [...who], got = new Set([all[0]]); for (let more = true; more;) { more = false; for (const b of all) if (!got.has(b) && [...got].some((g) => apart(g, b, t) <= HEARS_M)) { got.add(b); more = true; } } return got.size === all.length; };
  // when a body is gone from a talk: it walks out of earshot, or does something else that lasts
  const busy = new Map(), add = (b, from, to, walk) => busy.set(b, [...busy.get(b) ?? [], { from, to, walk }]);
  for (const i of items) if (['walk', 'ride', 'play', 'act', 'activity', 'asleep'].includes(i.what)) { const from = i.what === 'walk' ? i.since : startOf(i); if (from !== null && (i.what === 'walk' || !brief(i))) for (const b of i.who) for (const [x, y] of i.when?.get(b) ?? [[-Infinity, Infinity]]) { const a = Math.max(x, from), z = Math.min(y, i.end); if (z > a) add(b, a, z, i.what === 'walk'); } }
  const goneAt = (b, who, after, end) => { let t = end; for (const x of busy.get(b) ?? []) { if (x.to <= after || x.from >= t) continue; if (x.walk) { const z = Math.min(x.to, end); if ([...who].some((o) => o !== b && apart(o, b, z) <= HEARS_M)) continue; } t = Math.max(after, x.from); } return t; };
  const chains = [];
  for (const u of units) {
    const c = chains.findLast((x) => u.since - x.end <= TALK_S && (() => { const last = x.units.at(-1).who, all = [...u.who], of = (b) => x.who.has(b);
      if (all.every(of) && (u.i || x.who.size > 1)) return true; // (one alone who speaks on speaks with nobody)
      // (one who names nobody may answer a single line said to nobody; into a talk of others he does not come that way)
      return (all.some(of) || (!u.i && x.who.size === 1)) && [...new Set([...last, ...all])].length > 1 && together(new Set([...last, ...all]), u.since); })());
    if (c) { c.units.push(u); c.end = Math.max(c.end, u.end); for (const b of u.who) c.who.add(b); } else chains.push({ units: [u], who: new Set(u.who), end: u.end });
  }
  const out = items.filter((i) => i.what !== 'talk');
  for (const { units: us, who, end } of chains) {
    if (who.size < 2) continue;
    const first = us.find((u) => u.i)?.i, spells = new Map([...who].map((b) => [b, []]));
    for (const u of us) for (const b of u.who) for (const [a, z] of u.i?.when?.get(b) ?? [[-Infinity, Infinity]]) { const x = Math.max(a, u.since), y = Math.min(z, u.end); if (y > x) spells.get(b).push([x, y]); }
    for (const [b, l] of spells) { for (const x of l) { x[1] = goneAt(b, who, x[1], end); if (x[1] >= end) x[1] = Infinity; } l.sort((a, b) => a[0] - b[0]); for (let k = 0; k + 1 < l.length;) if (l[k + 1][0] <= l[k][1] + .01) { l[k][1] = Math.max(l[k][1], l[k + 1][1]); l.splice(k + 1, 1); } else k++; }
    out.push({ ...(first ?? { what: 'talk', name: null, target: null }), who, when: spells, since: us[0].since, begun: us[0].since, end, ended: true, lines: us.flatMap((u) => u.lines) });
  }
  return out;
}

const TOGETHER = new Set(['talk', 'activity', 'give']);
const startOf = (i) => i.what === 'act' || i.what === 'activity' ? i.begun : i.since;
/** Over within BRIEF_S of its beginning. A thing handed over always is; one that never began is not begun, not brief. */
const brief = (i) => i.what === 'give' || (i.ended && startOf(i) !== null && i.end - startOf(i) < BRIEF_S);
/** The spells in which `id` takes part in `i`, within its own time. */
const spellsIn = (i, id) => { const end = i.what === 'give' ? i.since + GIVE_S : i.end; return (i.when?.get(id) ?? [[-Infinity, Infinity]]).map(([a, b]) => [Math.max(a, i.since), Math.min(b, end)]).filter(([a, b]) => b > a); };
export const takesPart = (i, id, t) => i.souls.includes(id) && spellsIn(i, id).some(([a, b]) => a <= t && t < b);

/** `souls`: the ids of the bodies a Soul has. `place(body, t)` → [x, y, z] or null. */
export function truthOf({ items, souls, place = () => null, here = () => true, seconds }) {
  const n = Math.floor(seconds / GRID), ids = [...souls], index = new Map(ids.map((id, k) => [id, k]));
  const raw = ids.map(() => new Float32Array(n)), moves = ids.map(() => new Uint8Array(n)), news = ids.map(() => []), marks = [];
  const clamp = (t) => Math.max(0, Math.min(n, Math.ceil(t / GRID - 1e-9))), each = (a, b, f) => { for (let q = clamp(a); q < clamp(b); q++) f(q); };
  for (const i of items) i.souls = [...i.who].filter((b) => index.has(b));
  for (const i of items) if (i.what === 'walk' || (i.what === 'move' && i.end - i.since >= 1)) for (const id of i.souls) each(i.since, i.end, (q) => { moves[index.get(id)][q] = 1; });
  // idle, wherever it is there and awake
  ids.forEach((id, k) => { const sleeps = items.filter((i) => i.what === 'asleep' && i.souls.includes(id)); for (let q = 0; q < n; q++) if (here(id, q * GRID) && !sleeps.some((i) => i.since <= q * GRID && q * GRID < i.end)) raw[k][q] = WORTH.idle; });
  const talked = new Set(items.flatMap((i) => i.what === 'talk' && !brief(i) ? i.lines ?? [] : []));
  for (const i of items) for (const id of i.souls) {
    const k = index.get(id), r = raw[k], up = (a, b, v) => each(a, b, (q) => { const w = typeof v === 'number' ? v : v(q); if (w > r[q]) r[q] = w; }), start = startOf(i);
    for (const [a, b] of spellsIn(i, id)) {
      if (i.what === 'walk') up(a, b, WORTH.way);
      else if (i.what === 'line') up(a, b, talked.has(i) ? WORTH.busy : WORTH.alone);
      else if (i.what === 'ride' || i.what === 'play') up(a, b, WORTH[i.what]);
      else if (i.what === 'give' || i.what === 'talk') up(a, b, brief(i) ? WORTH.brief : WORTH.shared);
      else if (i.what === 'act' || i.what === 'activity' || i.what === 'move') {
        up(a, start === null ? b : Math.min(b, start), WORTH.way);
        if (start !== null) up(Math.max(a, start), b, brief(i) ? WORTH.brief : i.what === 'activity' ? (q) => moves[k][q] ? WORTH.busy : WORTH.shared : i.instrument ? WORTH.play : WORTH.alone);
      }
    }
  }
  // news: what is not brief, or is done together, begins or ends; a line; somebody joins or leaves; for freshness alone, a walk begins
  for (const i of items) {
    const who = i.souls, start = startOf(i);
    if (i.what === 'walk') { for (const id of who) news[index.get(id)].push(i.since); continue; }
    if (!['line', 'talk', 'give', 'act', 'move', 'activity', 'ride', 'play'].includes(i.what) || start === null || !who.length || (brief(i) && i.what !== 'line' && !(TOGETHER.has(i.what) && who.length > 1))) continue;
    const mark = (at, begins, of = who) => { if (at >= 0) marks.push({ at, begins, what: i.what, who: of }); for (const id of who) news[index.get(id)].push(at); };
    const those = (t) => i.when ? who.filter((id) => takesPart(i, id, t)) : who;
    mark(start, true, those(start + .01)); if (i.ended) mark(i.end, false, those(i.end - .01));
    if (i.what === 'talk') for (const l of i.lines ?? []) for (const id of who) if (takesPart(i, id, l.since)) news[index.get(id)].push(l.since);
    if (TOGETHER.has(i.what)) for (const id of who) for (const [a, b] of spellsIn(i, id)) { if (a > start + GRID) mark(a, true, [...new Set([id, ...those(a)])]); if (b < i.end - GRID) mark(b, false, [...new Set([id, ...those(b)])]); }
  }
  marks.sort((a, b) => a.at - b.at);
  const own = raw.map((r, k) => { // with its freshness
    const at = news[k].filter(Number.isFinite).sort((a, b) => a - b), out = new Float32Array(n); let j = -1;
    for (let q = 0; q < n; q++) { while (j + 1 < at.length && at[j + 1] <= q * GRID) j++; out[q] = r[q] * (j < 0 ? LEAST : LEAST + (1 - LEAST) * .5 ** ((q * GRID - at[j]) / HALF_S)); }
    return out;
  });
  // scenes
  const joins = items.filter((i) => ['talk', 'activity', 'offer', 'give'].includes(i.what) && i.souls.length > 1);
  const scene = [], worth = ids.map(() => new Float32Array(n));
  for (let q = 0; q < n; q++) {
    const t = q * GRID, up = ids.map((_, k) => k), root = (k) => { while (up[k] !== k) k = up[k] = up[up[k]]; return k; };
    for (const i of joins) if (i.since <= t && t < (i.what === 'give' ? i.since + GIVE_S : i.end)) { const inn = i.when ? i.souls.filter((b) => takesPart(i, b, t)) : i.souls; for (const b of inn) up[root(index.get(b))] = root(index.get(inn[0])); }
    const p = ids.map((id, k) => raw[k][q] >= DOES ? place(id, t) : null);
    for (let a = 0; a < ids.length; a++) if (p[a]) for (let b = a + 1; b < ids.length; b++) if (p[b] && Math.hypot(p[a][0] - p[b][0], p[a][2] - p[b][2]) <= NEAR_M && Math.abs(p[a][1] - p[b][1]) < 2.5) up[root(b)] = root(a);
    const of = ids.map((_, k) => root(k)), all = new Map();
    of.forEach((r, k) => all.set(r, [...all.get(r) ?? [], own[k][q]]));
    for (const [r, v] of all) all.set(r, v.sort((a, b) => b - a).reduce((a, x, k) => a + x / (k + 1), 0));
    of.forEach((r, k) => { worth[k][q] = all.get(r); });
    scene.push(of);
  }
  const events = items.filter((i) => i.souls.length && startOf(i) !== null && startOf(i) >= 0 && (TOGETHER.has(i.what) || (['act', 'ride', 'play'].includes(i.what) && !brief(i))))
    .map((i) => ({ what: i.what, at: startOf(i), end: i.what === 'give' ? i.since + GIVE_S : i.end, who: i.souls.filter((id) => !i.when || takesPart(i, id, startOf(i) + .01)) }));
  return { ids, index, n, seconds, raw, own, worth, scene, marks, events, items, place };
}

/** The truth of a recording the box has open (box.mjs `Shown`), its bodies named as the shots name them. */
export function truthFor(shown, seconds = (shown.last - shown.first) / 20) {
  const items = happened(shown.rec), e = shown.bodyEntity, tick0 = shown.rec.fromUs / 50_000;
  for (const i of items) { i.who = new Set([...i.who].map((b) => e.get(b)).filter(Boolean)); i.when = new Map([...i.when].flatMap(([b, w]) => e.has(b) ? [[e.get(b), w]] : [])); }
  const at = (id, t) => shown.frame(Math.max(shown.first, Math.min(shown.last - 1, Math.round(tick0 + t * 20)))).entities[id], place = (id, t) => at(id, t)?.p ?? null;
  return truthOf({ items: wholeTalks(items, place), souls: new Set(e.values()), seconds, place, here: (id, t) => { const x = at(id, t); return !!x?.p && x.present !== false && x.state?.present !== false; } });
}
