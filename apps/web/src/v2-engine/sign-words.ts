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

type Box = { kind?: string; at?: number[]; size?: number[]; tint?: string; color?: string; when?: string };
type LookDef = SignDef & { params?: Record<string, unknown>; palette?: Record<string, string> };
const chosen = (def: LookDef, params: Json | undefined, key: string) => params?.[key] ?? obj(def.params?.[key])?.default;
const shapesOf = (def: LookDef) => (obj(obj(def.make)?.args)?.shapes ?? []) as Box[];
/** Whether a thing of the scene was given another of its library model's looks than the one it comes in (a wall board
 *  made a blackboard). An entry's own shape is one look, so such a thing keeps its model. */
export const otherLook = (def: LookDef | null | undefined, params: Json | undefined): boolean => !!def && shapesOf(def).some((s) => {
  const key = /^([\w-]+)=/.exec(s.when ?? '')?.[1];
  return key !== undefined && key in (def.params ?? {}) && chosen(def, params, key) !== chosen(def, undefined, key);
});
/** The entry's faces on the panel of the look the thing has, in the panel's colour and in front of what is drawn on it
 *  (a corkboard's papers); null when a face finds no panel there. */
export function panelFaces(def: LookDef, params: Json | undefined): (faces: readonly Json[]) => Json[] | null {
  const seen = shapesOf(def).filter((s) => s.kind === 'box' && s.at?.length === 3 && s.size?.length === 3 && (!s.when || String(chosen(def, params, s.when.split('=')[0]!)) === s.when.split('=')[1]));
  const front = (s: Box) => s.at![2]! + s.size![2]! / 2;
  return (faces) => {
    const out = faces.map((f) => {
      const at = f.at as number[], w = f.w as number, h = f.h as number;
      if (f.yaw || f.pitch) return null;
      const over = seen.filter((s) => Math.abs(front(s) - at[2]!) < 0.05 && Math.abs(s.at![0]! - at[0]!) < (s.size![0]! + w) / 2 && Math.abs(s.at![1]! - at[1]!) < (s.size![1]! + h) / 2);
      const panel = over.filter((s) => s.size![0]! >= 0.9 * w && s.size![1]! >= 0.9 * h && Math.hypot(s.at![0]! - at[0]!, s.at![1]! - at[1]!) < 0.1).sort((a, b) => front(b) - front(a))[0];
      const bg = panel && (panel.color ?? def.palette?.[panel.tint ?? '']);
      if (!bg || !/^#[0-9a-f]{6}$/i.test(bg)) return null;
      const [r, g, b] = [1, 3, 5].map((i) => parseInt(bg.slice(i, i + 2), 16)) as [number, number, number], dark = 0.3 * r + 0.59 * g + 0.11 * b < 110;
      return { ...f, at: [at[0], at[1], Math.max(...over.map(front)) + 0.003], bg, off: bg, ink: dark ? '#f2efe6' : '#1d2a3a' } as Json;
    });
    return out.every((f) => f) ? (out as Json[]) : null;
  };
}
