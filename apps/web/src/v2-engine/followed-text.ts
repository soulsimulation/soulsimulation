// #9130: what a face that follows another thing shows. A face may show a text field of the thing at the end of its own
// thing's link (`shows: {"link", "field", "else"}`, docs/soul-actions/entry-format.md "faces"): a foyer screen follows a
// talk, a wall display a scoreboard. Nothing is copied in the world: the words are kept once, on the source. The page
// resolves the link in the stream it was given, so it can never draw what that stream withholds: a source put away in
// a closed container, or a field that is not for everyone, is not in the public stream, and neither is a link to it.
// The stream lists a link at both its ends and does not say which end follows (stream/public.rs), so the page reads
// no direction: a display with words of its own draws those (the world holds none while it follows: format.mjs
// `kind.face-own-while-linked`), and one without draws the words of the one linked thing that has some. So one hop only:
// a display that follows a following display finds no words there, and a loop finds none anywhere.

import type { StateDef } from './source/kinds-state.ts';
import { deckSlide } from '../gen-mesh/kits/slide.ts';
import { boardWords, type Board } from './board-words.ts';

/** A following face: the key its words are kept under (`<link>.<field>`), the link, the source's field, and the number
 *  of the display's own text field it shows while it follows nothing (none: off). */
export type Follow = { key: string; link: string; field: string; else?: number };
/** What the page knows of a kind for this: its text fields by name, and its following faces. */
/** `written` (#9330): the text fields a form of the kind writes (sign-words.ts). */
/** `decks` (#9129): each text field that holds a deck, by its number, with the number of the int field that says which
 *  slide is shown: a face that follows the field draws that slide, as the source's own face does. */
export type FollowKind = { textFields?: Record<string, number>; written?: string[]; follows?: Follow[]; decks?: Record<number, number>; board?: Board;
  /** #9293: the list field its shape lays out: the field, and which of a record's values is its cell and which its look. */
  laid?: { field: StateDef; cell: string; look: string } };
type NodeLike = { id: string; kind: string; links?: [string, string][]; texts?: Record<number, string | null>; fields?: Record<number, unknown>; gone?: true };

/** Why a following face is off, or what it shows: `shown` (a linked thing's words), `display.own` (its own, with a link
 *  at it: it is followed, or was tied without clearing). */
export type FollowedWhy = 'shown' | 'display.own' | 'display.unlinked' | 'display.source-not-seen' | 'display.source-follows' | 'display.no-such-field' | 'display.source-empty' | 'display.link-unclear';
/** `words` as a node holds a text (slide.ts `showText`): the words, null while unknown (what is drawn stays), undefined
 *  when there are none (the face is off). */
export type Followed = { words: string | null | undefined; why: FollowedWhy; source?: string };

/** The link type a kind's own link has on the stream: its namespace and the link's name (`eden:follows`). */
const linkType = (kind: string, link: string) => `${kind.split('@')[0].split(':')[0]}:${link}`;
const ends = (n: NodeLike, type: string) => (n.links ?? []).filter(([t]) => t === type).map(([, o]) => o);

/** What display `n`'s following face `f` shows now, from the nodes the stream holds (`nodeOf`) and their kinds (`kindOf`). */
export function followedText(n: NodeLike, f: Follow, nodeOf: (id: string) => NodeLike | undefined, kindOf: (kind: string) => FollowKind | null | undefined, nameOf: (end: string) => string | null = () => null): Followed {
  const linked = ends(n, linkType(n.kind, f.link)), own = f.else === undefined ? undefined : n.texts?.[f.else];
  // no link this viewer is shown: its own words. The world holds none while it follows, so a viewer the source is
  // hidden from sees it off, as one for whom the source is empty
  if (!linked.length) return { words: own, why: 'display.unlinked' };
  // words of its own (null: held, their text not here yet): it is not the end that follows
  if (own !== undefined) return { words: own, why: 'display.own' };
  let seen = 0, named = 0, follows: string | undefined;
  const having: { id: string; words: string | null }[] = [];
  for (const id of linked) {
    const source = nodeOf(id);
    if (!source || source.gone) continue; // not in this stream: put away in a closed container, or removed
    seen++;
    const kind = kindOf(source.kind), k = kind?.textFields?.[f.field];
    // #8654: a display that follows field `board` of a thing whose entry declares a board draws that board
    if (k === undefined && f.field === 'board' && kind?.board) { named++; const words = boardWords(source, kind.board, nameOf); if (words !== undefined) having.push({ id, words }); continue; }
    if (k === undefined) continue;
    named++;
    const slide = kind?.decks?.[k], words = slide === undefined ? source.texts?.[k] : deckSlide(source.texts?.[k], source.fields?.[slide]);
    if (words !== undefined) having.push({ id, words });
    // empty, and tied to another thing through a following face of its own: it follows, and is not read through
    else if (kind?.follows?.some((g) => ends(source, linkType(source.kind, g.link)).some((o) => o !== n.id))) follows = id;
  }
  if (having.length === 1) return { words: having[0].words, why: 'shown', source: having[0].id };
  if (having.length > 1) return { words: undefined, why: 'display.link-unclear' };
  if (!seen) return { words: undefined, why: 'display.source-not-seen' };
  if (!named) return { words: undefined, why: 'display.no-such-field', source: linked[0] };
  return follows ? { words: undefined, why: 'display.source-follows', source: follows } : { words: undefined, why: 'display.source-empty', source: linked[0] };
}
