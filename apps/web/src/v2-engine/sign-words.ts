// #9330: a thing the page draws by an older library def shows the words and pictures its v2 entry keeps. The library's
// signs (gen-mesh/kits/sign.mesh.ts) read them from the def's own state: `text` (its lines), `title`, `maker` and
// `media` (a picture's address). An entry names its fields as it likes (a chalkboard's `words`, a signpost's
// `points_to`, a poster's `title` and `detail`), so without this a Soul's act was done and the board kept its printed
// words. No kind is named here: the rule reads the entry's public text fields and the def's state.
import { slideOf } from '../gen-mesh/kits/slide.ts';

type Json = Record<string, unknown>;
const obj = (v: unknown): Json | null => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : null);
/** What the page knows of an entry's words: its text fields for everyone, by name, and those a form of it writes. */
export type SignKind = { textFields?: Record<string, number>; written?: string[] };
/** The def a thing is drawn by, the parts read here. */
export type SignDef = { tags?: readonly string[]; state?: Record<string, { type: string }>; make?: unknown };

/** Whether a def has faces of its own that show words a Soul or a creator gives (creator-kinds.ts `textFaces`). A live
 *  board's lines (`board`, #8654: whose turn it is) are the page's own, made from the state the older models draw too. */
export const hasTextFaces = (def: SignDef | null | undefined): boolean => {
  const faces = obj(obj(def?.make)?.args)?.faces;
  return Array.isArray(faces) && faces.some((f) => obj(f)?.slide === true && obj(f)?.shows !== 'board');
};

/** Whether a def has words printed on one of its shapes (a town's welcome board): its drawing, not the thing's words, holds them. */
export const hasPrintedWords = (def: SignDef | null | undefined): boolean => {
  const shapes = obj(obj(def?.make)?.args)?.shapes;
  return Array.isArray(shapes) && shapes.some((s) => { const faces = obj(s)?.faces; return Array.isArray(faces) && faces.some((f) => !!obj(f)?.text); });
};

const OWN_PATH = /^\/[^/\\]/;
const lines = (w: string) => { const s = slideOf(w); return s ? [s.title, ...s.lines].filter(Boolean) : []; };
/** `rows` broken at their words into the at most six rows a sign draws, as long as makes the letters largest on the
 *  def's face (a sign draws each row on one line, as small as its longest needs). A list's short rows stay whole, and a
 *  signpost's arms (`line`) take a row each. */
function fitted(rows: string[], def: SignDef): string[] {
  const faces = (obj(obj(def.make)?.args)?.faces ?? []) as { w: number; h: number; line?: number }[], f = faces[0], all = rows.join(' ').length;
  if (!f || faces.some((x) => x.line !== undefined)) return rows;
  // a letter is about half as wide as it is high: this many to a row fill the face both ways
  const most = Math.max(rows.length > 1 ? 12 : 4, all / 5, 1.8 * Math.sqrt((all * f.w) / f.h));
  const out = rows.flatMap((l) => l.split(' ').reduce<string[]>((o, w) => { const n = o.length - 1; if (n >= 0 && o[n]!.length + w.length < most) o[n] += ` ${w}`; else o.push(w); return o; }, []));
  return out.length > 6 ? rows : out;
}
/** What a thing shows of the words of an entry it borrows from another kind (field 27): those an act writes. The
 *  rest it brought with it, and its own def has that already. */
export const borrowedSign = (kind: SignKind | null | undefined): SignKind | undefined => {
  const written = Object.entries(kind?.textFields ?? {}).filter(([name]) => kind!.written?.includes(name));
  return written.length ? { textFields: Object.fromEntries(written), written: kind!.written } : undefined;
};
/** The state library sign `def` draws the words of a thing by: `texts` are its node's (null: not here yet, so what is
 *  drawn, `was`, stays). `blank`: a field a Soul may write holds nothing, so neither the sign's printed words nor a
 *  stand-in for a picture are drawn.
 *  Null: the def is no sign, or the entry has no words. */
