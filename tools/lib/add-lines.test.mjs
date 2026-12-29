// node --test tools/lib/add-lines.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { addLines } from './add-lines.mjs';

test('lines are added to a new, an empty and a whole file as they are, and after a cut line on one of their own', () => {
  const file = join(mkdtempSync(join(tmpdir(), 'add-lines-')), 'f');
  assert.equal(addLines(file, 'a\n'), 2);
  assert.equal(addLines(file, 'b\nc\n'), 4);
  assert.equal(readFileSync(file, 'utf8'), 'a\nb\nc\n');
  writeFileSync(file, 'a\nb\u00e9');
  assert.equal(addLines(file, 'c\n'), 3);
  assert.equal(readFileSync(file, 'utf8'), 'a\nb\u00e9\nc\n');
  writeFileSync(file, '');
  assert.equal(addLines(file, 'a\n'), 2);
});
