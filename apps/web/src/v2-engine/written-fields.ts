// #9330: which of an entry's text fields its acts write. Its own module with no imports: the build reads it too
// (vite.config.ts, for the looks file).
type Json = Record<string, unknown>;
const obj = (v: unknown): Json | null => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : null);
/** The entry's text fields that a form of it writes with a word the actor gives (`written`, where the build's looks file
 *  has named them already). */
export function writtenFields(entry: Json): string[] {
  if (Array.isArray(entry.written)) return entry.written.filter((x): x is string => typeof x === 'string');
  const state = obj(entry.state) ?? {}, out = new Set<string>();
  for (const f of Object.values(obj(entry.forms) ?? {})) {
    const effects = obj(f)?.effects;
    for (const e of Array.isArray(effects) ? effects : []) {
      const x = obj(e), field = x?.field;
      if (x?.change === 'set' && typeof field === 'string' && obj(state[field])?.type === 'text' && obj(x.to)?.arg !== undefined) out.add(field);
    }
  }
  return [...out];
}
