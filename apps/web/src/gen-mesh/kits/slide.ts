// #5766: a slide on a screen or board: an entry's text field (a board's `page`, a lecture's `slide`) shown on a text
// face (creator-kinds.ts `textFaces`). The words come from a Soul, so they are untrusted: plain text only, drawn with
// canvas fillText (never HTML), capped in length, control characters dropped; nothing in them is loaded or followed.
// The first line is the title, up to SLIDE_LIMITS.lines more lines below it, each a bullet. An empty field is a dark
// (or blank) face. #7902: a line longer than the face wraps at a word (its rows under its bullet), the body's lines
// share one size, and what does not fit at the smallest size ends in an ellipsis (`laySlide`).
import library from '../../../../../content/library/pictures.json' with { type: 'json' };

export const SLIDE_LIMITS = Object.freeze({ chars: 600, lines: 5, lineChars: 200, rows: 8, titleRows: 3, smallest: 14 });
/** `picture`: the id of a library picture the slide names (`picture: <id>`, #9129), drawn beside its words. */
export type Slide = { title: string; lines: string[]; picture?: string };

/** #9129: the most slides a deck holds, and the line that parts them. How a deck is read (this, what ends a line, how a
 *  line that names a picture starts) is content/library/pictures.json's `deck`, the one copy (#9218). */
export const DECK = Object.freeze({ slides: library.deck.slides, rule: library.deck.slides_part_at });
const escaped = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const LINES = new RegExp(`\\r\\n?|\\n|${escaped(library.deck.lines_part_at)}`);
const PICTURE = new RegExp(`^${escaped(library.deck.picture_line)}\\s*(\\S+)$`, 'i');
/** A deck's slides: the text's lines (a line ends at a line break or at `|`) parted at each line `---`, at most
 *  DECK.slides; a part with no words is no slide. A text without that line is one slide. */
export function deckSlides(words: string): string[] {
  const out: string[][] = [[]];
  for (const l of words.split(LINES)) { if (l.trim() === DECK.rule) out.push([]); else out[out.length - 1].push(l); }
  return out.map((b) => b.join('\n')).filter((b) => b.trim()).slice(0, DECK.slides);
}
/** The slide of a deck its thing shows: the `shown`th (1 the first; 0, or no number, shows the first too: a text put
 *  up whole by `show_slide`). Null stays null (words not here yet); none there (a count past the deck's end) is
 *  undefined, an empty face. */
export function deckSlide(held: string | null | undefined, shown: unknown): string | null | undefined {
  if (typeof held !== 'string') return held;
  const n = typeof shown === 'number' && shown >= 1 ? Math.floor(shown) : typeof shown === 'bigint' && shown >= 1n ? Number(shown) : 1;
  return deckSlides(held)[n - 1];
}

const cut = (s: string) => (s.length > SLIDE_LIMITS.lineChars ? `${s.slice(0, SLIDE_LIMITS.lineChars - 1).trimEnd()}…` : s);

/** A text field's words as a slide: its title and lines, capped; null when there is nothing to show. */
export function slideOf(words: unknown): Slide | null {
  if (typeof words !== 'string') return null;
  // A line ends at a line break or at `|`: a Soul's command line carries one line (`slide=Tides | Twice a day`).
  const lines = words.slice(0, SLIDE_LIMITS.chars).split(LINES)
    // control and format characters (bidi overrides, zero-width) are dropped; a tab is a space
    .map((l) => l.replace(/\t/g, ' ').replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g, '').replace(/\s+/g, ' ').trim())
    .filter(Boolean);
  // #9129: a line `picture: <id>` names one library picture (the first such line; it is no line of words). The id is
  // looked up in the library's list by whoever draws it: nothing typed here is ever loaded as an address.
  const named = lines.find((l) => PICTURE.test(l)), said = lines.filter((l) => !PICTURE.test(l));
  const picture = named ? PICTURE.exec(named)![1].toLowerCase() : undefined;
  if (!said.length && !picture) return null;
  return { title: cut(said[0] ?? ''), lines: said.slice(1, 1 + SLIDE_LIMITS.lines).map(cut), ...(picture ? { picture } : {}) };
}

/** How wide `text` is drawn at `px` in `weight` (the canvas's `measureText`; a stand-in in tests). */
export type Measure = (text: string, px: number, weight: string) => number;
/** A drawn row: its words, and whether it starts a line (its bullet) or carries one on. */
export type Row = { text: string; starts: boolean };
/** Where a slide's words go on a face `w` × `h` px: the title's rows at its size, the body's rows at one size, a row
 *  `step` apart; `indent` is how far a body row's words stand right of the bullet's column. */
