// #5766: a slide's words are untrusted plain text: capped, control characters dropped, first line the title.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import library from '../../../../../content/library/pictures.json' with { type: 'json' };
import { DECK, SLIDE_LIMITS, deckSlide, deckSlides, layPicture, faceShows, forgetAllText, forgetText, laySlide, showText, slideOf, textHeld, wordsOf, wrap, type Measure, type Slide } from './slide.ts';

test('a slide is a title and up to five short lines of plain text; nothing is a slide when empty', () => {
  assert.equal(slideOf(null), null);
  assert.equal(slideOf(42), null);
  assert.equal(slideOf(' \n\t \n'), null);
  assert.deepEqual(slideOf('Tides\n\nTwice a day\r\nThe moon pulls'), { title: 'Tides', lines: ['Twice a day', 'The moon pulls'] });
  assert.deepEqual(slideOf('Tides | Twice a day || The moon pulls'), { title: 'Tides', lines: ['Twice a day', 'The moon pulls'] });
  const many = slideOf(['Title', 'a', 'b', 'c', 'd', 'e', 'f', 'g'].join('\n'))!;
  assert.equal(many.lines.length, SLIDE_LIMITS.lines);
  const long = slideOf('x'.repeat(SLIDE_LIMITS.lineChars + 50))!;
  assert.equal(long.title.length, SLIDE_LIMITS.lineChars);
  assert.ok(long.title.endsWith('…'));
  assert.equal(slideOf('y\n'.repeat(1000))!.lines.length, SLIDE_LIMITS.lines, 'a huge text is cut before it is split');
});

test('markup and control characters are drawn as text or dropped, never read', () => {
  const s = slideOf('<img src=x onerror=alert(1)>\n<a href="https://example.com">link</a>‮evil\u0007​')!;
  assert.equal(s.title, '<img src=x onerror=alert(1)>', 'drawn as written: canvas text, never HTML');
  assert.deepEqual(s.lines, ['<a href="https://example.com">link</a>evil']);
});

test('a face draws its field\'s words at once, keeps them while a reference\'s words are unknown, and goes dark when cleared', () => {
  const seen: (Slide | null)[] = [];
  let disposed = 0;
  faceShows('e1', 'slide', 0, { redraw: (s) => seen.push(s), dispose: () => disposed++ });
  assert.deepEqual(seen, [null], 'dark before any words');
  showText('e1', 'slide', 'Hello\nWorld');
  assert.deepEqual(seen.at(-1), { title: 'Hello', lines: ['World'] });
  showText('e1', 'slide', null);
  assert.equal(seen.length, 2, 'words not yet read: what was shown stays');
  assert.equal(wordsOf('e1', 'slide'), 'Hello\nWorld');
  showText('e1', 'slide', 'Hello\nWorld');
  assert.equal(seen.length, 2, 'the same words draw nothing again');
  showText('e1', 'other', 'x');
  assert.equal(seen.length, 2, 'another field is not this face\'s');
  showText('e1', 'slide', undefined);
  assert.equal(seen.at(-1), null, 'cleared');
  faceShows('e1', 'slide', 0, { redraw: () => {}, dispose: () => disposed++ });
  assert.equal(disposed, 1, 'a rebuilt thing\'s face lets go of the old picture');
});

test('a thing that leaves, or a world the page leaves, takes its words and faces with it', () => {
  forgetAllText();
  let disposed = 0;
  const face = { redraw: () => {}, dispose: () => disposed++ };
  faceShows('gone', 'slide', 0, face); showText('gone', 'slide', 'Bye');
  faceShows('kept', 'slide', 0, face); showText('kept', 'slide', 'Hi');
  forgetText('gone');
  assert.equal(disposed, 1, 'the removed thing\'s face lets go of its picture');
  assert.equal(wordsOf('gone', 'slide'), null);
  assert.deepEqual(textHeld(), { words: 1, faces: 1 }, 'another thing keeps its slide');
  forgetAllText();
  assert.equal(disposed, 2);
  assert.deepEqual(textHeld(), { words: 0, faces: 0 }, 'nothing outlives the world');
});

