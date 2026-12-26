// camera-reel/replay/truth.mjs: what truly happened in a recording, half a second at a time, with every end known. The page's
// own class says what goes on (camera/happenings.ts); here it is told everything before it is asked. The worth of a Soul, of a
// scene and of an event are defined in README.md, "Definitions".
import { TALK_QUIET_US, endOf } from '../../../apps/web/src/camera/happenings.ts';
import { WorldFacts } from '../../../apps/web/src/camera/world-facts.ts';

export const GRID = .5;
/** README.md, "Worth": how much a Soul does. `brief`: anything under BRIEF_S; `alone`: an act, or a line outside a talk; `shared`: in a talk
 *  or a joint activity; `busy`: says a line in a talk, or moves in a joint activity; `way`: walks, or is on its way to do something. */
export const WORTH = { way: 1, brief: 1, alone: 2, shared: 2, busy: 3 };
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
  for (const p of rec.parts) { facts.part(p); const now = h.now(p.to), here = new Set(now); see([...now, ...h.begun(p.from - 1, p.to).filter((x) => !here.has(x))], p.from, p.to); }
  const items = [...all.values()].map(({ x, when, seen }) => {
    const e = endOf(x), over = Number.isFinite(e) && e < rec.toUs;
    // (who is in it at its last part stays to its end)
    return { what: x.what, name: x.name, who: new Set(when.keys()), when: new Map([...when].map(([b, w]) => [b, w.map(([a, z]) => [s(a), z >= seen ? Infinity : s(z)])])), target: x.target, since: s(x.since) ?? -Infinity, begun: s(x.begun), end: over ? s(e) : last - rec.fromUs / 1e6, ended: over, quiet: x.what === 'talk' && !x.ended };
  });
  // a talk is over with its last line, not when the quiet after it has been long enough to say so
  const lines = items.filter((i) => i.what === 'line');
  for (const t of items) if (t.what === 'talk') {
    t.lines = lines.filter((l) => l.since >= t.since - .01 && l.since <= t.end && [...l.who].every((b) => t.who.has(b)));
    if (t.quiet && t.ended) t.end = Math.max(t.since, t.end - TALK_QUIET_US / 1e6);
    else if (t.quiet && t.lines.length) { const e = Math.max(...t.lines.map((l) => l.end)); if (e < t.end) { t.end = e; t.ended = true; } }
  }
  return items;
}

const TOGETHER = new Set(['talk', 'activity', 'give']);
const startOf = (i) => i.what === 'act' || i.what === 'activity' ? i.begun : i.since;
/** Over within BRIEF_S of its beginning. A thing handed over always is; one that never began is not begun, not brief. */
const brief = (i) => i.what === 'give' || (i.ended && startOf(i) !== null && i.end - startOf(i) < BRIEF_S);
/** The spells in which `id` takes part in `i`, within its own time. */
const spellsIn = (i, id) => { const end = i.what === 'give' ? i.since + GIVE_S : i.end; return (i.when?.get(id) ?? [[-Infinity, Infinity]]).map(([a, b]) => [Math.max(a, i.since), Math.min(b, end)]).filter(([a, b]) => b > a); };
export const takesPart = (i, id, t) => i.souls.includes(id) && spellsIn(i, id).some(([a, b]) => a <= t && t < b);

