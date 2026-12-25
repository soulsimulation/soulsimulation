// #10695: on a triangle without a width the slope of a relief is nothing, and `normalize` of nothing is no number: a white or black point.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';

test('a relief that bends the normal by its slope keeps the plain normal where there is no slope', () => {
  const root = fileURLToPath(new URL('../../../', import.meta.url)), found: string[] = [];
  for (const dir of ['apps/web/src', 'mars/viewer/app']) for (const file of readdirSync(join(root, dir), { recursive: true, encoding: 'utf8' })) {
    if (!/(?<!\.test)\.tsx?$/.test(file) || /node_modules/.test(file)) continue;
    const text = readFileSync(join(root, dir, file), 'utf8').replace(/\s+/g, '');
    if (!text.includes('abs(det)*normal')) continue;
    found.push(file); assert.ok(!text.includes('normalize(abs(det)*normal'), `${file}: normalizes a bent normal that may have no length`);
    assert.match(text, /vec3bent=abs\(det\)\*normal-grad[^;]*;if\(dot\(bent,bent\)>0\.0?\)normal=normalize\(bent\);/, file);
  }
  assert.ok(found.length >= 3, `the three shaders that do this are found: ${found}`);
});
