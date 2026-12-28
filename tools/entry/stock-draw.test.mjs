// What a stock's own `draw` may say (#11584): the library a copy's rows come from where the world's stock file names none.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as F from './format.mjs';

const read = (p) => JSON.parse(readFileSync(new URL(`../../${p}`, import.meta.url), 'utf8'));
const stack = () => read('content/kinds/signage/book_stack.json');
const errors = (draw, more = {}) => { const e = stack(); Object.assign(e.stock.books, more); e.stock.books.draw = draw; return F.validateEntry(e).map((x) => x.path); };

test('#11584: a stock may say which library it draws from, and nothing else about it', () => {
  assert.deepEqual(errors({ library: 'books' }), []);
  assert.deepEqual(errors('books'), ['stock.books.draw']);
  assert.deepEqual(errors({}), ['stock.books.draw.library']);
  assert.deepEqual(errors({ library: 'books', count: 6 }), ['stock.books.draw.count'], 'the size is the count field\'s default: a second number could only disagree');
  assert.deepEqual(errors({ library: 'books' }, { carries: undefined }), ['stock.books.draw']);
});

test('#11584: whatever yields a book with a title says where its books come from', () => {
  for (const f of ['signage/book_stack', 'storage/bookcase', 'storage/bookshelf']) {
    const e = read(`content/kinds/${f}.json`);
    assert.deepEqual([e.stock.books.kind, e.stock.books.carries, e.stock.books.draw], ['eden:book', ['title', 'first_page'], { library: 'books' }], f);
    assert.deepEqual(F.validateEntry(e), [], f);
  }
});

test('#11584: a book stack draws from the library Eden keeps, the size and the draw its row in Eden\'s stock file has', () => {
  const e = stack(), eden = read('content/worlds/eden/stock.json'), row = eden.rows.find((r) => r.entry === e.kind);
  assert.deepEqual(e.stock.books.draw, row.draw);
  assert.equal(e.state.books.default, row.count);
  assert.ok(eden.libraries[e.stock.books.draw.library]);
});
