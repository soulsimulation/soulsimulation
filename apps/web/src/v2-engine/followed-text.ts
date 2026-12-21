// #9130: what a face that follows another thing shows. A face may show a text field of the thing at the end of its own
// thing's link (`shows: {"link", "field", "else"}`, docs/soul-actions/entry-format.md "faces"): a foyer screen follows a
// talk, a wall display a scoreboard. Nothing is copied in the world: the words are kept once, on the source. The page
// resolves the link in the stream it was given, so it can never draw what that stream withholds: a source put away in
// a closed container, or a field that is not for everyone, is not in the public stream, and neither is a link to it.
// One hop only: a source that itself follows something shows nothing through its follower (no chains, no loops).

/** A following face: the key its words are kept under (`<link>.<field>`), the link, the source's field, and the number
 *  of the display's own text field it shows while it follows nothing (none: off). */
export type Follow = { key: string; link: string; field: string; else?: number };
/** What the page knows of a kind for this: its text fields by name, and its following faces. */
export type FollowKind = { textFields?: Record<string, number>; follows?: Follow[] };
type NodeLike = { id: string; kind: string; links?: [string, string][]; texts?: Record<number, string | null>; gone?: true };

/** Why a following face is off, or `shown`. */
export type FollowedWhy = 'shown' | 'display.unlinked' | 'display.source-not-seen' | 'display.source-follows' | 'display.no-such-field' | 'display.source-empty';
/** `words` as a node holds a text (slide.ts `showText`): the words, null while unknown (what is drawn stays), undefined
 *  when there are none (the face is off). */
export type Followed = { words: string | null | undefined; why: FollowedWhy; source?: string };

/** The link type a kind's own link has on the stream: its namespace and the link's name (`eden:follows`). */
const linkType = (kind: string, link: string) => `${kind.split('@')[0].split(':')[0]}:${link}`;
const ended = (n: NodeLike, type: string) => n.links?.find(([t]) => t === type)?.[1];

/** What display `n`'s following face `f` shows now, from the nodes the stream holds (`nodeOf`) and their kinds (`kindOf`). */
export function followedText(n: NodeLike, f: Follow, nodeOf: (id: string) => NodeLike | undefined, kindOf: (kind: string) => FollowKind | null | undefined): Followed {
  const to = ended(n, linkType(n.kind, f.link));
  // it follows nothing this viewer is shown: its own words, which the world never holds while it follows (format.mjs
  // `kind.face-own-while-linked`), so a viewer the source is hidden from sees it off, as one for whom it is empty
  if (to === undefined) return { words: f.else === undefined ? undefined : n.texts?.[f.else], why: 'display.unlinked' };
  const source = nodeOf(to);
  if (!source || source.gone) return { words: undefined, why: 'display.source-not-seen' };
  const kind = kindOf(source.kind);
  // one hop: a source that follows something itself is not read through
  if (kind?.follows?.some((g) => ended(source, linkType(source.kind, g.link)) !== undefined)) return { words: undefined, why: 'display.source-follows', source: to };
  const k = kind?.textFields?.[f.field];
  if (k === undefined) return { words: undefined, why: 'display.no-such-field', source: to };
  const words = source.texts?.[k];
  return { words, why: words === undefined ? 'display.source-empty' : 'shown', source: to };
}