export function signState(def: SignDef | null | undefined, kind: SignKind | null | undefined, texts: Record<number, string | null> | undefined, was?: Json): Json | null {
  const names = Object.keys(kind?.textFields ?? {}), keys = def?.state ?? {};
  if (!names.length || !def?.tags?.includes('sign-text') || hasTextFaces(def)) return null;
  const has = (k: string) => keys[k]?.type === 'string', written = new Set(kind!.written ?? []);
  const held = (name: string) => texts?.[kind!.textFields![name]], out: Record<string, string | boolean> = {}, rest: string[] = [];
  let unknown = false;
  for (const name of names) {
    const w = held(name);
    if (w === null) unknown = true;
    if (name === 'picture' && has('media')) {
      if (w === null) continue;
      // every viewer's browser loads a picture's address, so of one an act can write only a path on this site is given;
      // any other words are drawn as words
      const loads = !written.has(name) || !w || OWN_PATH.test(w);
      out.media = loads ? w ?? '' : '';
      out.text = loads ? '' : w!; // whole, as it was saved: the canvas lays it out (gen-mesh/kits/work.ts)
      if (written.has(name)) out.blank = !w?.trim();
    } else if (name !== 'text' && has(name)) { if (w !== null) out[name] = w ?? ''; }
    else if (has('text')) rest.push(name);
  }
  if (rest.length && rest.every((name) => held(name) !== null)) {
    out.text = fitted(rest.flatMap((name) => lines(held(name) ?? '')), def).join('\n');
    if (rest.some((name) => written.has(name))) out.blank = !out.text;
  }
  return unknown ? { ...was, ...out } : out;
}
/** Whether a drawn thing's state says already what `signState` would (an absent key is an empty one). */
export const saysAlready = (state: Json | undefined, want: Json): boolean =>
  Object.entries(want).every(([k, v]) => (state?.[k] ?? (typeof v === 'string' ? '' : false)) === v);

type Box = { kind: string; at: number[]; size: number[]; tint: string; when?: string };
type LookDef = SignDef & { params?: Record<string, unknown>; palette?: Record<string, string> };
/** The shapes of a library model whose `when` names one of its parameters, each with whether `params` draw it and whether
 *  the model's own defaults do. */
const looks = (def: LookDef, params: Json | undefined) => ((obj(obj(def.make)?.args)?.shapes ?? []) as Box[]).map((s) => {
  const [key, value] = (s.when ?? '').split('='), of = obj(def.params?.[key!]), was = !of || of.default === value;
  return { s, was, now: of && params?.[key!] !== undefined ? params[key!] === value : was };
});
/** Whether a thing of the scene was given another of its library model's looks than the one it comes in (a wall board
 *  made a blackboard). An entry's own shape is one look, so such a thing keeps its model. */
export const otherLook = (def: LookDef | null | undefined, params: Json | undefined): boolean => !!def && looks(def, params).some((l) => l.was !== l.now);
/** The entry's faces on the panel of the look the thing has, in the panel's colour and in front of what is drawn on it
 *  (a corkboard's papers); null when a face finds no panel there. */
export function panelFaces(def: LookDef, params: Json | undefined, faces: readonly Json[]): Json[] | null {
  const front = (s: Box) => s.at[2]! + s.size[2]! / 2, out: Json[] = [];
  for (const f of faces as (Json & { at: number[]; w: number; h: number })[]) {
    // the boxes within 5 cm of the face, by how far each reaches past it: the front one that holds the face is the panel
    const near = looks(def, params).flatMap(({ s, now }) => (now && s.kind === 'box' && Math.abs(front(s) - f.at[2]!) < 0.05 ? [s] : []))
      .map((s) => ({ s, off: [f.w, f.h].map((w, i) => [Math.abs(s.at[i]! - f.at[i]!), s.size[i]!, w] as const) }))
      .filter((b) => b.off.every(([d, size, w]) => d < (size + w) / 2)).sort((a, b) => front(b.s) - front(a.s));
    const bg = def.palette?.[near.find((b) => b.off.every(([d, size, w]) => d < 0.1 && size >= 0.9 * w))?.s.tint ?? ''];
    if (!bg) return null;
    out.push({ ...f, at: [f.at[0], f.at[1], front(near[0]!.s) + 0.003], bg, off: bg, ink: parseInt(bg.slice(3, 5), 16) < 110 ? '#f2efe6' : '#1d2a3a' });
  }
  return out;
}
