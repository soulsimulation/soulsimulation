// What a kind's entry has for a visitor's card (thing-facts.ts): its one line for people and the words fields that stand open
// to read. No imports: the build reads the content kinds by it (vite.config.ts), the page a creator's own kind.
type Json = Record<string, unknown>;
const obj = (v: unknown): Json | null => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : null);

/** A kind's line, and the words that stand open to read on a thing of it: the name its face's words are kept under
 *  (creator-kinds.ts `shown`; gen-mesh/kits/slide.ts `wordsOf`) and the number of its own words field, or 0 for none. */
export type KindCard = [card: string, ...words: [name: string, n: number][]];

/** What a look is tagged when its words are out to be read. A letter, a sealed letter or a closed book is none of these: its
 *  words are in the stream, but nobody who looks at it sees them, so the card does not say them. */
const OPEN = new Set(['sign', 'signage', 'sign-text', 'board', 'notice', 'note', 'poster', 'page']);

/** Whether a look with these tags is one of them. */
export const isSign = (tags: unknown): boolean => Array.isArray(tags) && tags.some((t) => OPEN.has(String(t)));

/** What the build keeps of a content kind's entry for the card (vite.config.ts `kindBounds`), or null: no line and no words.
 *  The line is the entry's own (`card.text` names it among its words). */
export function kindCard(entry: unknown): KindCard | null {
  const e = obj(entry), line = obj(e?.text)?.[String(obj(e?.card)?.text ?? 'card')], card = typeof line === 'string' ? line.trim() : '';
  const shape = obj(obj(e?.looks)?.shape), faces = Array.isArray(shape?.faces) ? shape.faces : [], state = obj(e?.state) ?? {}, words = new Map<string, number>();
  const field = (k: unknown) => { const f = typeof k === 'string' ? obj(state[k]) : null; return f?.type === 'text' && typeof f.n === 'number' && obj(f.audience)?.rule === 'everyone' ? f.n : 0; };
  // a face shows a field, one slide of it, what the thing it follows says (else its own), or a live board's lines
  for (const f of faces) {
    const shows = obj(f)?.shows, s = obj(shows);
    if (s && obj(s.board)) words.set('board', 0);
    else if (s && typeof s.link === 'string') words.set(`${s.link}.${String(s.field)}`, field(s.else));
    else { const k = s ? s.field : shows, n = field(k); if (n) words.set(String(k), n); }
  }
  // a sign with no face says all its words fields; one with faces says what they show, and keeps the rest (a quiz's answer)
  if (!faces.length && isSign(shape?.tags)) for (const k of Object.keys(state)) { const n = field(k); if (n) words.set(k, n); }
  return card || words.size ? [card, ...words] : null;
}
