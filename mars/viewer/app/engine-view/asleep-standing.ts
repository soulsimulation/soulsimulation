// #11883: whoever sleeps has their eyes shut, and one who sleeps on their feet, where there is no room to sit, has the head hanging.
// Loaded when somebody sleeps. Which body sleeps, and since when, is the world's word; this only draws it.
import * as THREE from 'three';

/** The finish roles of skin and of an eye (human-presets/finish.ts ROLE_ID), and the palette slot of glasses, which have an eye's shine (humanoid/look.ts). */
const SKIN = 1, EYE = 8, LENS = 14;
/** How far the head hangs, rad; asleep by this share, the eyes are shut. */
const HANGS = .42, SHUT = .5;
const lids = new WeakMap<THREE.BufferGeometry, THREE.BufferGeometry>(), open = new WeakMap<THREE.SkinnedMesh, THREE.BufferGeometry>();

/** The same body with its lids down: its eyes have the darkest skin it has. Everything but that one attribute is shared with it. */
export function lidded(g: THREE.BufferGeometry): THREE.BufferGeometry {
  const known = lids.get(g), info = g.getAttribute('hinfo') as THREE.BufferAttribute | undefined; if (known || !info) return known ?? g;
  let lid = -1; for (let i = 0; i < info.count; i++) if (info.getY(i) === SKIN && (lid < 0 || info.getX(i) > info.getX(lid))) lid = i;
  const own = info.clone(); let eyes = 0;
  if (lid >= 0) for (let i = 0; i < info.count; i++) if (info.getY(i) === EYE && info.getX(i) !== LENS) { eyes++; own.setXYZ(i, info.getX(lid), SKIN, info.getZ(lid)); }
  if (!eyes) { lids.set(g, g); return g; }
  const shut = new THREE.BufferGeometry(); shut.name = g.name; shut.userData = g.userData; shut.index = g.index; Object.assign(shut.attributes, g.attributes); shut.setAttribute('hinfo', own);
  for (const x of g.groups) shut.addGroup(x.start, x.count, x.materialIndex);
  shut.boundingBox = g.boundingBox; shut.boundingSphere = g.boundingSphere; shut.drawRange = g.drawRange;
  g.addEventListener('dispose', () => shut.dispose()); lids.set(g, shut); return shut;
}

/** Shuts the eyes of a body, or opens them again. */
export function shutEyes(model: THREE.Object3D, share: number): void {
  model.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh) return;
    const was = open.get(m);
    if (share >= SHUT) { if (!was) { const g = lidded(m.geometry); if (g !== m.geometry) { open.set(m, m.geometry); m.geometry = g; } } }
    else if (was) { if (lids.get(was) === m.geometry) m.geometry = was; open.delete(m); } });
}

/** Lets the head hang by `share`, about the way to the body's right. */
export function hangHead(head: THREE.Object3D, right: THREE.Vector3, share: number): void {
  if (share <= 0) return;
  head.quaternion.premultiply(new THREE.Quaternion().setFromAxisAngle(right.clone().applyQuaternion(head.parent!.getWorldQuaternion(new THREE.Quaternion()).invert()), -HANGS * share));
  head.updateMatrixWorld(true);
}
