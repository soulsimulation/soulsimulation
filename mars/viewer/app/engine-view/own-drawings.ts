// #10933: how the page draws a world's own movements: the `moves` section of a definition a creator made, each named
// `<the kind's full name>/<movement>` in the world's records. The world checked it when it was defined
// (v2/crates/replica/src/kinds/own_moves.rs); it is checked again here before anything is drawn from it, so a record of
// another world or an older one never puts an arm out of its reach. Without imports, so the take code and the pose code
// both read it.
//
// The page's lists of drawings are made once, when it loads. A world's own come later, with its definitions, so a fixed
// number of ids is in those lists from the start (`OWN_ONCE`, `OWN_LOOPS`) and each movement takes the next free one.

/** #11059: where on its own body a hand is told to go by a word, the hand's own side of it. */
export type OwnPlace = 'brow' | 'heart' | 'hip' | 'mouth';
type Hand = readonly [number, number, number] | OwnPlace;
/** A key of a drawing (activity-poses.ts `DrawKey`), and beside it the side lean, the feet and how far the hands close. */
export type OwnKey = {
  at_permille: number; hands: readonly [Hand | null, Hand | null] | null;
  lean_mrad?: number; look_mrad?: number; hop_mm?: number; side_mrad?: number; feet_mm?: number; curl_permille?: readonly [number, number];
};
export type OwnClip = { clip: string; mode: 'loop' | 'once'; fit_us?: number; body: 'stand' };
/** #11060: the hand, of [left, right] as drawn, that goes to the point of the thing which the step names, and when, in
 *  thousandths of the movement: at its last key before, there, still there, and at its next key. */
export type OwnTouch = { hand: 0 | 1; at: readonly [number, number, number, number] };
/** A movement as it is drawn: over its own length `us`, by keys or by a clip; `loop` while its records follow each other. */
export type OwnDrawing = { us: number; loop: boolean; seated: boolean; keys?: readonly OwnKey[]; clip?: OwnClip; touch?: OwnTouch };

/** The page's copy of content/own-moves.json (own-drawings.test.ts holds the two together). */
export const OWN_LIMITS = {
  us: [500_000, 60_000_000], keys: 64, key_gap_us: 100_000, hand_mm: 700,
  values: { feet_mm: [0, 320], hop_mm: [0, 320], lean_mrad: [-60, 550], look_mrad: [-200, 450], side_mrad: [-280, 280] },
  places: ['brow', 'heart', 'hip', 'mouth'],
  clips: ['Crouch_Idle_Loop', 'Dance_Loop', 'Fixing_Kneeling', 'Idle_FoldArms_Loop', 'Idle_LookAround_Loop', 'Idle_No_Loop',
    'Idle_Tired_Loop', 'Wave', 'Yes'],
} as const;
const VALUES = Object.entries(OWN_LIMITS.values) as [keyof typeof OWN_LIMITS.values, readonly [number, number]][];

const ids = (kind: string) => Object.freeze(Array.from({ length: 1024 }, (_, i) => `own-${kind}:${i}`));
/** The drawing ids of a world's own movements: those played once, and those that go on in a loop. */
export const OWN_ONCE: readonly string[] = ids('once'), OWN_LOOPS: readonly string[] = ids('loop');

const byName = new Map<string, string>(), byId = new Map<string, OwnDrawing>();
const taken = { once: 0, loop: 0 };
const lists: { to: Set<string>; which: (d: OwnDrawing) => boolean }[] = [];

/** The name of a movement every world has (`souls:wave`, `wave@2` and `wave` alike: `wave`); null for a world's own
 *  (`mine:board@12ab/salute`), whose last part may be anybody's word: it is only ever looked up whole. */
export function commonMove(name: string): string | null {
  return name.includes('/') ? null : name.slice(name.indexOf(':') + 1).split('@')[0];
}

/** The drawing id of a world's own movement, by its full name; null when the page has no definition of it. */
export const ownActivity = (name: string): string | null => byName.get(name) ?? null;
/** What is drawn under such an id. */
export const ownDrawing = (id: string): OwnDrawing | undefined => byId.get(id);

/** Keeps the ids of the movements that are `which` in a list the page asks while it draws, now and as more come. */
export function keepOwn(to: Set<string>, which: (d: OwnDrawing) => boolean): void {
  lists.push({ to, which });
  for (const [id, d] of byId) if (which(d)) to.add(id);
}

const isObj = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v);
const whole = (v: unknown, least: number, most: number): v is number => Number.isSafeInteger(v) && (v as number) >= least && (v as number) <= most;

function handOf(v: unknown): Hand | null | undefined {
  if (v === null) return null;
  if (typeof v === 'string') return OWN_LIMITS.places.find((p) => p === v);
  if (!Array.isArray(v) || v.length !== 3 || !v.every((n) => whole(n, -OWN_LIMITS.hand_mm, OWN_LIMITS.hand_mm))) return undefined;
  const [x, y, z] = v as [number, number, number];
  return Math.hypot(x, y, z) <= OWN_LIMITS.hand_mm ? [x, y, z] : undefined;
}

/** The keys of a drawing and its touch. A key that says "point" keeps the hand's place of the key before it: the record's
 *  press takes the hand from there to the point (take-gestures.ts `FormPress`), and where none is known it stays. */
