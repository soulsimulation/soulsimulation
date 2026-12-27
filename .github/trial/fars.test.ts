// TRIAL, never merged: what the far land draws in every template, as hashes.
import { readdirSync, readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import { meshFor } from './registry.ts';
import { MaterialLib } from './materials.ts';
import './scenery.mesh.ts';
for (const f of readdirSync('worlds/templates').filter((x) => x.endsWith('.json'))) try {
  const t = JSON.parse(readFileSync(`worlds/templates/${f}`, 'utf8')); if (!t.batches) continue;
  const w = new WorldModel({ constants: t.constants, seed: 'far', state: t.state } as never); for (const d of CORE_KIT as DefInput[]) w.defineDef(d, 'core', 0);
  let no = 0; for (const b of t.batches) if (!applyBatch(w, { ops: b.ops } as never, 'god', 1).result.accepted) no++;
  const e = [...w.entities.values()].find((x) => (w.resolvedDef(x.def)?.make as { gen?: string })?.gen === 'far-land/1'); if (!e) { console.log('FAR', f, 'none', 'refused', no); continue; }
  const def = w.resolvedDef(e.def)!, params: Record<string, unknown> = {}; for (const [k, q] of Object.entries(def.params)) if ((q as { default?: unknown }).default !== undefined) params[k] = (q as { default?: unknown }).default; Object.assign(params, e.params ?? {});
  const o = meshFor(def)!.build({ def, entity: e, params, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: new MaterialLib(), tint: (_k: string, c: string) => c } as never)!, h = createHash('sha256'); let tris = 0;
  o.traverse((m: never) => { const g = (m as { geometry?: { attributes: Record<string, { array: { buffer: ArrayBuffer } }>; index: { count: number; array: { buffer: ArrayBuffer } } | null } }).geometry; if (!g) return; for (const k of ['position', 'color']) if (g.attributes[k]) h.update(Buffer.from(g.attributes[k].array.buffer)); if (g.index) { h.update(Buffer.from(g.index.array.buffer)); tris += g.index.count / 3; } });
  console.log('FAR', f, h.digest('hex').slice(0, 16), 'triangles', tris, 'draws', (o.userData.farLand as { draws: number }).draws, 'refused', no);
} catch (e) { console.log('FAR', f, 'failed', String(e).slice(0, 200)); }
