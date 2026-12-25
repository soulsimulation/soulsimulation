// Lane PERF-MATERIALS: clone-on-write for shared materials. The gen-mesh library materials (materials.ts), a GLB's
// prepared materials and static-merge's merged materials are shared by every thing that draws them, so nothing may
// write to one for a single object. A per-object edit (a lamp's glow level, a look's tint, a flat rug's polygon
// offset) takes a variant instead: one clone per (source material, edit key), shared by every object that asks for the
// same edit, released with its source. Eden 2026 drew 813 lamp glow materials (one clone per lamp, 16 distinct looks)
// before this; now a glow level is one material however many lamps show it.
import * as THREE from 'three';

type Variants = Map<string, THREE.Material>;
const variants = new WeakMap<THREE.Material, Variants>();
/** Variants kept per source material; past this the oldest keys are forgotten (a thing still drawing one keeps it alive). */
export const VARIANT_CAP = 128;

/** The variant of `base` for `key`: a clone edited once by `edit`, cached; the same object for the same key. */
export function variantOf<M extends THREE.Material>(base: M, key: string, edit: (m: M) => void): M {
  let byKey = variants.get(base);
  if (!byKey) {
    byKey = new Map(); variants.set(base, byKey);
    const made = byKey;
    base.addEventListener('dispose', () => { for (const m of made.values()) m.dispose(); made.clear(); });
  }
  let m = byKey.get(key) as M | undefined;
  if (!m) {
    m = base.clone() as M; edit(m); m.needsUpdate = true;
    byKey.set(key, m);
    if (byKey.size > VARIANT_CAP) byKey.delete(byKey.keys().next().value!);
  }
  return m;
}
/** Variants made from `base` so far (tests and probes). */
export function variantCount(base: THREE.Material): number { return variants.get(base)?.size ?? 0; }

/** A model in many files (a building in parts) brings its material once per file, and at every change of material three
 *  works through all of its numbers and tells the card which differ. Materials that say the same, and have the same name (a look and a
 *  level of detail find theirs by it), are therefore one. Without a name a material is never shared. */
const known = new Map<string, WeakRef<THREE.Material>>();
const PLAIN = new Set<unknown>([THREE.MeshStandardMaterial, THREE.MeshPhysicalMaterial]), LEFT_OUT = new Set(['uuid', 'version', '_listeners']);
function saysOf(m: THREE.Material): string | null {
  if (!m.name || !PLAIN.has(m.constructor) || Object.hasOwn(m, 'onBeforeCompile') || Object.hasOwn(m, 'customProgramCacheKey')) return null;
  const says: unknown[] = [m.type];
  for (const key of Object.keys(m).sort()) {
    if (LEFT_OUT.has(key)) continue;
    const v = (m as unknown as Record<string, unknown>)[key] as { isTexture?: boolean; uuid?: string; toArray?: () => unknown } | null | undefined | number | string | boolean;
    if (typeof v === 'function') return null;
    says.push(key, typeof v !== 'object' || v === null ? v : v.isTexture ? v.uuid : v.toArray ? v.toArray() : v);
  }
  try { return JSON.stringify(says); } catch { return null; }   // extras that hold themselves
}
/** The material that already says what `m` says, else `m`, which from now on is that one. Ask while a file is being prepared, before anything is made from it. */
export function oneOfEqual<M extends THREE.Material>(m: M): M {
  const says = saysOf(m); if (says === null) return m;
  const had = known.get(says)?.deref() as M | undefined; if (had) return had;
  known.set(says, new WeakRef(m)); return m;
}
