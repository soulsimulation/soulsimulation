// camera-reel/replay/truth.mjs: what truly happened in a recording, half a second at a time, with every end known. The page's
// own class says what goes on (camera/happenings.ts); here it is told everything before it is asked. The worth of a Soul, of a
// scene and of an event are defined in README.md, "Definitions".
import { Happenings, TALK_QUIET_US, endOf } from '../../../apps/web/src/camera/happenings.ts';

export const GRID = .5, WORTH = { line: 3, give: 3, talk: 2, act: 2, move: 2, activity: 2, way: 1 };
export const HALF_S = 20, LEAST = .3, NEAR_M = 4, GIVE_S = 3;

/** Everything that went on, each once: `{ what, name, who: Set, since, begun, end, ended }` in seconds of the recording. */
export function happened(rec) {
  const h = new Happenings(), all = new Map(), last = rec.toUs / 1e6, s = (us) => us === null ? null : (us - rec.fromUs) / 1e6;
  h.snapshot(rec.first);
  const see = (list) => { for (const x of list) { let e = all.get(x.id); if (!e) all.set(x.id, e = { x, who: new Set() }); for (const b of x.who) e.who.add(b); } };
  see(h.now(rec.fromUs));
  for (const p of rec.parts) { h.part(p); see(h.now(p.to)); see(h.begun(p.from - 1, p.to)); }
  const items = [...all.values()].map(({ x, who }) => {
    const e = endOf(x), over = Number.isFinite(e) && e < rec.toUs;
    return { what: x.what, name: x.name, who, target: x.target, since: s(x.since) ?? -Infinity, begun: s(x.begun), end: over ? s(e) : last - rec.fromUs / 1e6, ended: over, quiet: x.what === 'talk' && !x.ended && !x.private };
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

/** What an item is worth to those in it, and from when: `[worth, from, to]` spells. */
function spells(i) {
  const v = WORTH[i.what];
  if (i.what === 'give') return [[v, i.since, i.since + GIVE_S]];
  if (i.what === 'walk') return [[WORTH.way, i.since, i.end]];
  if (i.what === 'act' || i.what === 'activity') return i.begun === null ? [[WORTH.way, i.since, i.end]] : [[WORTH.way, i.since, i.begun], [v, i.begun, i.end]];
  return v ? [[v, i.since, i.end]] : [];
}

/** `souls`: the ids of the bodies a Soul has. `place(body, t)` → [x, y, z] or null. */
export function truthOf({ items, souls, place = () => null, seconds }) {
  const n = Math.floor(seconds / GRID), ids = [...souls], index = new Map(ids.map((id, k) => [id, k]));
  const raw = ids.map(() => new Float32Array(n)), news = ids.map(() => []), marks = [];
  const clamp = (t) => Math.max(0, Math.min(n, Math.ceil(t / GRID - 1e-9)));
  for (const i of items) {
    const who = [...i.who].filter((b) => index.has(b));
    i.souls = who;
    for (const [v, a, b] of spells(i)) for (const id of who) { const r = raw[index.get(id)]; for (let k = clamp(a); k < clamp(b); k++) r[k] = Math.max(r[k], v); }
    const from = i.what === 'act' || i.what === 'activity' ? i.begun : i.since;
    if (i.what === 'walk') { for (const id of who) news[index.get(id)].push(i.since); continue; }
    if (!WORTH[i.what] || from === null) continue;
    if (from >= 0) marks.push({ at: from, begins: true, what: i.what, who });
    if (i.ended) marks.push({ at: i.end, begins: false, what: i.what, who });
    for (const id of who) news[index.get(id)].push(from, ...(i.ended ? [i.end] : []));
    if (i.what === 'talk') for (const l of i.lines ?? []) for (const id of who) news[index.get(id)].push(l.since);
  }
  marks.sort((a, b) => a.at - b.at);
  const own = raw.map((r, k) => { // with its freshness
    const at = news[k].filter(Number.isFinite).sort((a, b) => a - b), out = new Float32Array(n); let j = -1;
    for (let q = 0; q < n; q++) { while (j + 1 < at.length && at[j + 1] <= q * GRID) j++; out[q] = r[q] * (j < 0 ? LEAST : Math.max(LEAST, .5 ** ((q * GRID - at[j]) / HALF_S))); }
    return out;
  });
  // scenes
  const joins = items.filter((i) => ['talk', 'activity', 'offer', 'give'].includes(i.what) && i.souls.length > 1);
  const scene = [], worth = ids.map(() => new Float32Array(n));
  for (let q = 0; q < n; q++) {
    const t = q * GRID, up = ids.map((_, k) => k), root = (k) => { while (up[k] !== k) k = up[k] = up[up[k]]; return k; };
    for (const i of joins) if (i.since <= t && t < (i.what === 'give' ? i.since + GIVE_S : i.end)) for (const b of i.souls) up[root(index.get(b))] = root(index.get(i.souls[0]));
    const p = ids.map((id, k) => raw[k][q] > 0 ? place(id, t) : null);
    for (let a = 0; a < ids.length; a++) if (p[a]) for (let b = a + 1; b < ids.length; b++) if (p[b] && Math.hypot(p[a][0] - p[b][0], p[a][2] - p[b][2]) <= NEAR_M && Math.abs(p[a][1] - p[b][1]) < 2.5) up[root(b)] = root(a);
    const of = ids.map((_, k) => root(k)), all = new Map();
    of.forEach((r, k) => all.set(r, [...all.get(r) ?? [], own[k][q]]));
    for (const [r, v] of all) all.set(r, v.sort((a, b) => b - a).reduce((a, x, k) => a + x / 2 ** k, 0));
    of.forEach((r, k) => { worth[k][q] = all.get(r); });
    scene.push(of);
  }
  const events = items.filter((i) => i.souls.length && (i.what === 'talk' || i.what === 'give' || (i.what === 'activity' && i.begun !== null) || (i.what === 'act' && i.begun !== null && i.end - i.begun >= 4)))
    .map((i) => ({ what: i.what, at: i.what === 'act' || i.what === 'activity' ? i.begun : i.since, end: i.what === 'give' ? i.since + GIVE_S : i.end, who: i.souls })).filter((e) => e.at >= 0);
  return { ids, index, n, seconds, raw, own, worth, scene, marks, events, items };
}

/** The truth of a recording the box has open (box.mjs `Shown`), its bodies named as the shots name them. */
export function truthFor(shown, seconds = (shown.last - shown.first) / 20) {
  const items = happened(shown.rec), e = shown.bodyEntity, tick0 = shown.rec.fromUs / 50_000;
  for (const i of items) i.who = new Set([...i.who].map((b) => e.get(b)).filter(Boolean));
  return truthOf({ items, souls: new Set(e.values()), seconds, place: (id, t) => shown.frame(Math.max(shown.first, Math.min(shown.last - 1, Math.round(tick0 + t * 20)))).entities[id]?.p ?? null });
}
