// #9129: a deck as a Soul prepares it, read ahead of sending. The world keeps a deck's words by reference and never
// reads them, so it cannot count the slides or check a picture's id: the speaker states the count (`slides=<n>`), and
// this reads the same text the page will draw and names what is wrong with it. The page's copy of the split is
// apps/web/src/gen-mesh/kits/slide.ts (`deckSlides`, `slideOf`); deck.test.mjs holds the two to the same slides.
//
//   node tools/entry/deck.mjs <file with the deck's text> [stated count]
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';

const LIBRARY = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/library/pictures.json', import.meta.url)), 'utf8'));
/** How a deck is read (the library file's `deck`): the most slides, the line between two, the most bytes. */
export const DECK = Object.freeze({slides: LIBRARY.deck.slides, rule: LIBRARY.deck.slides_part_at, bytes: LIBRARY.deck.bytes});
const escaped = s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const PICTURE = new RegExp(`^${escaped(LIBRARY.deck.picture_line)}\\s*(\\S+)$`, 'i'), LINES = [/\r\n?/, /\n/, LIBRARY.deck.lines_part_at];
const linesOf = text => LINES.reduce((ls, by) => ls.flatMap(l => l.split(by)), [text]);

/** The ids of content/library/pictures.json. */
export const pictureIds = () => LIBRARY.pictures.map(r => r.id);

/** A deck's text read: its slides (`title`, `lines`, `picture`: the id as the list has it), and what is refused, each by
 *  name: `deck.empty`, `deck.too-long` (over the bytes a text may have), `deck.too-many-slides`, `deck.count-differs`
 *  (the stated count is not the number of slides), `deck.picture-unknown` (an id that is no row of the picture list),
 *  `deck.picture-twice` (a slide names one picture). */
export function readDeck(text, {stated, pictures = pictureIds()} = {}) {
  const refused = [], no = (name, slide, detail) => refused.push({name, ...(slide ? {slide} : {}), detail});
  const parts = [[]];
  for (const l of linesOf(String(text))) { if (l.trim() === DECK.rule) parts.push([]); else parts[parts.length - 1].push(l.replace(/\s+/g, ' ').trim()); }
  const blocks = parts.map(b => b.filter(Boolean)).filter(b => b.length);
  if (!blocks.length) no('deck.empty', 0, 'no slide has words');
  if (Buffer.byteLength(String(text)) > DECK.bytes) no('deck.too-long', 0, `${Buffer.byteLength(String(text))} bytes; a text holds at most ${DECK.bytes}`);
  if (blocks.length > DECK.slides) no('deck.too-many-slides', 0, `${blocks.length} slides; a deck holds at most ${DECK.slides}`);
  if (stated !== undefined && stated !== blocks.length) no('deck.count-differs', 0, `slides=${stated} is stated; the text has ${blocks.length}`);
  const slides = blocks.map((b, i) => {
    const named = b.filter(l => PICTURE.test(l)).map(l => PICTURE.exec(l)[1].toLowerCase()), said = b.filter(l => !PICTURE.test(l));
    if (named.length > 1) no('deck.picture-twice', i + 1, `slide ${i + 1} names ${named.length} pictures; one is drawn`);
    const id = named[0] === undefined ? undefined : pictures.find(p => p === named[0] || p === `picture:${named[0]}`);
    if (named[0] !== undefined && !id) no('deck.picture-unknown', i + 1, `slide ${i + 1} names picture "${named[0]}", which is no row of content/library/pictures.json (${pictures.join(', ')})`);
    return {title: said[0] ?? '', lines: said.slice(1), ...(id ? {picture: id} : {})};
  });
  return {slides, refused};
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const [file, stated] = process.argv.slice(2);
  if (!file) { console.error('usage: node tools/entry/deck.mjs <file with the deck\'s text> [stated count]'); process.exit(2); }
  const out = readDeck(readFileSync(file, 'utf8'), stated === undefined ? {} : {stated: Number(stated)});
  console.log(JSON.stringify({slides: out.slides.length, pictures: out.slides.map(s => s.picture ?? null), refused: out.refused}, null, 2));
  process.exit(out.refused.length ? 1 : 0);
}
