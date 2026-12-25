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

/** A building in parts, each a file and a thing of its own, brings its material once per part, and at every change of
 *  material three works through all of its numbers and tells the card which differ. Things whose def carries the same tag
 *  `part-of-<building>` therefore wear one material where theirs say the same and have the same name.
 *
 *  Only the parts of one building: the wind (atmosphere/wind.ts) and the surface finish (WorldEdenRealism.ts) write into the
 *  shared material, by the names and shapes of what wears it, so between two unlike things the first would decide for the other. */
export const buildingOf = (def: { tags?: readonly string[] }): string | null => def.tags?.find((t) => t.startsWith('part-of-')) ?? null;
const known = new Map<string, WeakRef<THREE.Material>>();
const PLAIN = new Set<unknown>([THREE.MeshStandardMaterial, THREE.MeshPhysicalMaterial]), LEFT_OUT = new Set(['uuid', 'version', '_listeners']);
/** What it says, before anything else has written into it; null: never shared (no name, a shader or extras of its own kind). */
const firstSaid = new WeakMap<THREE.Material, string | null>();
function saysOf(m: THREE.Material): string | null {
  let says = firstSaid.get(m); if (says !== undefined) return says;
  says = null;
  if (m.name && PLAIN.has(m.constructor) && !Object.hasOwn(m, 'onBeforeCompile') && !Object.hasOwn(m, 'customProgramCacheKey')) {
    const all: unknown[] = [m.type];
    for (const key of Object.keys(m).sort()) {
      if (LEFT_OUT.has(key)) continue;
      const v = (m as unknown as Record<string, unknown>)[key] as { isTexture?: boolean; uuid?: string; toArray?: () => unknown } | null | undefined | number | string | boolean;
      all.push(key, typeof v !== 'object' || v === null ? v : v.isTexture ? v.uuid : v.toArray ? v.toArray() : v);
    }
    try { says = JSON.stringify(all); } catch { /* extras that hold themselves */ }
  }
  firstSaid.set(m, says); return says;
}
function sharedIn<M extends THREE.Material>(building: string, m: M): M {
  const says = saysOf(m); if (says === null) return m;
  const key = `${building}\n${says}`, had = known.get(key)?.deref() as M | undefined; if (had) return had;
  known.set(key, new WeakRef(m)); return m;
}
/** One part has loaded: it wears the building's materials from here on. */
export function shareInBuilding(part: THREE.Object3D, building: string) {
  part.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && m.material) m.material = Array.isArray(m.material) ? m.material.map((x) => sharedIn(building, x)) : sharedIn(building, m.material); });
}
