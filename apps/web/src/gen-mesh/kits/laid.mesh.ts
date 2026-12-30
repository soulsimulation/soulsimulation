import * as THREE from 'three';
import { kitArgs } from '@souls/generators';
import { buildKit } from '../kit.mesh.ts';
import type { MeshCtx } from '../registry.ts';
import { piecesOf, watchLaid, pieceAt, SLIDE_MS, type Laid, type Piece } from './laid.ts';

/** The group of `entity`'s pieces, kept as the world has them while it is drawn. `live` false (a preview, a recorded
 *  capture): once, each where its way ends. */
export function laidGroup(entity: string, l: Laid, ctx: Pick<MeshCtx, 'materials' | 'tint'>, live = true): THREE.Group {
  const root = new THREE.Group(), made = new Map<string, THREE.Object3D | null>(), drawn = new Map<Piece, THREE.Object3D>();
  root.name = 'laid';
  const model = (value: number): THREE.Object3D | null => {
    const key = String(value);
    if (!made.has(key)) {
      const v = l.values[key], shapes = v?.shapes.map((s) => ({ ...(s as object), tint: v.tint })), args = shapes ? kitArgs.safeParse({ shapes }) : null;
      made.set(key, args?.success ? buildKit(args.data, ctx) : null);
    }
    return made.get(key)!;
  };
  let frame = 0;
  const draw = () => {
    frame = 0;
    const now = live ? performance.now() : Infinity, pieces = piecesOf(entity); // a picture is kept: no piece on its way, none that was taken
    let moving = false;
    for (const [p, o] of drawn) if (!pieces.includes(p)) { root.remove(o); drawn.delete(p); }
    for (const p of pieces) {
      const at = pieceAt(l, p, now);
      let o = drawn.get(p);
      if (!at) { if (o) { root.remove(o); drawn.delete(p); } continue; }
      if (!o) { const m = model(p.value); if (!m) continue; o = m.clone(); o.rotation.y = l.values[p.value].yaw ?? 0; o.userData.cell = p.cell; o.userData.value = p.value; drawn.set(p, o); root.add(o); }
      // the layer stops looking at a thing that stands still (WorldEntityLayer `freeze`), so what moves on it is placed here
      o.position.set(...at); o.updateMatrix(); o.updateMatrixWorld(true);
      moving ||= p.gone !== undefined || (p.from !== undefined && now < p.at + SLIDE_MS);
    }
    if (moving && live) root.userData.renderDynamic = true; else delete root.userData.renderDynamic; // merged with what stands still only when it does
    if (moving && live && typeof requestAnimationFrame === 'function') frame = requestAnimationFrame(draw);
  };
  if (live) {
    watchLaid(entity, { redraw: () => { if (!frame) draw(); }, dispose: () => {
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      root.clear();
      for (const m of made.values()) m?.traverse((o) => (o as THREE.Mesh).geometry?.dispose()); // every piece of a value shares its geometry
    } });
  }
  draw();
  return root;
}