function keysOf(v: unknown, us: number): { keys: OwnKey[]; touch?: OwnTouch } | null {
  if (!Array.isArray(v) || v.length < 1 || v.length > OWN_LIMITS.keys) return null;
  const out: OwnKey[] = [], there: [0 | 1, number][] = [];
  for (const k of v as unknown[]) {
    if (!isObj(k) || !whole(k.at_permille, 0, 1000)) return null;
    const last = out.at(-1);
    if (last && (k.at_permille - last.at_permille) * us < OWN_LIMITS.key_gap_us * 1000) return null;
    let hands: OwnKey['hands'] = null;
    if (k.hands !== null) {
      if (!Array.isArray(k.hands) || k.hands.length !== 2) return null;
      const goal = (h: 0 | 1, v: unknown) => v === 'point' ? (there.push([h, out.length]), last?.hands?.[h] ?? undefined) : handOf(v);
      const left = goal(0, k.hands[0]), right = goal(1, k.hands[1]);
      if (left === undefined || right === undefined) return null;
      hands = [left, right];
    }
    if (last && [0, 1].some((h) => !last.hands?.[h] !== !hands?.[h])) return null;
    const key: OwnKey = { at_permille: k.at_permille, hands };
    for (const [name, [least, most]] of VALUES) {
      const n = k[name];
      if (n === undefined) continue;
      if (!whole(n, least, most)) return null;
      key[name] = n;
    }
    const c = k.curl_permille;
    if (c !== undefined) {
      if (!Array.isArray(c) || c.length !== 2 || !whole(c[0], 0, 1000) || !whole(c[1], 0, 1000)) return null;
      key.curl_permille = [c[0], c[1]];
    }
    out.push(key);
  }
  // #11059: a hand laid on the body is an open one, unless the creator closes it (without a word on the fingers a hand is drawn half closed)
  if (out.some((k) => k.hands?.some((h) => typeof h === 'string')) && !out.some((k) => k.curl_permille)) out[0]!.curl_permille = [0, 0];
  if (!there.length) return { keys: out };
  const [hand, from] = there[0], to = from + there.length - 1;
  if (!out[to + 1] || there.some(([h, i], n) => h !== hand || i !== from + n)) return null;
  return { keys: out, touch: { hand, at: [out[from - 1].at_permille, out[from].at_permille, out[to].at_permille, out[to + 1].at_permille] } };
}

/** One hand is drawn as the right one, whichever the movement was written for: it is moved to the hand that the world's
 *  record names (activity-poses.ts `onRecordedHand`), the one that was free. */
const leftOnly = (keys: readonly OwnKey[]) => keys.every((k) => !!k.hands?.[0] && !k.hands[1]);
const toTheRight = (k: OwnKey): OwnKey => ({ ...k, hands: [null, k.hands![0]], ...(k.curl_permille ? { curl_permille: [0, k.curl_permille[0]] as const } : {}) });

/** A movement of a definition as it is drawn, or null when it is not one the page draws. */
export function drawnFrom(move: unknown): OwnDrawing | null {
  if (!isObj(move) || !isObj(move.phases) || !isObj(move.draw)) return null;
  const phases = Object.values(move.phases), d = move.draw, [least, most] = OWN_LIMITS.us;
  if (!phases.every((n) => whole(n, 1, most))) return null;
  const us = (phases as number[]).reduce((a, b) => a + b, 0), seated = move.seated === true;
  if (!whole(us, least, most)) return null;
  if (d.clip === undefined) {
    const read = keysOf(d.keys, us);
    if (!read) return null;
    const { keys, touch } = read, left = leftOnly(keys);
    return { us, loop: d.loop === true, seated, keys: keys.map((k) => left ? toTheRight(k) : k), ...(touch ? { touch: left ? { ...touch, hand: 1 as const } : touch } : {}) };
  }
  const clip = OWN_LIMITS.clips.find((c) => c === d.clip);
  if (!clip || d.keys !== undefined || d.body !== 'stand' || (d.mode !== 'loop' && d.mode !== 'once')) return null;
  if (d.fit_us !== undefined && !(d.mode === 'once' && whole(d.fit_us, 1, us))) return null;
  return { us, loop: d.mode === 'loop', seated: false, clip: { clip, mode: d.mode, ...(d.fit_us !== undefined ? { fit_us: d.fit_us as number } : {}), body: 'stand' } };
}

/** Learns the movements of a definition, `full` its kind's full name and `moves` its section of that name. One known
 *  already stays: a full name holds the hash of its record. */
export function learnOwn(full: string, moves: unknown): void {
  if (!full.includes('@') || !isObj(moves)) return;
  for (const [name, move] of Object.entries(moves)) {
    const key = `${full}/${name}`;
    if (byName.has(key) || !/^[a-z][a-z0-9_]{0,39}$/.test(name)) continue;
    const d = drawnFrom(move);
    if (!d) continue;
    const kind = d.loop ? 'loop' : 'once', id = (d.loop ? OWN_LOOPS : OWN_ONCE)[taken[kind]];
    if (id === undefined) { console.warn(`${key} is not drawn: this page has drawn ${taken[kind]} other movements of worlds' own`); return; }
    taken[kind]++;
    byName.set(key, id); byId.set(id, d);
    for (const l of lists) if (l.which(d)) l.to.add(id);
  }
}

/** Whether a drawing is made with the right hand alone: it is drawn on the hand the world's record names. */
export const oneHanded = (d: OwnDrawing): boolean => !!d.keys?.every((k) => k.hands && !k.hands[0] && k.hands[1]);
