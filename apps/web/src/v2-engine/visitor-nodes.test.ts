// What the stream has shown is every visitor's: a double click goes into a building, places have their names (#11139). If the
// nodes came only with God Mode's panels, both would fail without a word.
import { strict as assert } from 'node:assert';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';

const SRC = fileURLToPath(new URL('..', import.meta.url));
/** Every module of the page that comes with `from` (its imports, without types and without `import(…)`), by its path in src. */
function comesWith(...from: string[]): Set<string> {
  const seen = new Set<string>(), todo = from.map((f) => join(SRC, f));
  for (let f = todo.pop(); f; f = todo.pop()) {
    if (seen.has(f) || !existsSync(f) || !/\.tsx?$/.test(f)) continue;
    seen.add(f);
    for (const m of readFileSync(f, 'utf8').matchAll(/(?:^|;)\s*(?:import|export)\s+(?!type\b)(?:([^'";]*?)\sfrom\s+)?'(\.[^']+)'/gm)) {
      const names = /^\{([^}]*)\}$/.exec(m[1]?.trim() ?? '')?.[1]?.split(',').map((x) => x.trim()).filter(Boolean);
      if (names?.length && names.every((x) => x.startsWith('type '))) continue; // only types: nothing is loaded
      todo.push(join(dirname(f), m[2]!));
    }
  }
  return new Set([...seen].map((f) => relative(SRC, f)));
}

test('a plain visitor\'s page has the stream\'s nodes from the start, without God Mode\'s panels', () => {
  const page = comesWith('world/LiveWorld.tsx');
  assert.ok(page.size > 100, `the page's own modules are read (${page.size})`);
  // set by the page's stream reader, read by the page: one module, which comes with both
  assert.ok(comesWith('v2-engine/use-v2-souls.ts').has('v2-engine/creator-build.ts') && page.has('v2-engine/creator-build.ts'), 'the nodes come with the page');
  assert.match(readFileSync(join(SRC, 'v2-engine/use-v2-souls.ts'), 'utf8'), /^\s*setBuildNodes\(\(\) => kinds\.seen\);/m, 'the reader says them to every page, whoever looks');
  const late = ['god-ui/BuildBar.tsx', 'hud/GodPanel.tsx'].filter((f) => page.has(f));
  assert.deepEqual(late, [], 'these come with God Mode');
});

test('from those nodes alone, no part of God Mode loaded, the page has the names of places and the rooms of a building', async () => {
  const { buildNodes, setBuildNodes } = await import('./creator-build.ts'), { namedLocations } = await import('../places/named-locations.ts'), { roomsOf } = await import('../camera/enter-building.ts');
  type Nodes = Parameters<typeof roomsOf>[0] & Parameters<typeof namedLocations>[0];
  const town = JSON.parse(readFileSync(join(SRC, 'camera/enter-building.sample.json'), 'utf8')) as { id: string }[];
  const pond = { id: 'pond', kind: 'eden:place@1', parent: town[0]!.id, pos: [0, 0, 0], rot: [1 << 30, 0, 0, 0], creatorNamed: true, placeName: 'The pond', outline: [[0, 0], [9000, 0], [9000, 9000], [0, 9000]] };
  const shown = new Map([...town, pond].map((n) => [n.id, n]));
  assert.equal(buildNodes(), null, 'none before the reader has any');
  setBuildNodes(() => shown as never);
  try {
    assert.deepEqual(namedLocations(buildNodes() as Nodes).map((l) => l.label), ['The pond']);
    assert.ok(roomsOf(buildNodes() as Nodes).length >= 15, 'a double click has rooms to go into');
  } finally { setBuildNodes(null); }
});