export type Laid = { pad: number; title: { size: number; rows: string[] }; body: { size: number; step: number; indent: number; top: number; rows: Row[] } };

const FONT = (weight: string, px: number) => `${weight} ${px}px 'Helvetica Neue', Arial, sans-serif`;

const segmenter = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : null;
/** The whole characters of `s` as a reader sees them (a family, a flag, a letter with its accents is one). */
export const letters = (s: string): string[] => (segmenter ? Array.from(segmenter.segment(s), (x) => x.segment) : [...s]);

/** `text` broken into rows no wider than `width` at `px`, at its words; a word wider than a row alone is broken
 *  between its characters, each row's end found by halving. It stops once there are more than `most` rows. */
export function wrap(text: string, width: number, px: number, weight: string, measure: Measure, most = Infinity): string[] {
  const rows: string[] = [];
  let row = '';
  for (const word of text.split(' ').filter(Boolean)) {
    if (rows.length > most) break;
    const next = row ? `${row} ${word}` : word;
    if (measure(next, px, weight) <= width) { row = next; continue; }
    if (row) rows.push(row);
    row = word;
    if (measure(word, px, weight) <= width) continue;
    let rest = letters(word);
    const fits = (k: number) => measure(rest.slice(0, k).join(''), px, weight) <= width;
    while (rest.length > 1 && rows.length <= most) {
      let lo = 1, hi = 2; // `lo` characters go on the row (one always does), `hi` do not
      while (hi <= rest.length && fits(hi)) { lo = hi; hi *= 2; }
      hi = Math.min(hi, rest.length + 1);
      while (hi - lo > 1) { const k = (lo + hi) >> 1; if (fits(k)) lo = k; else hi = k; }
      if (lo >= rest.length) break;
      rows.push(rest.slice(0, lo).join(''));
      rest = rest.slice(lo);
    }
    row = rest.join('');
  }
  if (row) rows.push(row);
  return rows;
}

/** The last row ended with an ellipsis, as many characters dropped as it needs to stay within `width`. */
function ellipsis(text: string, width: number, px: number, weight: string, measure: Measure): string {
  let t = text.trimEnd();
  while (t && measure(`${t}…`, px, weight) > width) t = t.slice(0, -1).trimEnd();
  return `${t}…`;
}

/** The largest size from `largest` down to the smallest, in steps of 2 px, at which `lines` wrapped fit `rowsMost` rows
 *  of `lead` × size each within `height`; at the smallest size, the rows that fit, the last ended with an ellipsis.
 *  `width(px)` is a row's room at that size. */
function fitLines(lines: string[], o: { largest: number; height: number; rowsMost: number; lead: number; weight: string; width: (px: number) => number; measure: Measure }): { size: number; rows: Row[] } {
  const rowsAt = (px: number) => lines.flatMap((l) => wrap(l, o.width(px), px, o.weight, o.measure, o.rowsMost).map((text, i) => ({ text, starts: i === 0 })));
  const smallest = Math.min(SLIDE_LIMITS.smallest, o.largest);
  for (let px = o.largest; px > smallest; px -= 2) {
    const rows = rowsAt(px);
    if (rows.length <= o.rowsMost && rows.length * px * o.lead <= o.height) return { size: px, rows };
  }
  const rows = rowsAt(smallest), most = Math.max(1, Math.min(o.rowsMost, Math.floor(o.height / (smallest * o.lead))));
  if (rows.length <= most) return { size: smallest, rows };
  const kept = rows.slice(0, most), last = kept[most - 1];
  kept[most - 1] = { ...last, text: ellipsis(last.text, o.width(smallest), smallest, o.weight, o.measure) };
  return { size: smallest, rows: kept };
}

/** Where a slide's words go on a canvas `w` × `h` px (#7902): the title wraps, as large as fits (96 px alone, 76 px over
 *  lines), in at most SLIDE_LIMITS.titleRows rows over lines, or SLIDE_LIMITS.rows and the whole face alone; the body's lines share one size (at most 48 px), each wrapped at
 *  its words under its bullet, in at most SLIDE_LIMITS.rows rows; what does not fit at the smallest size ends in an
 *  ellipsis. */