// #7902: a stand-in for the canvas's measure: each character half its size wide.
const measure: Measure = (text, px) => text.length * px * 0.5;
const W = 1024, H = 512;
/** Every drawn row fits its room at its size. */
const fits = (rows: string[], px: number, room: number) => rows.every((r) => measure(r, px, '') <= room + 1e-9);

test('a short line is one row at the largest body size, under its bullet', () => {
  const laid = laySlide({ title: 'Tides', lines: ['Twice a day'] }, W, H, measure);
  assert.deepEqual(laid.title.rows, ['Tides']);
  assert.deepEqual(laid.body.rows, [{ text: 'Twice a day', starts: true }]);
  assert.equal(laid.body.size, 48);
});

test('a long line wraps at its words, its rows carrying on under one bullet', () => {
  const line = 'Music from the band on the green, a shared meal at the long table and dancing until late';
  const laid = laySlide({ title: 'Party', lines: [line] }, W, H, measure), { body } = laid;
  assert.ok(body.rows.length > 1, 'wrapped');
  assert.equal(body.rows[0].starts, true);
  assert.ok(body.rows.slice(1).every((r) => !r.starts), 'its continuation has no bullet of its own');
  assert.equal(body.rows.map((r) => r.text).join(' '), line, 'broken only between words, nothing lost');
  assert.ok(fits(body.rows.map((r) => r.text), body.size, W - 2 * laid.pad - body.size * 0.7));
  assert.ok(body.size >= 30, `still large: ${body.size}`);
});

test('one sentence alone is a title wrapped over rows, never shrunk to the smallest size', () => {
  const sentence = "There's a party tonight in the court: music, a shared meal and dancing";
  const laid = laySlide(slideOf(sentence)!, W, H, measure);
  assert.equal(laid.title.rows.join(' '), sentence, 'the whole sentence, not cut');
  assert.ok(laid.title.rows.length > 1 && laid.title.rows.length <= SLIDE_LIMITS.rows);
  assert.ok(laid.title.size > 40, `readable: ${laid.title.size}`);
});

test('a title alone fills a tall face: more rows than over lines, larger, and within the face', () => {
  const sentence = "There's a party tonight in the court: music, a shared meal and dancing";
  const tall = { w: 366, h: 512 }; // a standing notice's portrait face
  const alone = laySlide(slideOf(sentence)!, tall.w, tall.h, measure);
  const over = laySlide({ title: sentence, lines: ['x'] }, tall.w, tall.h, measure);
  assert.equal(alone.title.rows.join(' '), sentence);
  assert.ok(alone.title.rows.length > SLIDE_LIMITS.titleRows, `rows: ${alone.title.rows.length}`);
  assert.ok(alone.title.rows.length <= SLIDE_LIMITS.rows);
  assert.ok(alone.title.size > over.title.size, `${alone.title.size} > ${over.title.size}`);
  assert.ok(alone.title.size >= 40, `reads from afar: ${alone.title.size}`);
  assert.ok(alone.title.rows.length * alone.title.size * 1.15 <= tall.h - 2 * alone.pad, 'within the face');
  assert.ok(fits(alone.title.rows, alone.title.size, tall.w - 2 * alone.pad));
});

test('a mix of short and long lines shares one body size, each line starting its own bullet', () => {
  const lines = ['Music', 'A shared meal at the long table under the pergola with everyone who comes along', 'Dancing'];
  const laid = laySlide({ title: 'Party in the court', lines }, W, H, measure), { body } = laid;
  assert.equal(body.rows.filter((r) => r.starts).length, 3, 'one bullet per line');
  assert.deepEqual(body.rows.filter((r) => r.starts).map((r) => r.text.split(' ')[0]), ['Music', 'A', 'Dancing']);
  assert.ok(body.rows.length > 3, 'the long one wraps');
  assert.ok(fits(body.rows.map((r) => r.text), body.size, W - 2 * laid.pad - body.size * 0.7), 'every row at the one size fits');
});

