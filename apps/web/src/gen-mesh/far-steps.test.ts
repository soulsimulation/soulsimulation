//   node --test apps/web/src/gen-mesh/far-steps.test.ts
// The land beyond a world's edge is one picture of a fifth of a second: it is built in many steps, so that the page can go on
// drawing between them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import './scenery.mesh.ts';
import { MARS_FAR_LAND } from '../../../../tools/god-skill/e2e/marsland-far-data.mjs';

test('far-land/1 is built in steps, the ring round the world a spoke at a time, each way and each stretch of shrubs by itself', () => {
  const w = new WorldModel({ constants: { extent: 1200, ground: 'land' }, seed: 'far', state: { ground: { palette: 'desert' } } as never }); for (const d of CORE_KIT as DefInput[]) w.defineDef(d, 'core', 0);
  const r = applyBatch(w, { ops: [{ op: 'place', def: 'core/far-land@1', p: [0, 0], params: MARS_FAR_LAND as never }] } as never, 'god', 1); assert.equal(r.result.accepted, true);
  const e = [...w.entities.values()][0], def = w.resolvedDef(e.def)!, b = meshFor(def)!, params = { ...Object.fromEntries(Object.entries(def.params).map(([k, f]) => [k, (f as { default?: unknown }).default])), ...(e.params ?? {}) };
  const ctx = { def, entity: e, params, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as unknown as MeshCtx;
  const steps = b.buildSteps!(ctx); let n = 0, step = steps.next(); for (; !step.done; step = steps.next()) n++;
  assert.ok(n > 300 + (MARS_FAR_LAND as { strips: unknown[] }).strips.length * 2, `${n} steps`);
  const whole = b.build(ctx)!; assert.deepEqual(step.value!.userData.farLand, whole.userData.farLand); assert.deepEqual(step.value!.children.map((c) => c.name), whole.children.map((c) => c.name));
});
