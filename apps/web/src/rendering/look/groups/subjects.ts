import type * as THREE from 'three';
/** What a thing is, told by its material and not by a name, so that a preset need not know a world's names ('is:glass').
 *  Read once for each material, before the look has changed anything on it. */
const IS: Record<string, (m: THREE.MeshStandardMaterial, name: string) => boolean> = {
  /** Clear and polished: panes, bottles, lamp glasses. Water is rougher here, and says what it is. */
  glass: (m, name) => m.isMeshStandardMaterial === true && m.transparent && m.opacity > 0.02 && m.opacity < 0.7 && m.roughness <= 0.12 && !/water|sea/i.test(name),
};
const kinds = new WeakMap<THREE.Material, Map<string, boolean>>();
function isA(what: string, material: THREE.Material): boolean {
  let known = kinds.get(material); if (!known) kinds.set(material, known = new Map());
  let is = known.get(what); if (is === undefined) { const test = IS[what]; if (!test) throw Error(`look: nothing is told as 'is:${what}'`); known.set(what, is = test(material as THREE.MeshStandardMaterial, material.name)); }
  return is;
}
/** What a world's look applies to. Everything is empty by default, so a world that names nothing gets nothing.
 *  A pattern is a whole name, `*` for any text, any letter case ('*:glass', 'lamp-*'), or what a thing is ('is:glass'); see
 *  lookMatches. */
export const subjects = {
  /** Clear panes and shells. */
  glass: [] as string[],
  /** Round glass bodies (thin film, sorting, rounder near shape). */
  orbs: [] as string[],
  /** Things that give light at night. */
  lamps: [] as string[],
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
  return patterns.some((p) => { if (p.startsWith('is:')) return !!material && isA(p.slice(3), material); const r = matcher(p); return names.some((n) => r.test(n)); });
}
