import type * as THREE from 'three';
/** What a world's look applies to. Everything is empty by default, so a world that names nothing gets nothing.
 *  A pattern is a whole name, `*` for any text, any letter case ('*:glass', 'lamp-*'); see lookMatches. */
export const subjects = {
  /** Clear panes and shells. */
  glass: [] as string[],
  /** Round glass bodies (thin film, sorting, rounder near shape). */
  orbs: [] as string[],
  /** Things that give light at night. */
  lamps: [] as string[],
  /** Small things that give light, too small for the light volume's cells: each lights what is close round it. */
  smallLamps: [] as string[],
  /** What floats over the ground and shall throw a sun shadow and stand in that of still things: 'body:<model>', or 'body:*' for all (../body-shadows.ts). */
  bodies: [] as string[],
  /** The space the light volume covers and reflections are captured in: min x, y, z, max x, y, z in world metres. */
  box: null as readonly [number, number, number, number, number, number] | null,
};
const compiled = new Map<string, RegExp>();
const matcher = (pattern: string) => { let r = compiled.get(pattern); if (!r) compiled.set(pattern, r = new RegExp(`^${pattern.split('*').map((s) => s.replace(/[.+?^${}()|[\]\\]/g, '\\$&')).join('.*')}$`, 'i')); return r; };
/** The names a material was last known by. The runtime asks again when the record changes, and by then the thing that wore
 *  it may be gone: without this its other wearers would lose their look for good. */
const worn = new WeakMap<THREE.Material, string[]>();
/** Does a pattern name this material, the object wearing it, or something it is part of (up to its entity, whose id also
 *  counts)? A thing drawn from a shared pool has no entity and its pool's name is a hash: there `userData.part` says which
 *  shape it is, 'instances:' and the shape's own name (EntityInstancer.ts). */
export function lookMatches(patterns: readonly string[], material: THREE.Material | null, object: THREE.Object3D | null): boolean {
  if (!patterns.length) return false;
  const known = !object && material ? worn.get(material) : undefined, names = known ?? (material?.name ? [material.name] : []);
  for (let o = object; o; o = o.parent) { if (o.name) names.push(o.name); if (o.userData.part) names.push(String(o.userData.part)); if (o.userData.entity !== undefined) { names.push(String(o.userData.entity)); break; } }
  if (object && material) worn.set(material, names);
  return patterns.some((p) => { const r = matcher(p); return names.some((n) => r.test(n)); });
}
