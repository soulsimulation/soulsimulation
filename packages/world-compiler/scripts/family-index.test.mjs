import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {CORE, checkFamilyIndex, renderFamilyIndex} from './family-index.mjs';
import {FAMILY_KITS} from '../src/core-kit/index.ts';
import {FAMILY_KITS as historical} from '../src/core-kit/legacy.ts';

test('checked static index rebuilds without writes and preserves the historical corpus prefix', () => {
  const before = readFileSync(join(CORE, 'index.ts'));
  assert.equal(checkFamilyIndex(), true);
  assert.deepEqual(readFileSync(join(CORE, 'index.ts')), before);
  assert.deepEqual(FAMILY_KITS.slice(0, historical.length), historical);
  // #8444 (#8457) gave core-see-saw its moving plank (role `boom`) and its kind entry's looks table: an intended change.
  // #10182 added core-open-bus, the bus that drives, and core-railway; core-locomotive and core-rail-wagon have a second version that runs.
  // #4932 gave core-bicycle the wheels, cranks and pedals of its kind entry, read from that one list.
  // #4932 adds core-open-car: one kind more, the others' bytes as they were.
  // #10526 gave core-road, core-street and core-track four params: color, wear, middle and surface.
  // #4932 gave the same three two more: drive and side.
  // #10926 gave core-open-bus a driver's seat at the front, in place of its fourth row, a steering wheel, and headlamps that are lit while it is driven.
  // #11071 set core-bicycle's basket 35 mm back, against the handlebar post: it hung before it.
  // #11068 gave core-rowing-boat its kind entry's benches and oars, each oar a lever about its rowlock.
  // #11134 gave core-swings and core-hammock the parts that hang, and the swings' seats and ropes their entry's places.
  // #11264 made core-hammock's cloth hollow, at the height one lies at.
  // #11071 gave 25 more their kind entries' mended parts (authoring/as-entry.mjs): nothing of them hangs, and they block what they blocked.
  // #11283 took the solids off core-rowing-boat's oars: they closed the front seat of a canoe moored beside it.
  // #11269: ten drawings whose parts hung in the air or lay in one plane with another part.
  // #11281: six more, and the fox, whose tail was tilted the wrong way like the squirrel's.
  // #10998 gave core-bowl, core-stove, core-fridge and core-sink the parts, state and looks table of their kind entries.
  // #11005 gave 33 more (tables, seats, books, washing, garden, storage) theirs; the shop counter's apples lie on its shop form alone, and a drinking fountain's water does not glow.
  // #11804 enclosed the firebox of core-hearth and hid its flame when the fire is out.
  // #11271 adds two shapes supporting the baked loaf above the stove's two hotplates.
  // #11741 made core-bathtub hollow, with walls, a floor and a sloped end.
  // #12254 gave core-pool-table balls that roll and cues that are taken, from its kind entry.
  assert.equal(createHash('sha256').update(JSON.stringify(historical)).digest('hex'), 'c2085a5823b3d2e5020331e4f219b6f7efd7370cbd2b4f8e4cf35949dd8cd9d0');
});

test('new family modules are discovered, ordered and actually imported; stale checks never write', async t => {
  const root = mkdtempSync(join(tmpdir(), 'core-family-'));
  t.after(() => rmSync(root, {recursive: true, force: true}));
  const core = join(root, 'core-kit'); mkdirSync(join(core, 'families'), {recursive: true});
  writeFileSync(join(core, 'legacy.ts'), "export const FAMILY_KITS = [{name:'legacy'}];\n");
  writeFileSync(join(root, 'core-mesh-lods.json'), '{}');
  const output = join(core, 'index.ts'); writeFileSync(output, renderFamilyIndex(core));
  const before = readFileSync(output);
  writeFileSync(join(core, 'families/zebra.family.ts'), "export default [{name:'zebra',make:{kind:'gen'}}];\n");
  writeFileSync(join(core, 'families/amber.family.ts'), "export default [{name:'amber',make:{kind:'gen'}}];\n");
  writeFileSync(join(core, 'families/notes.txt'), 'not a family');
  assert.equal(checkFamilyIndex(core), false);
  assert.deepEqual(readFileSync(output), before);
  writeFileSync(output, renderFamilyIndex(core));
  assert.equal(checkFamilyIndex(core), true);
  const built = await import(pathToFileURL(output).href);
  assert.deepEqual(built.FAMILY_KITS.map(def => def.name), ['legacy', 'amber', 'zebra']);
});