test('words that cannot fit even at the smallest size end in an ellipsis, never past the face', () => {
  const lines = Array.from({ length: SLIDE_LIMITS.lines }, (_, i) => `Line ${i} ${'word '.repeat(60).trim()}`);
  const laid = laySlide({ title: 'Too much', lines }, W, H, measure), { body } = laid;
  assert.equal(body.size, SLIDE_LIMITS.smallest);
  assert.ok(body.rows.length <= SLIDE_LIMITS.rows);
  assert.ok(body.rows.at(-1)!.text.endsWith('…'));
  assert.ok(fits(body.rows.map((r) => r.text), body.size, W - 2 * laid.pad - body.size * 0.7));
  assert.ok(body.top + body.step * body.rows.length <= H, 'within the face');
});

test('a word wider than a row is broken between its characters', () => {
  const rows = wrap('x'.repeat(30), 50, 10, '500', measure);
  assert.deepEqual(rows.map((r) => r.length), [10, 10, 10]);
});

test('#9129: a deck is its slides parted by a line ---; the count picks one; a picture line names a library picture', () => {
  const deck = 'Tides\nTwice a day\n---\nSprings\npicture: picture:colour_study\nIn line\n --- \n\n---\nQuestions';
  assert.deepEqual(deckSlides(deck), ['Tides\nTwice a day', 'Springs\npicture: picture:colour_study\nIn line', 'Questions'], 'a part with no words is no slide');
  // #9218: the sign that ends a line is the library file's, which every world serves its clients
  assert.deepEqual(deckSlides(['A', library.deck.slides_part_at, 'B'].join(library.deck.lines_part_at)), ['A', 'B']);
  assert.deepEqual(deckSlides('A | a1 | --- | B'), ['A \n a1 ', ' B'], 'on one command line, | ends a line');
  assert.deepEqual(deckSlides('No rule here'), ['No rule here']);
  assert.equal(deckSlides(Array.from({ length: 14 }, (_, i) => `S${i}`).join('\n---\n')).length, DECK.slides);
  assert.equal(deckSlide(deck, 1), 'Tides\nTwice a day');
  assert.equal(deckSlide(deck, 3), 'Questions');
  assert.equal(deckSlide(deck, 0), 'Tides\nTwice a day', 'no count: the first');
  assert.equal(deckSlide(deck, undefined), 'Tides\nTwice a day');
  assert.equal(deckSlide(deck, 4), undefined, 'past the end: an empty face');
  assert.equal(deckSlide(null, 2), null); assert.equal(deckSlide(undefined, 2), undefined);
  assert.deepEqual(slideOf(deckSlide(deck, 2)), { title: 'Springs', lines: ['In line'], picture: 'picture:colour_study' });
  assert.deepEqual(slideOf('picture: colour_study'), { title: '', lines: [], picture: 'colour_study' }, 'a picture alone is a slide');
  assert.deepEqual(slideOf('Title | picture: https://example.com/x.png'), { title: 'Title', lines: [], picture: 'https://example.com/x.png' }, 'an address is only an id that is no row: never loaded');
  assert.deepEqual(slideOf('Title | a picture: of words'), { title: 'Title', lines: ['a picture: of words'] });
  // the picture has the right of the face, whole and unstretched; the words keep 58 % of it
  const wide = layPicture(1000, 500, 400, 100), tall = layPicture(1000, 500, 100, 400);
  assert.equal(wide.words, 580); assert.equal(tall.words, 580);
  for (const p of [wide, tall]) { assert.ok(p.x >= 580 && p.x + p.w <= 1000 - 34 && p.y >= 35 && p.y + p.h <= 465, JSON.stringify(p)); }
  assert.ok(Math.abs(wide.w / wide.h - 4) < 1e-9 && Math.abs(tall.w / tall.h - 0.25) < 1e-9);
});