/** `souls`: the ids of the bodies a Soul has. `place(body, t)` → [x, y, z] or null. */
export function truthOf({ items, souls, place = () => null, seconds }) {
  const n = Math.floor(seconds / GRID), ids = [...souls], index = new Map(ids.map((id, k) => [id, k]));
  const raw = ids.map(() => new Float32Array(n)), moves = ids.map(() => new Uint8Array(n)), news = ids.map(() => []), marks = [];
  const clamp = (t) => Math.max(0, Math.min(n, Math.ceil(t / GRID - 1e-9))), each = (a, b, f) => { for (let q = clamp(a); q < clamp(b); q++) f(q); };
  for (const i of items) i.souls = [...i.who].filter((b) => index.has(b));
  for (const i of items) if (i.what === 'walk' || (i.what === 'move' && i.end - i.since >= 1)) for (const id of i.souls) each(i.since, i.end, (q) => { moves[index.get(id)][q] = 1; });
  const talked = new Set(items.flatMap((i) => i.what === 'talk' && !brief(i) ? i.lines ?? [] : []));
  for (const i of items) for (const id of i.souls) {
    const k = index.get(id), r = raw[k], up = (a, b, v) => each(a, b, (q) => { const w = typeof v === 'number' ? v : v(q); if (w > r[q]) r[q] = w; }), start = startOf(i);
    for (const [a, b] of spellsIn(i, id)) {
      if (i.what === 'walk') up(a, b, WORTH.way);
      else if (i.what === 'line') up(a, b, talked.has(i) ? WORTH.busy : WORTH.alone);
      else if (i.what === 'give' || i.what === 'talk') up(a, b, brief(i) ? WORTH.brief : WORTH.shared);
      else if (i.what === 'act' || i.what === 'activity' || i.what === 'move') {
        up(a, start === null ? b : Math.min(b, start), WORTH.way);
        if (start !== null) up(Math.max(a, start), b, brief(i) ? WORTH.brief : i.what === 'activity' ? (q) => moves[k][q] ? WORTH.busy : WORTH.shared : WORTH.alone);
      }
    }
  }
  // news: what is not brief, or is done together, begins or ends; a line; somebody joins or leaves; for freshness alone, a walk begins
  for (const i of items) {
    const who = i.souls, start = startOf(i);
    if (i.what === 'walk') { for (const id of who) news[index.get(id)].push(i.since); continue; }
    if (!['line', 'talk', 'give', 'act', 'move', 'activity'].includes(i.what) || start === null || !who.length || (brief(i) && i.what !== 'line' && !(TOGETHER.has(i.what) && who.length > 1))) continue;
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
    const p = ids.map((id, k) => raw[k][q] > 0 ? place(id, t) : null);
    for (let a = 0; a < ids.length; a++) if (p[a]) for (let b = a + 1; b < ids.length; b++) if (p[b] && Math.hypot(p[a][0] - p[b][0], p[a][2] - p[b][2]) <= NEAR_M && Math.abs(p[a][1] - p[b][1]) < 2.5) up[root(b)] = root(a);
    const of = ids.map((_, k) => root(k)), all = new Map();
    of.forEach((r, k) => all.set(r, [...all.get(r) ?? [], own[k][q]]));
    for (const [r, v] of all) all.set(r, v.sort((a, b) => b - a).reduce((a, x, k) => a + x / (k + 1), 0));
    of.forEach((r, k) => { worth[k][q] = all.get(r); });
    scene.push(of);
  }
  const events = items.filter((i) => i.souls.length && startOf(i) !== null && startOf(i) >= 0 && (TOGETHER.has(i.what) || (i.what === 'act' && !brief(i))))
    .map((i) => ({ what: i.what, at: startOf(i), end: i.what === 'give' ? i.since + GIVE_S : i.end, who: i.souls.filter((id) => !i.when || takesPart(i, id, startOf(i) + .01)) }));
  return { ids, index, n, seconds, raw, own, worth, scene, marks, events, items, place };
}

/** The truth of a recording the box has open (box.mjs `Shown`), its bodies named as the shots name them. */
export function truthFor(shown, seconds = (shown.last - shown.first) / 20) {
  const items = happened(shown.rec), e = shown.bodyEntity, tick0 = shown.rec.fromUs / 50_000;
  for (const i of items) { i.who = new Set([...i.who].map((b) => e.get(b)).filter(Boolean)); i.when = new Map([...i.when].flatMap(([b, w]) => e.has(b) ? [[e.get(b), w]] : [])); }
  return truthOf({ items, souls: new Set(e.values()), seconds, place: (id, t) => shown.frame(Math.max(shown.first, Math.min(shown.last - 1, Math.round(tick0 + t * 20)))).entities[id]?.p ?? null });
}
