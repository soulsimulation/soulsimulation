// What a stock's own `draw` may say (#11584): the library a copy's rows come from where the world's stock file names none.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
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

// A book that is out names its row by its place in the library, in every world: so a published row keeps its place, its
// title and its first page. When books are added, lengthen the prefix and its digest together; `dealt` stays.
const published = (books) => createHash('sha256').update(JSON.stringify(books.slice(0, 200).map((b) => [b.id, b.title, b.first_page]))).digest('hex');
const PUBLISHED = '69c2ebe9fae50c847019fb858104eb29cd4164fb784a9eb92c0cb3fd836cbca9';

test('#11584: a published row of the library keeps its id, title and first page, and books are only added at the end', () => {
  const library = read('content/library/books.json'), rows = library.books, ids = rows.map((b) => b.id);
  assert.equal(library.library, 'books');
  assert.equal(published(rows), PUBLISHED);
  assert.equal(new Set(ids).size, ids.length);
  assert.equal(published([...rows, { id: 'book:new', title: 'New', first_page: 'A page.' }]), PUBLISHED, 'one more at the end');
  assert.notEqual(published(rows.map((b, i) => i === 5 ? { ...b, first_page: rows[4].first_page } : b)), PUBLISHED, 'the page of another under the same id');
  assert.notEqual(published(rows.map((b, i) => i === 5 ? { ...b, title: rows[4].title } : b)), PUBLISHED);
  assert.notEqual(published([rows[1], rows[0], ...rows.slice(2)]), PUBLISHED, 'two in another order');
});

test('#11584: a stand no stock row names deals from the same rows for good', () => {
  assert.equal(read('content/library/books.json').dealt, 200, 'another number gives every such stand another pile');
});

test('#11584: a book stack draws from the library Eden keeps, the size and the draw its row in Eden\'s stock file has', () => {
  const e = stack(), eden = read('content/worlds/eden/stock.json'), row = eden.rows.find((r) => r.entry === e.kind);
  assert.deepEqual(e.stock.books.draw, row.draw);
  assert.equal(e.state.books.default, row.count);
  assert.ok(eden.libraries[e.stock.books.draw.library]);
});