export function laySlide(slide: Slide, w: number, h: number, measure: Measure): Laid {
  const pad = Math.round(w * 0.06), room = w - 2 * pad, many = slide.lines.length > 0;
  const titleLead = 1.15, bodyLead = 1 / 0.72;
  // alone, the title has the whole face: as many rows as the body would (#7902: a one-sentence event reads from afar)
  const title = fitLines([slide.title], { largest: many ? 76 : 96, height: many ? h * 0.34 : h - 2 * pad, rowsMost: many ? SLIDE_LIMITS.titleRows : SLIDE_LIMITS.rows,
    lead: titleLead, weight: '700', width: () => room, measure });
  const titleRows = title.rows.map((r) => r.text);
  const top = many ? pad + titleRows.length * title.size * titleLead + 36 : h;
  const height = Math.max(0, h - pad / 2 - top);
  const body = many
    ? fitLines(slide.lines, { largest: 48, height, rowsMost: SLIDE_LIMITS.rows, lead: bodyLead, weight: '500', width: (px) => room - px * 0.7, measure })
    : { size: 0, rows: [] };
  const step = body.rows.length ? Math.min(66, height / body.rows.length, body.size * bodyLead) : 0;
  return { pad, title: { size: title.size, rows: titleRows }, body: { size: body.size, step, indent: body.size * 0.7, top, rows: body.rows } };
}

type Face = { w: number; h: number; bg?: string; ink?: string; off?: string };

/** Draws a slide (or the empty face) on a canvas sized to the face as `laySlide` lays it: the title large across the
 *  top (centred when it is alone), a rule under it, the body's rows below, a bullet at each line's first. */
/** Where a slide's picture goes on a canvas `w` × `h` px (#9129): the right 42 % of the face, inside a margin, the
 *  picture whole and unstretched in the middle of it; the words keep the rest (`words` px wide). */
export function layPicture(w: number, h: number, pw: number, ph: number): { words: number; x: number; y: number; w: number; h: number } {
  const words = Math.round(w * 0.58), pad = Math.round(h * 0.07), bw = w - words - pad, bh = h - 2 * pad;
  const k = pw > 0 && ph > 0 ? Math.min(bw / pw, bh / ph) : 0, dw = pw * k, dh = ph * k;
  return { words, x: words + (bw - dw) / 2, y: pad + (bh - dh) / 2, w: dw, h: dh };
}

type Picture = { image: CanvasImageSource; w: number; h: number };
/** The most pixels per metre of a written face: at half a metre from the eye a screen 1080 px high shows about 2600. */
const PX_PER_M = 2600;
export function drawSlide(canvas: HTMLCanvasElement, slide: Slide | null, f: Face, picture?: Picture | null): void {
  const ch = 512, full = Math.max(256, Math.min(2048, Math.round(ch * (f.w / Math.max(f.h, 0.05)))));
  // An empty face is one colour: 4 px hold it. A written one gets no more px than can be told apart from close by.
  const k = Math.min(1, f.h * PX_PER_M / ch);
  canvas.width = slide ? Math.round(full * k) : 4; canvas.height = slide ? Math.round(ch * k) : 4;
  const placed = slide && picture ? layPicture(full, ch, picture.w, picture.h) : null, cw = placed ? placed.words : full;
  const g = canvas.getContext('2d');
  if (!g) return;
  if (slide && k < 1) g.scale(canvas.width / full, canvas.height / ch); // laid out as on the full canvas
  g.fillStyle = slide ? f.bg ?? '#f4f1e8' : f.off ?? '#101418';
  g.fillRect(0, 0, full, ch);
  if (!slide) return;
  if (placed && picture) g.drawImage(picture.image, placed.x, placed.y, placed.w, placed.h);
  if (!slide.title) return; // a picture alone
  const measure: Measure = (text, px, weight) => { g.font = FONT(weight, px); return g.measureText(text).width; };
  const laid = laySlide(slide, cw, ch, measure), { pad, title, body } = laid, many = slide.lines.length > 0;
  g.fillStyle = f.ink ?? '#1d2a3a'; g.textBaseline = 'alphabetic';
  g.font = FONT('700', title.size);
  g.textAlign = many ? 'left' : 'center';
  const titleStep = title.size * 1.15;
  // alone, the title's rows stand in the middle of the face; over lines, from the top
  const first = many ? pad + title.size : (ch - title.rows.length * titleStep) / 2 + title.size * 0.85;
  title.rows.forEach((r, i) => g.fillText(r, many ? pad : cw / 2, first + i * titleStep));
  if (!many) return;
  g.textAlign = 'left';
  g.fillRect(pad, body.top - 18, cw - 2 * pad, 5);
  g.font = FONT('500', body.size);
  body.rows.forEach((r, i) => {
    const y = body.top + body.step * (i + 1) - (body.step - body.size) / 2;
    if (r.starts) { g.beginPath(); g.arc(pad + body.size * 0.25, y - body.size * 0.33, body.size * 0.12, 0, Math.PI * 2); g.fill(); }
    g.fillText(r.text, pad + body.indent, y);
  });
}

