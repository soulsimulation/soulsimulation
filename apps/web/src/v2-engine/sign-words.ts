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

const OWN_PATH = /^\/[^/\\]/;
const lines = (w: string) => { const s = slideOf(w); return s ? [s.title, ...s.lines].filter(Boolean) : []; };
/** `rows` broken at their words into the at most six rows a sign draws, where that makes the letters larger on the def's
 *  face (a sign draws each row on one line, as small as its longest needs). A list's short rows stay whole, and a
 *  signpost's arms (`line`) take a row each. */
function fitted(rows: string[], def: SignDef): string[] {
  const faces = (obj(obj(def.make)?.args)?.faces ?? []) as { w?: number; h?: number; line?: number }[], f = faces[0];
  if (!f?.w || !f.h || !rows.length || faces.some((x) => x.line !== undefined)) return rows;
  const size = (r: string[]) => Math.min((f.h! * 0.8) / r.length, (f.w! * 0.9) / (0.5 * Math.max(...r.map((l) => l.length))));
  let best = rows;
  for (let most = Math.max(...rows.map((l) => l.length)) - 1; most >= (rows.length > 1 ? 10 : 4); most--) {
    const at = rows.flatMap((l) => l.split(' ').reduce<string[]>((o, w) => { const last = o.at(-1); if (last !== undefined && last.length + 1 + w.length <= most) o[o.length - 1] = `${last} ${w}`; else o.push(w); return o; }, []));
    if (at.length <= 6 && size(at) > 1.1 * size(best)) best = at;
  }
  return best;
}
/** The state library sign `def` draws the words of a thing by: `texts` are its node's (null: not here yet, so what is
 *  drawn, `was`, stays). `blank`: a field a Soul may write holds nothing, so the sign's printed words are not drawn either.
 *  Null: the def is no sign, or the entry has no words for it. */
export function signState(def: SignDef | null | undefined, kind: SignKind | null | undefined, texts: Record<number, string | null> | undefined, was?: Json): Record<string, string | boolean> | null {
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
      const loads = !written.has(name) || OWN_PATH.test(w ?? '');
      out.media = loads ? w ?? '' : '';
      out.text = loads ? '' : fitted(lines(w ?? ''), def).join('\n');
    } else if (name !== 'text' && has(name)) { if (w !== null) out[name] = w ?? ''; }
    else if (has('text')) rest.push(name);
  }
  if (rest.length && rest.every((name) => held(name) !== null)) {
    out.text = fitted(rest.flatMap((name) => lines(held(name) ?? '')), def).join('\n');
    if (rest.some((name) => written.has(name))) out.blank = !out.text;
  }
  if (unknown) for (const k of ['text', 'title', 'maker', 'media', 'blank']) { const v = was?.[k]; if (!(k in out) && (typeof v === 'string' || typeof v === 'boolean')) out[k] = v; }
  return Object.keys(out).length ? out : null;
}
/** Whether a drawn thing's state says already what `signState` would (an absent key is an empty one). */
export const saysAlready = (state: Json | undefined, want: Record<string, string | boolean>): boolean =>
  Object.entries(want).every(([k, v]) => (state?.[k] ?? (typeof v === 'string' ? '' : false)) === v);
