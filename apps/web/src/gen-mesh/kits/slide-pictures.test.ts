// #9129: the picture list a slide may name, and the page's table of served files, held together.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { pictureAddress, pictureIds, pictureUrl } from './slide-pictures.ts';

const root = new URL('../../../../../', import.meta.url);
const list = JSON.parse(readFileSync(new URL('content/library/pictures.json', root), 'utf8')) as { pictures: { id: string; title: string; file: string }[] };

test('every row of the picture list is a file of this repository that the page serves; an id that is no row is no picture', () => {
  assert.ok(list.pictures.length >= 3);
  assert.deepEqual(pictureIds(), list.pictures.map((r) => r.id));
  assert.equal(new Set(pictureIds()).size, list.pictures.length, 'an id names one picture');
  for (const r of list.pictures) {
    assert.match(r.id, /^picture:[a-z0-9_]+$/);
    assert.ok(r.title && existsSync(new URL(r.file, root)), `${r.id}: ${r.file}`);
    // under this test the build's address is a file's, which the reader refuses; on the page it is the site's own
    assert.ok(String(pictureAddress(r.id)).endsWith(r.file.split('/').pop()!), r.id);
    assert.equal(pictureAddress(r.id.slice('picture:'.length)), pictureAddress(r.id), 'with or without its prefix');
  }
  for (const no of ['picture:no_such', 'https://example.com/x.png', '/assets/x.png', '../media/gallery-study.svg', '']) { assert.equal(pictureAddress(no), null, no); assert.equal(pictureUrl(no), null, no); }
});
