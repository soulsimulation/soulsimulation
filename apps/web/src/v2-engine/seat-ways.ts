// The two ends of a seat that a body's own steps do not reach by themselves: onto it, and from it to where it lands.
// Fetched when somebody sits down or gets up (bridge.ts), so that a visitor with nobody seated does without it.
import { lastBy } from './late-step.ts';
import type { SeatMove } from './take-gestures.ts';
import { TICK_US, type Body, type WorldSample } from './takes.ts';

/** The steps of a body that gets up, to where the world has said it lands: the parts that take it there may come late, and the picture, already
 *  past the newest of them, held it halfway, on its feet in the bed (#11303). The way is the world's own, eased from the place to the landing;
 *  each step the world tells takes the place of these. */
export function toItsLanding(s: WorldSample[], moves: readonly SeatMove[] | undefined): WorldSample[] {
  const m = moves?.at(-1), last = s.at(-1);
  if (m?.kind !== 'rise' || m.cut !== undefined || !m.lands || !last || last.seat || last.on || last.at < m.contact || last.at >= m.land!) return s;
  const eased = (t: number) => { const u = (t - m.contact) / (m.land! - m.contact); return u * u * (3 - 2 * u); }, had = eased(last.at), out = [...s];
  const step = (at: number) => { const k = at >= m.land! ? 1 : (eased(at) - had) / (1 - had); out.push({ at, p: last.p.map((v, i) => v + (m.lands![i]! - v) * k) as WorldSample['p'] }); };
  for (let at = (Math.floor(last.at / TICK_US) + 1) * TICK_US; at < m.land!; at += TICK_US) step(at);
  step(m.land!); return out;
}

/** The pace the world takes a body onto its seat at, on the mean, m/s: its eased glide is a walk at its fastest (sim's `walk_glide_time`). */
const ONTO_PACE = 1.4 / 1.5;
/** #11713: the last of a body's way onto its seat. The world glides it there, eased, over the sit's own start-up (sim's `Slots::glide_on`), and says
 *  where it is every 0.2 s, its history only once a second (`thinned`); from its last word to the moment it is handed in the body was held where it was,
 *  sat down in the air before the seat and was put onto it in one picture. The way is the world's own: from its last word, by the glide's law, to the
 *  seat at the contact. Told nothing since the glide began, the live copy leaves the body where it is (one with no way in is not glided); the history
 *  left it out, so there it walks on to where a glide of that length begins. On a deck, a cabin or a litter under way the glide is the deck's: both
 *  ends of it go along (`on`). Onto a seat that moves from ground that does not, the world has no glide: left as it is. */
export function toItsSeat(s: WorldSample[], moves: readonly SeatMove[] | undefined, climbs: Body['holdClimbs'], thinned: boolean): WorldSample[] {
  let out = s;
  for (const m of moves ?? []) {
    if (m.kind !== 'sit' || m.cut !== undefined && m.cut < m.contact) continue;
    const from = m.from ?? m.start, i = lastBy(out, m.contact - 1), last = out[i], next = out[i + 1], to = next && next.at <= m.contact + TICK_US ? next : m.goes;
    const aboard = !!last?.on?.(last.at);
    if (!last || last.seat || !to?.seat || aboard !== !!to.on?.(m.contact) || climbs?.some((c) => c.start === from)) continue;
    if (last.at < from && (!thinned || from - last.at > THINNED_US)) continue;
    const [stood, seat] = aboard ? [(t: number) => last.on!(t) ?? last.p, (t: number) => to.on!(t) ?? to.p] : [() => last.p, () => to.p];
    const way = seat(m.contact).map((v, n) => v - stood(m.contact)[n]!), long = Math.hypot(way[0]!, way[2]!), begins = Math.max(last.at, from);
    const eased = (t: number) => { const u = (t - from) / (m.contact - from); return u * u * (3 - 2 * u); }, had = eased(begins);
    // (how much of the way was walked before the glide)
    const walked = last.at < from && long > 0 ? Math.max(0, 1 - ONTO_PACE * (m.contact - from) / 1000 / long) : 0, more: WorldSample[] = [];
    const share = (t: number) => t < from ? walked * (t - last.at) / (from - last.at) : walked + (1 - walked) * (eased(Math.min(t, m.contact)) - had) / (1 - had);
    const there = (t: number) => { const a = stood(t), b = seat(t), k = share(t); return a.map((v, n) => v + (b[n]! - v) * k) as WorldSample['p']; };
    const step = (at: number) => more.push({ at, p: there(at), ...(aboard ? { on: there } : {}) });
    if (last.at < from) step(from);
    for (let at = (Math.floor(begins / TICK_US) + 1) * TICK_US; at < m.contact; at += TICK_US) step(at);
    // (aboard, a word holds until the next one: the last one goes this way by itself)
    if (more.length) out = [...out.slice(0, i), aboard ? { ...last, on: there } : last, ...more, ...out.slice(i + 1)];
  }
  return out;
}
/** The history keeps a body's words this far apart, or a little more, µs (archive.md, rule 5). */
const THINNED_US = 1_300_000;
