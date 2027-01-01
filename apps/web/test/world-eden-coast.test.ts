import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
test('the camera far plane covers the whole outer terrain (no moving slice through distant ridges)', () => {
  const src=readFileSync(new URL('../src/world/LiveWorld.tsx',import.meta.url),'utf8');
  const far=Number(/new THREE\.PerspectiveCamera\(45, 1, 0\.1, (\d+)\)/.exec(src)?.[1]);
  assert.ok(far>=Math.hypot(900+150,900+150),`far ${far}`);
});
