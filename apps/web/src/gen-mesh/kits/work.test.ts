// A work kept as text, drawn as it was saved: every row of a drawing in its place, words as a caption, nobody's markup.
import test from 'node:test';
import assert from 'node:assert/strict';
import { drawWork, layWork, marksOf, workRows } from './work.ts';

const FLOWERS = '🟡\n　　　　🟡🟤🟡\n　🟣　　　🟡　　　🟠\n🟣🟡🟣　　🟩　　🟠🟡🟠\n　🟣　🩷　🟩　⚪　🟠\n🍃🟩🩷🟡🩷🟩⚪🟡⚪🟩🍃\n　🍃🟩🩷🟩🟩🟩⚪🟩🍃\n　　🟫🟧🟧🟧🟧🟧🟫\n　　　🟧🟧🟧🟫🟫\n　　　🟧🟧🟧🟫🟫\n　　　　🟫🟫🟫';
/** A letter is half as wide as it is high here, a picture as wide. */
const measure = (t: string, px: number) => [...t].reduce((w, c) => w + (/\p{Emoji_Presentation}/u.test(c) ? px : px / 2), 0);
const S = 768;

test('a drawing of eleven rows is all there, each mark in the cell it was put in', () => {
  const m = marksOf(FLOWERS)!;
  assert.deepEqual([m.rows, m.cols], [11, 22]);
  assert.equal(m.marks.length, [...FLOWERS].filter((c) => c.trim()).length, 'no mark is lost, and no gap is one');
  const at = (row: number) => m.marks.filter((x) => x.row === row).map((x) => `${x.text}${x.col}`).join(' ');
  assert.equal(at(1), '🟡8 🟤10 🟡12');
  assert.equal(at(10), '🟫8 🟫10 🟫12', 'the last row, the foot of the pot');
  const laid = layWork(FLOWERS, 'Five Flowers in a Pot', S, S, measure), { cell, x, y } = laid.marks!;
  for (const k of m.marks) assert.ok(x + k.col * cell >= 0 && x + (k.col + k.wide) * cell <= S && y + k.row * 2 * cell >= 0 && y + (k.row + 1) * 2 * cell <= laid.title!.top, 'on the canvas, above the title');
  assert.deepEqual(laid.title!.rows, ['Five Flowers in a Pot']);
});

test('letters set as a drawing keep their columns, whatever they are made of', () => {
  const m = marksOf(' /\\_/\\\n( o.o )\n > ^ <')!;
  assert.deepEqual(m.marks.filter((x) => x.row === 0).map((x) => x.col), [1, 2, 3, 4, 5]);
  assert.equal(m.cols, 7);
  const same = (rows: string) => marksOf(rows)!.marks.map((x) => x.col); // a family is one picture, a flag too
  assert.deepEqual(same('👨‍👩‍👧🟦\n🇫🇷🟦'), [0, 2, 0, 2]);
});

test('words are a caption: whole while they fit, ended with an ellipsis when they do not, broken only between words', () => {
  const all = (t: { rows: string[] }) => t.rows.join(' ');
  assert.equal(marksOf('One red square on a black field'), null);
  assert.equal(marksOf('Roses are red,\nviolets are blue.'), null, 'a verse is words');
  assert.equal(marksOf('池のほとり\n春の朝'), null, 'in any writing');
  for (const words of ['One red square on a black field', 'ein Großstadtbahnhofsvorplatz im Regen', 'пруд на рассвете, туман над водой']) {
    const t = layWork(words, 'Signal', S, S, measure).words!;
    assert.equal(all(t), words);
    for (const r of t.rows) assert.ok(measure(r, t.size) <= S * 0.9 + 1);
  }
  const long = 'a pond at dawn with mist over the water and '.repeat(90), t = layWork(long, '', S, S, measure).words!;
  assert.ok(all(t).endsWith('…') && t.size >= S / 24, 'never smaller than can be read');
  assert.ok(t.top >= 0 && t.top + t.rows.length * t.size * 1.2 <= S + 1);
});

test('a long title takes two rows at most and leaves the work its room', () => {
  const t = layWork(FLOWERS, 'The Afternoon We All Walked Out to the Lake and Nobody Remembered the Bread, a Study in Yellow '.repeat(3), S, S, measure);
  assert.equal(t.title!.rows.length, 2); assert.ok(t.title!.rows[1]!.endsWith('…'));
  assert.equal(t.marks!.marks.length, marksOf(FLOWERS)!.marks.length);
  assert.equal(layWork(FLOWERS, '', S, S, measure).title, undefined);
});

test('what a work is made of is only ever characters on the canvas', () => {
  assert.deepEqual(workRows('\n\n\u202eevil\u0007\u200b\r\nb \n\n'), ['evil', 'b'], 'nothing that hides or turns a row');
  const said: string[] = [], g = { font: '', fillStyle: '', textAlign: '', textBaseline: '', fillRect() {}, measureText: (t: string) => ({ width: t.length * 12 }), fillText: (t: string) => { said.push(t); } };
  drawWork(g as unknown as CanvasRenderingContext2D, '<img src=https://elsewhere.example/x.png onerror=alert(1)>', '<b>T</b>', S, S, { bg: '#fff', ink: '#000' });
  assert.ok(said.join('').includes('onerror=alert(1)>') && said.includes('<b>T</b>'));
  drawWork(g as unknown as CanvasRenderingContext2D, '🟦'.repeat(5000) + '\n🟥', '', S, S, { bg: '#fff', ink: '#000' }); // far too much is cut, not a fault
});
