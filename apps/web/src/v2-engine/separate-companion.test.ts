import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { CreatorKinds, entityId } from './creator-kinds.ts';
import { setKindEntries } from './kind-entries.ts';
import type { LayerLike } from './world-state.ts';

type Kit = { name: string; ref: string; make: { args: { shapes: unknown[] } } };
const atRoot = (path: string) => readFileSync(new URL('../../../../' + path, import.meta.url));
const template = JSON.parse(String(atRoot('worlds/templates/eden-2026.json'))) as { batches: { ops: { op: string; def?: Kit }[] }[] };
const defs = template.batches.flatMap(b => b.ops).filter(o => o.op === 'define').map(o => o.def!);

for (const [frame, item] of [['guitar_stand', 'guitar'], ['bass_stand', 'bass_guitar']]) {
  test(frame + ' shows a separate imported item once, retaining the original model without it', () => {
    const name = 'eden-' + frame.replace('_', '-'), ref = name + '@1', old = defs.find(d => d.name === name)!;
    const kind = 'eden:' + item, childKind = kind + '@aa', origin = 'e_0000', k = new CreatorKinds();
    const pos: [number, number, number] = [0, 0, 0], rot: [number, number, number, number] = [2 ** 30, 0, 0, 0];
    const ground = { id: 'root', kind: 'souls:world', parent: null, pos, rot };
    const body = { id: 'player', kind: 'souls:body', parent: 'root', pos, rot, soul: 'player' };
    const holder = { id: 'h', kind: 'eden:' + frame + '@bb', parent: 'root', origin, def: ref, slots: [[1, 0, 300, 0, 0, 1]], pos, rot };
    const child = { id: 'i', kind: childKind, parent: 'h', origin: origin + '-with-1', def: kind, slot: 1, pos, rot };
    const entry = atRoot('content/kinds/music/' + item + '.json');
    const entities = new Map([[origin, { id: origin, def: ref }]]), models = new Map([[ref, old]]);
    const layer = { seq: 1, model: { entities, defs: models, resolvedDef: (id: string) => models.get(id) } };
    const next = (nodes: Parameters<CreatorKinds['apply']>[0], removed: string[] = []) => {
      k.apply(nodes, removed);
      const d = k.next(layer as unknown as LayerLike, 0);
      if (d) {
        for (const m of d.diff.defs as Kit[]) models.set(m.ref, m);
        for (const e of d.diff.upserts as { id: string; def: string }[]) entities.set(e.id, e);
        for (const id of d.diff.removes) entities.delete(id);
        layer.seq = d.seq;
      }
      return models.get(entities.get(origin)!.def)!.make.args.shapes;
    };
    const all = old.make.args.shapes, supports = all.slice(0, 2);
    setKindEntries(new Map([['eden:' + frame, atRoot('content/kinds/music/' + frame + '.json')], [kind, entry]]));
    try {
      assert.equal(all.length, 7);
      assert.deepEqual(next([ground, body, holder, { id: 'entry:i', kind: 'souls:kind', parent: null, defines: childKind, entry }]), all);
      assert.deepEqual(next([{ ...child, origin: 'e_9999-with-1' }]), all, 'a different import');
      assert.deepEqual(next([child]), supports);
      assert(entities.has(entityId(child.id)));
      assert.deepEqual(next([{ ...child, parent: body.id }]), supports);
      assert(!entities.has(entityId(child.id)), 'only the hand may draw the item');
      assert.deepEqual(next([child]), supports);
      assert(entities.has(entityId(child.id)));
      assert.deepEqual(next([], [child.id]), all);
      assert.equal(entities.get(origin)!.def, ref);
      assert.deepEqual(next([{ ...child, parent: body.id }]), supports, 'joined in the middle of play');
      assert.deepEqual(next([{ ...child, gone: true }]), all);
    } finally { setKindEntries(new Map()); }
  });
}
