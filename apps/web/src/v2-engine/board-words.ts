// #8654: a live board. A face may draw whose turn it is, rows of label and number, and a list of a link's holders
// from a template its entry declares (`shows: {"board": {...}}`, docs/soul-actions/entry-format.md "faces"). The page
// reads only what its stream holds of the thing: its links and its plain fields, each for everyone by the entry check
// (`kind.board-not-public`), and the names the stream gives the holders' bodies. The words made here are drawn by the
// same drawing as any slide (slide.ts): a title, then lines. No kind is named here: the template says what is read.

/** A board as the page reads it from an entry: links by name, fields by number, words already looked up in the
 *  entry's text table. */
export type Board = {
  turn?: { link?: string; field?: number; dflt?: string; says: string; when?: { field: number; dflt: string; is: string } };
  idle?: string;
  rows: { label: string; field: number; dflt: number }[];
  list?: { label: string; link: string };
};
type Json = Record<string, unknown>;
const obj = (v: unknown): Json | null => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Json) : null);
const plain = (v: unknown) => String(v).split(':').pop()!.split('@')[0];

/** The board an entry's faces declare, or null: none, or one the entry check would refuse (a field or link that is
 *  not for everyone is never read). */
export function boardOf(entry: Json): Board | null {
  const faces = obj(obj(entry.looks)?.shape)?.faces, state = obj(entry.state) ?? {}, links = obj(entry.links) ?? {}, text = obj(entry.text) ?? {};
  const b = (Array.isArray(faces) ? faces : []).map((f) => obj(obj(obj(f)?.shows)?.board)).find(Boolean);
  if (!b) return null;
  const open = (x: Json | null) => !!x && obj(x.audience)?.rule === 'everyone';
  const word = (k: unknown) => (typeof k === 'string' && typeof text[k] === 'string' ? (text[k] as string) : null);
  const link = (k: unknown) => (typeof k === 'string' && open(obj(links[k])) ? k : null);
  const field = (k: unknown, type: string) => { const f = typeof k === 'string' ? obj(state[k]) : null; return f && open(f) && f.type === type && typeof f.n === 'number' ? f : null; };
  const out: Board = { rows: [] };
  const t = obj(b.turn), says = word(t?.says);
  if (t && says) {
    const l = link(t.link), f = field(t.field, 'enum'), w = obj(t.while), wf = w ? field(w.field, 'enum') : null;
    const when = wf && typeof w!.is === 'string' ? { field: wf.n as number, dflt: String(wf.default), is: w!.is } : undefined;
    if (l && obj(links[l])!.most === 1) out.turn = { link: l, says, ...(when ? { when } : {}) };
    else if (f && Array.isArray(f.values) && f.values.every((v) => link(v))) out.turn = { field: f.n as number, dflt: String(f.default), says, ...(when ? { when } : {}) };
    if (w && !when) delete out.turn; // a condition that cannot be read: no turn, rather than one always drawn
  }
  const idle = word(b.idle); if (idle) out.idle = idle;
  for (const r of Array.isArray(b.rows) ? b.rows.slice(0, 4) : []) {
    const f = field(obj(r)?.field, 'int'), label = word(obj(r)?.says);
    if (f && label) out.rows.push({ label, field: f.n as number, dflt: typeof f.default === 'number' ? f.default : 0 });
  }
  const list = obj(b.list), ll = link(list?.link), label = word(list?.says);
  if (ll && label) out.list = { label, link: ll };
  return out.turn || out.rows.length || out.list ? out : null;
}

type NodeLike = { kind: string; links?: [string, string][]; fields?: Record<number, unknown> };
/** A name as it is drawn in a line: no line break, no `|` (which ends a slide's line), no `▸` (the board's own mark
 *  of the turn), at most 40 whole characters, cut with an ellipsis. */
const drawn = (name: string) => { const c = [...name.replace(/[\r\n|▸]+/g, ' ').replace(/\s+/g, ' ').trim()]; return c.length > 40 ? `${c.slice(0, 39).join('').trimEnd()}…` : c.join(''); };

/** The words a board draws for thing `n` now: a title (whose turn, or the idle words) and its lines; undefined when
 *  there is nothing to draw (the face is off). `nameOf`: the name of the holder at a link's other end, as the page
 *  names its body (null: this viewer's stream holds no body of it; such a holder is not named). The idle words are
 *  drawn only when nobody has the turn: a turn whose holder cannot be named draws the rows with no title. */
export function boardWords(n: NodeLike, b: Board, nameOf: (end: string) => string | null): string | undefined {
  const type = (link: string) => `${n.kind.split('@')[0].split(':')[0]}:${link}`;
  const holders = (link: string) => (n.links ?? []).filter(([t]) => t.split('@')[0] === type(link)).map(([, o]) => o);
  const named = (link: string) => holders(link).map(nameOf).filter((x): x is string => !!x).map(drawn).filter(Boolean);
  const value = (f: number, dflt: string) => plain(n.fields?.[f] ?? dflt);
  let title = b.idle ?? '', turn: string | undefined;
  if (b.turn && (!b.turn.when || value(b.turn.when.field, b.turn.when.dflt) === b.turn.when.is)) {
    const link = b.turn.link ?? value(b.turn.field!, b.turn.dflt!), at = holders(link);
    // the name is put in as it is: a `$&` in it is no command to `replace`
    if (at.length === 1) { turn = at[0]; const name = named(link)[0]; title = name ? b.turn.says.replace('{name}', () => name) : ''; }
    else if (at.length) title = '';
  }
  const lines = b.rows.map((r) => { const v = n.fields?.[r.field]; return `${r.label}: ${typeof v === 'number' || typeof v === 'bigint' ? v : r.dflt}`; });
  if (b.list) {
    const names = holders(b.list.link).map((o) => { const name = nameOf(o); return name ? `${o === turn ? '▸ ' : ''}${drawn(name)}` : null; }).filter(Boolean);
    if (names.length) lines.push(`${b.list.label}: ${names.join(', ')}`);
  }
  // no title: the rows alone (a slide's first line is drawn at its head, slide.ts `slideOf`); nothing at all: off
  if (!title) return lines.length ? lines.join('\n') : undefined;
  return [title, ...lines].join('\n');
}
