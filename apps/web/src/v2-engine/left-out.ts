// The page reads the build's shortened copy of a kind's entry (vite.config.ts `kindBounds`). What the copy leaves out reads as "it has
// none", so a boat stood still, a wheel did not turn and a chime was silent, without a word, while every test on whole entries passed. In
// the tests and in a development build (`vite build --mode development`) such a read says the kind and the field. Nothing of this is in
// the shipped page: only kind-entries.ts asks for it, and only there.
type Json = Record<string, unknown>;
const isObj = (v: unknown): v is Json => !!v && typeof v === 'object' && !Array.isArray(v);

/** The fields of `whole` that `copy` has not, each by its way in (`ride.seats`), the outermost only. */
export function leftOut(whole: Json, copy: Json, path = ''): string[] {
  return Object.keys(whole).flatMap((k) => { const a = whole[k], b = copy[k]; return b === undefined ? [path + k] : isObj(a) && isObj(b) ? leftOut(a, b, `${path}${k}.`) : []; });
}

/** `copy` with what it has left out of `whole`, by name (`left`). A point it has not stands in it by its role alone: who looks for points
 *  of another role passes it by, and who asks where it is asks for something left out. */
export function withLeft(whole: Json, copy: Json): Json {
  const roles = isObj(whole.points) ? { points: { ...Object.fromEntries(Object.entries(whole.points).map(([k, p]) => [k, { role: (p as Json).role }])), ...copy.points as Json | undefined } } : {};
  const with_ = { ...copy, ...roles }; return { ...with_, left: leftOut(whole, with_) };
}

/** `copy`, telling `asked` of each field read by its name that it has left out (`left`). Going through what it has (`Object.entries`) says
 *  nothing: that the answers are the same is vite.test.ts's to compare. */
export function loudCopy<T extends object>(copy: T, left: readonly string[], asked: (field: string) => void, path = ''): T {
  const gone = new Set(left);
  return new Proxy(copy, { get(o, k, r) {
    const v = Reflect.get(o, k, r); if (typeof k !== 'string') return v;
    if (gone.has(path + k)) asked(path + k);
    return isObj(v) ? loudCopy(v, left, asked, `${path}${k}.`) : v;
  } });
}

/** What the drawing (creator-kinds.ts `kindDef`) asks every entry, to do without where there is none. Its whole answer is compared for every
 *  kind in vite.test.ts, so these are no loss; any other field it asks for is. `ground`: the page has it by kind (`KIND_COVER`). */
export const DRAWING_ASKS: readonly string[] = ['text', 'forms', 'slots', 'links', 'points', 'looks.model', 'geometry.parts', 'ground'];
export const ofDrawing = (field: string): boolean => DRAWING_ASKS.includes(field) || /^(text|points)\./.test(field);

/** Every entry marked by `marked` is read loud from now on; `say` is told once of each kind and field. A development build's page. */
export function hearLeftOut(say: (line: string) => void): void {
  const parse = JSON.parse, said = new Set<string>();
  JSON.parse = (text: string, reviver?: Parameters<typeof parse>[1]) => {
    const v = parse(text, reviver); if (!isObj(v) || v.loud !== true || !Array.isArray(v.left)) return v;
    const asked = new Set<string>(); let drawn = false; const { loud: _l, left, ...copy } = v;
    // the drawing is told from the other readers by what only it asks for, the shape: so it is judged once it has asked
    queueMicrotask(() => { for (const f of asked) { const line = `${String(v.kind)}: "${f}" is read, and the build's copy of its entry has left it out (vite.config.ts kindBounds)`;
      if ((drawn && ofDrawing(f)) || said.has(line)) continue; said.add(line); say(line); } });
    return loudCopy(copy, ['looks.shape', ...left as string[]], (f) => { if (f === 'looks.shape') drawn = true; else asked.add(f); });
  };
}

/** The entries for the readers beside the drawing, each marked to be read loud. */
export function marked(entries: ReadonlyMap<string, Uint8Array>): Map<string, Uint8Array> {
  return new Map([...entries].map(([k, b]) => [k, new TextEncoder().encode(JSON.stringify({ ...JSON.parse(new TextDecoder().decode(b)) as Json, loud: true }))]));
}
