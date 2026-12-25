// Larger maps for the subjects a world's look names (#9609): the page shrinks every map as it loads
// (gen-mesh/texture-budget.ts); these are decoded again from the same file, larger. Loaded with the look only.
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { inWorker, mapFile, uploadTexture } from '../../gen-mesh/texture-budget.ts';
import { holdPicture } from '../../gen-mesh/model-pictures.ts';

/** Largest side in pixels by material slot ({ map: 2048, roughnessMap: 2048 }); a slot not named keeps what it has. */
export type MapSizes = Readonly<Partial<Record<'map' | 'emissiveMap' | 'normalMap' | 'roughnessMap' | 'metalnessMap' | 'aoMap' | 'bumpMap' | 'alphaMap', number>>>;
type Maps = Record<string, THREE.Texture | null>;
/** The picture a texture was made from, as its file holds it. */
async function pictureOf(t: THREE.Texture, g: GLTF): Promise<Blob | null> {
  const { json, associations } = g.parser, index = associations.get(t)?.textures, def = index === undefined ? null : json.textures?.[index];
  const image = def && json.images?.[def.extensions?.EXT_texture_webp?.source ?? def.extensions?.EXT_texture_avif?.source ?? def.source];
  return image?.bufferView === undefined ? null : new Blob([await g.parser.getDependency('bufferView', image.bufferView) as ArrayBuffer], { type: image.mimeType });
}
/** One larger copy of a texture: made once however many materials wear it, gone when the last lets go. */
type Raised = { small: THREE.Texture; size: number; big: THREE.Texture | null; users: Set<() => void>; letGo?: () => void };
const raisedOf = new WeakMap<THREE.Texture, Raised>(), smallOf = new WeakMap<THREE.Texture, THREE.Texture>();
async function decodeLarger(r: Raised, g: GLTF) {
  const file = await pictureOf(r.small, g); if (!file || !r.users.size) return;
  const image = await inWorker({ file, cap: r.size }), now = r.small.image as { width: number; height: number };
  if (!r.users.size || Math.max(image.width, image.height) <= Math.max(now.width, now.height)) { image.close(); return; }
  const big = r.small.clone(); big.source = new THREE.TextureSource(image); big.needsUpdate = true;
  smallOf.set(big, r.small);
  const drop = () => { big.dispose(); image.close(); };
  await uploadTexture(big);
  const letGo = await holdPicture(r.small);   // the usual one is ready to be shown again the moment the large one goes
  if (!r.users.size) { letGo(); return drop(); }
  r.letGo = letGo;
  r.big = big;
  for (const show of r.users) show();
  r.small.dispose();   // its place on the card; whoever still draws it, or draws it again, uploads it again
}
/** Gives a material its maps at up to `sizes`, never less than it has. They are decoded in the worker from the bytes the
 *  file holds and uploaded a few a frame, and only then drawn. The undo puts the usual ones back and frees these. */
export function raiseMaps(material: THREE.Material, sizes: MapSizes): (() => void) | undefined {
  const maps = material as unknown as Maps, want = new Map<THREE.Texture, { size: number; slots: string[] }>(), undo: (() => void)[] = [];
  for (const [slot, size] of Object.entries(sizes)) {
    const worn = maps[slot], small = worn && (smallOf.get(worn) ?? worn); if (!small || !size) continue;   // a clone of a raised material wears the large copy already
    const w = want.get(small) ?? { size: 0, slots: [] }; w.size = Math.max(w.size, size); w.slots.push(slot); want.set(small, w);
  }
  for (const [small, { size, slots }] of want) {
    const image = small.image as { width: number; height: number } | undefined;
    const g = image && size > Math.max(image.width, image.height) ? mapFile(small) : null; if (!g) continue;
    let r = raisedOf.get(small);
    if (!r || r.size !== size) { raisedOf.set(small, r = { small, size, big: null, users: new Set() }); const fresh = r; queueMicrotask(() => { decodeLarger(fresh, g).catch(() => { /* the usual size stays */ }); }); }
    const mine = r, show = () => { for (const slot of slots) if (maps[slot] && (maps[slot] === small || smallOf.get(maps[slot]) === small)) maps[slot] = mine.big; };
    mine.users.add(show); if (mine.big) show();
    undo.push(() => {
      for (const slot of slots) if (maps[slot] && smallOf.get(maps[slot]) === small) maps[slot] = small;
      mine.users.delete(show); if (mine.users.size) return;
      if (raisedOf.get(small) === mine) raisedOf.delete(small);
      if (mine.big) { mine.big.dispose(); (mine.big.image as ImageBitmap).close(); mine.big = null; mine.letGo?.(); }
    });
  }
  return undo.length ? () => { for (const u of undo) u(); } : undefined;
}
