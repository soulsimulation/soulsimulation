// #9681: a body's look, kept with its track and made again only when something it is read from has changed. The page asks
// for every body's look with each part of the stream; with hundreds of Souls, making them all was 8 to 15 % of its time.
import type { DefaultFamily } from './source/family-record.ts';
import { defaultHandsOf, defaultLookOf, entityWithLook, legacyBodyOf, lookBodyOf, seededLookOf, type CatalogueBody } from './take-bodies.ts';

/** What a look is read from in the body's own record. */
type From = { kind: string; body?: string; look?: string; soul?: string | null };
type Catalogue = ReadonlyMap<string, CatalogueBody> | null;
/** The body's ids on the page: its take entity's (before its default look is worked into it) and its Soul's. */
type Ids = { entity: string; soul: string };
/** How a body is drawn. Every part gets this same object until it changes, a frozen copy nobody else has: a chunk
 *  holds it as it is (owned-live-chunks.ts), and what it was made from (catalogue rows, constants) stays as it was. */
export type DrawnLook = Ids & { look?: Record<string, unknown>; /** Its size class, when not standard. */ size?: string };
export type KeptLook = From & { family: DefaultFamily | undefined; catalogue: Catalogue; drawn: Readonly<DrawnLook> };

/** The look the v2 page gives body `id`: its body kind's, else its own look (field 33, V3) drawn by the old page's look
 *  code, else, for a Soul, the seeded look of its Soul id (#7620: the home's My Souls draws the same face), else the default
 *  person its id picks (on both pages alike). `whole`: false while the seeded looks are still loading. */
function lookOf(id: string, n: From, family: DefaultFamily | undefined, catalogue: Catalogue, ids: Ids): { drawn: DrawnLook; whole: boolean } {
  const own = n.body ? null : lookBodyOf(n.look), bySoul = !n.body && !own && !!n.soul, seeded = bySoul ? seededLookOf(ids.soul) : null;
  // A body that wears no catalogue body has the hands the world's default family names (else none are guessed).
  const hands = defaultHandsOf(n, family), worn = legacyBodyOf(n.body, catalogue) ?? own ?? seeded;
  const size = n.body ? catalogue?.get(n.body)?.size : undefined;
  const look: Record<string, unknown> | null = hands ? { ...(worn ?? { family: 'humanoid' }), ...hands } : worn;
  return { whole: !bySoul || !!seeded, drawn: { soul: ids.soul, entity: n.body || own ? ids.entity : entityWithLook(ids.entity, defaultLookOf(id)),
    ...(look ? { look: { ...look, ...(look.nativeResources ? { nativeBody: id } : {}) } } : {}), ...(typeof size === 'string' && size !== 'standard' ? { size } : {}) } };
}

const frozen = <T>(v: T): T => { if (v && typeof v === 'object') { Object.values(v).forEach(frozen); Object.freeze(v); } return v; };

/** Body `id`'s look: the one kept on its track `t` while all it was read from is the same, else made anew. It goes with
 *  the track, so nothing is kept for a body that has gone. */
export function keptLook(t: { drawn?: KeptLook }, id: string, n: From, family: DefaultFamily | undefined, catalogue: Catalogue, ids: () => Ids): Readonly<DrawnLook> {
  const k = t.drawn;
  if (k && k.kind === n.kind && k.body === n.body && k.look === n.look && k.soul === n.soul && k.family === family && k.catalogue === catalogue) return k.drawn;
  const { drawn: made, whole } = lookOf(id, n, family, catalogue, ids()), drawn = frozen(structuredClone(made));
  t.drawn = whole ? { kind: n.kind, body: n.body, look: n.look, soul: n.soul, family, catalogue, drawn } : undefined;
  return drawn;
}

/** The world's default family now: `was` itself while `now` says the same, as the world's record also comes anew when only
 *  its weather has changed. */
export const sameFamily = (was: DefaultFamily | undefined, now: DefaultFamily | undefined): DefaultFamily | undefined =>
  was && now && was !== now && JSON.stringify(was) === JSON.stringify(now) ? was : now;
