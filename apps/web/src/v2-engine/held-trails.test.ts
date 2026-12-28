/** What trails behind the hand that carries it (a cup by its handle, a bowl by its rim) the page draws turned a quarter, beside the
 *  hand; the world puts it down turned so (`Sizes::trails` in v2/crates/replica/src/tree/check.rs). Each asks by its own rule: this
 *  holds the page's to the one list, for every kind there is, as that file's test holds the world's. */
import assert from 'node:assert/strict';
import { globSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { holdOf, type HoldPoint } from '../../../../mars/viewer/app/engine-view/held-hold.ts';
import { heldBeside, type HeldPicture } from '../../../../mars/viewer/app/engine-view/held-projection.ts';

const ROOT = new URL('../../../../', import.meta.url), read = (file: string) => JSON.parse(readFileSync(new URL(file, ROOT), 'utf8'));
type Entry = { kind: string; motion?: { how?: string }; geometry?: { bounds_mm?: number[] }; points?: Record<string, { role?: string; at_mm?: number[] }> };

test('the page turns the same kinds beside the hand as the world puts down so', () => {
  const m = (at: readonly number[]) => at.map((mm) => mm / 1000) as unknown as HoldPoint, turned: string[] = []; let asked = 0;
  for (const file of globSync('content/kinds/*/*.json', { cwd: ROOT })) {
    const { kind, motion, geometry, points } = read(file) as Entry, size = geometry?.bounds_mm; if (!size || motion?.how !== 'one_hand') continue;
    const [w, h, d] = size, box = { min: m([-w / 2, 0, -d / 2]), max: m([w / 2, h, d / 2]) }, named = Object.values(points ?? {}).filter((p) => p.role === 'grip' && p.at_mm).map((p) => m(p.at_mm!));
    const { grip, pair, turn } = holdOf(named, box);
    asked++; if (heldBeside({ grip, pair, turn, bounds: box } as unknown as HeldPicture, { rot: [1, 0, 0, 0] } as never) > .5) turned.push(kind);
  }
  assert.ok(asked > 100, `only ${asked} kinds are held in one hand`);
  assert.deepEqual(turned.sort(), read('v2/crates/replica/fixtures/held/trails.json'));
});
