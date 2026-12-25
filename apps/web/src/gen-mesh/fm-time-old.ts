import * as THREE from 'three';
import { CORE_KIT, WorldModel, applyBatch } from '@souls/world-compiler';
import { meshFor } from './registry.ts';
import { MaterialLib } from './materials.ts';
import './fm-old-scenery.ts';
import { MARS_PANORAMA } from '../../../../tools/god-skill/e2e/marsland-far-data.mjs';
const w = new WorldModel({ constants: { extent: 1200, ground: 'land' }, seed: 'far', state: { ground: { palette: 'desert' } } } as never);
for (const d of CORE_KIT as never[]) w.defineDef(d, 'core', 0);
applyBatch(w, { ops: [{ op: 'place', def: 'core/panorama@1', p: [0, 0], params: MARS_PANORAMA as never }] } as never, 'god', 1);
const e = [...w.entities.values()][0], def = w.resolvedDef(e.def)!, ctx = { def, entity: e, params: { ...e.params }, args: {}, baked: null, model: w, materials: new MaterialLib(), tint: (_: string, f: string) => f } as never, b = meshFor(def)!, out: string[] = [];
for (let i = 0; i < 6; i++) { const t = performance.now(); b.build(ctx); out.push((performance.now() - t).toFixed(1)); }
console.log('TIME OLD build of the panorama, ms, first to sixth:', out.join(' '));