// The words each thing's text faces show, and the faces drawn, by thing and field. A slide is not the thing's state (no
// def or rebuild follows it): CreatorKinds hands the words here and each face draws them again on its own canvas.
type Shown = { redraw: (slide: Slide | null) => void; dispose: () => void };
const words = new Map<string, string | null>();
const shown = new Map<string, Shown>();
const at = (entity: string, field: string) => `${entity}\u0000${field}`;

/** #12209: while one looks back, what faces showed at that moment: these come before today's, which are kept beside them. */
let then: ReadonlyMap<string, string | null> = new Map();
const held = (k: string) => (then.has(k) ? then.get(k) : words.get(k));

/** The words a thing's text field shows now (null: empty), as CreatorKinds last handed them, or at the moment looked back to. */
export const wordsOf = (entity: string, field: string): string | null => held(at(entity, field)) ?? null;
/** The same, but undefined when no words were ever handed for it: null is a face that is known to be empty. */
export const wordsHanded = (entity: string, field: string): string | null | undefined => held(at(entity, field));

/** A thing's text field as its node holds it (`texts[n]`, #5766): its words, null while they are unknown (the part's
 *  text file did not bring them: what was shown stays), or undefined when the field is empty. Its faces draw them. */
export function showText(entity: string, field: string, held: string | null | undefined): void {
  if (held !== null) showWords(entity, field, held ?? null);
}

/** A thing's text field's words changed (or were first read; null: empty): its faces draw them. */
export function showWords(entity: string, field: string, w: string | null): void {
  const k = at(entity, field);
  if (words.has(k) && words.get(k) === w) return;
  words.set(k, w);
  if (!then.has(k)) redrawn(k);
}
const redrawn = (k: string) => { for (const [key, s] of shown) if (key.startsWith(`${k}\u0000`)) s.redraw(slideOf(held(k) ?? null)); };

/** #12209: the words of the moment looked back to, `[thing, field, words]` (null: the face was off); none: the present. Faces
 *  whose words this changes draw them. */
export function showThen(said: readonly (readonly [string, string, string | null])[] = []): void {
  const was = then, next = new Map(said.map(([entity, field, w]) => [at(entity, field), w]));
  const changed = [...new Set([...was.keys(), ...next.keys()])].map((k) => [k, held(k) ?? null] as const);
  then = next;
  for (const [k, w] of changed) if ((held(k) ?? null) !== w) redrawn(k);
}

/** A face drawn for a thing's field (its `index`th): replaces the one that thing's last build drew there, which lets
 *  go of its picture. It draws the field's words now. */
export function faceShows(entity: string, field: string, index: number, s: Shown): void {
  const key = `${at(entity, field)}\u0000${index}`;
  const old = shown.get(key);
  if (old && old !== s) old.dispose();
  shown.set(key, s);
  s.redraw(slideOf(wordsOf(entity, field)));
}

/** The thing's last build drew no such face: the one before it lets go of its picture. */
export function faceGone(entity: string, field: string, index: number): void {
  const key = `${at(entity, field)}\u0000${index}`;
  shown.get(key)?.dispose(); shown.delete(key);
}

/** A thing left the part that is drawn: its faces let go of their pictures; its words stay, and its next build paints them again. */
export function letGoFaces(entity: string): void {
  const prefix = `${entity}\u0000`;
  for (const [k, s] of [...shown]) if (k.startsWith(prefix)) { shown.delete(k); s.dispose(); }
}

/** A thing left the world (the stream no longer holds it): its words go, and its faces let go of their pictures. */
export function forgetText(entity: string): void {
  const prefix = `${entity}\u0000`;
  for (const k of [...words.keys()]) if (k.startsWith(prefix)) words.delete(k);
  for (const [k, s] of [...shown]) if (k.startsWith(prefix)) { shown.delete(k); s.dispose(); }
}

/** The page left the world (or changed to another): every thing's words and faces go. */
export function forgetAllText(): void {
  for (const s of shown.values()) s.dispose();
  shown.clear(); words.clear(); then = new Map();
}

/** How many words and faces are kept (for tests: nothing outlives its thing or its world). */
export const textHeld = (): { words: number; faces: number } => ({ words: words.size, faces: shown.size });
