// The reeds on the banks of a placed water (water.mesh.ts: river/1, shore/1), a mesh of their own (#11096). One that would stand
// up through a board, a floor or a building is not drawn, and is again once that is taken away, on an open page too. They
// ask the blocked ground the meadow asks (ecology.mesh.ts); no kind is named.
import type { Entity, WorldModel } from '@souls/world-compiler';
import * as THREE from 'three';
import { shapeHits, throughBoard, type BlockCells } from './block-test.ts';
import { BLOCK_CELL, BLOCK_REACH, blockCellsSteps } from './ecology.mesh.ts';
import type { MeshCtx } from './registry.ts';
import { Soup, h01, rgb, soupMesh } from './soup.ts';

/** A tuft of four: its foot, its size (1: up to 1.8 m tall) and the number its shape hangs on. */
export type Reed = { x: number; y: number; z: number; s: number; seed: number };
const STALKS = 4, tall = (r: Reed, k: number) => (0.9 + h01(r.seed, k, 3) * 0.9) * r.s;
const topOf = (r: Reed) => Math.max(...Array.from({ length: STALKS }, (_, k) => tall(r, k)));

function tuft(soup: Soup, r: Reed) {
  const stalk = rgb('#6f8a3f'), head = rgb('#6b4a2c'), { x, y, z, seed } = r;
  for (let k = 0; k < STALKS; k++) {
    const a = h01(seed, k) * 6.28, d = 0.12 * h01(seed, k, 2), h = tall(r, k);
    const bx = x + Math.cos(a) * d, bz = z + Math.sin(a) * d, lean = (h01(seed, k, 4) - 0.5) * 0.3;
    soup.rod([bx, y - 0.1, bz], [bx + lean, y + h, bz + lean * 0.5], 0.018, stalk, 3);
    if (k < 2) soup.rod([bx + lean * 0.8, y + h * 0.78, bz + lean * 0.4], [bx + lean, y + h * 0.95, bz + lean * 0.5], 0.04, head, 5);
  }
}

/** Whether something of the world stands where the reed does, or lies over it lower than it is tall. */
function covered(cells: BlockCells, r: Reed): boolean {
  for (const s of cells.get(`${Math.floor(r.x / BLOCK_CELL)},${Math.floor(r.z / BLOCK_CELL)}`) ?? []) if ((!s.low || throughBoard(s.low, r.y, topOf(r))) && shapeHits(s, r.x, r.z)) return true;
  return false;
}

type Box = readonly [x0: number, z0: number, x1: number, z1: number];
/** Whether a thing can cover anything in the box: by its outline, or where the thing it stands in stands. */
function near(model: WorldModel, e: Entity, b: Box): boolean {
  let r = e; for (let depth = 0; r.in.parent !== 'world' && depth < 8; depth++) { const up = model.get(r.in.parent); if (!up) break; r = up; }
  const p = (r as { p?: number[] }).p, line = r.shape && 'area' in r.shape ? r.shape.area as number[][] : r.shape && 'path' in r.shape ? r.shape.path as number[][] : p && Number.isFinite(p[0]) && Number.isFinite(p[2]) ? [[p[0], p[2]]] : null;
  if (!line?.length) return true;   // it says no place: asked, always
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity; for (const [x, z] of line) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
  return x0 <= b[2] + BLOCK_REACH && x1 >= b[0] - BLOCK_REACH && z0 <= b[3] + BLOCK_REACH && z1 >= b[1] - BLOCK_REACH;
}

/** The world is looked at again so long after the last look at the earliest, and only when it has changed; for so long in one picture. */
const AGAIN_MS = 1000, LOOK_MS = 1, STEP = 500;

/** The mesh of these reeds: all of them at first, as soon as they are drawn without the ones something covers. */
export function reedMesh(ctx: Pick<MeshCtx, 'model' | 'entity' | 'preview'>, reeds: Reed[], name: string, opts: { shadow?: boolean } = {}): THREE.Mesh | null {
  const soup = new Soup(), from: number[] = [0];
  for (const r of reeds) { tuft(soup, r); from.push(soup.pos.length); }
  const mesh = soupMesh(soup, name, opts); if (!mesh || ctx.preview) return mesh;
  const { model } = ctx, place = mesh.geometry.getAttribute('position') as THREE.BufferAttribute, all = Float32Array.from(place.array), gone = new Uint8Array(reeds.length);
  const box: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const r of reeds) { box[0] = Math.min(box[0], r.x); box[1] = Math.min(box[1], r.z); box[2] = Math.max(box[2], r.x); box[3] = Math.max(box[3], r.z); }
  let around: Entity[] | null = null;
  function* look(): Generator<void, void> {
    const now: Entity[] = [], things = [...model.entities.values()];
    for (let i = 0; i < things.length; i++) { if (i % STEP === STEP - 1) yield; const e = things[i]; if (e.id !== ctx.entity.id && near(model, e, box)) now.push(e); }
    if (around && now.length === around.length && now.every((e, i) => e === around![i])) return;   // nothing near came, went or changed
    const cells = yield* blockCellsSteps(model, 0.6, now, {});
    around = now;
    reeds.forEach((r, i) => {
      const hide = +covered(cells, r); if (hide === gone[i]) return;
      gone[i] = hide;
      // a reed that is not drawn lies in one point: the mesh keeps its size, and its place in the card's memory
      if (hide) for (let o = from[i]; o < from[i + 1]; o += 3) place.array.set([r.x, r.y, r.z], o); else place.array.set(all.subarray(from[i], from[i + 1]), from[i]);
      place.needsUpdate = true;
    });
  }
  let seen: object | null = null, at = -Infinity, work: Generator<void, void> | null = null;
  mesh.onBeforeRender = () => {
    if (!work) {
      const key = model.safetyCacheKey(), t = performance.now(); if (key === seen || t - at < AGAIN_MS) return;
      seen = key; at = t; work = look();
    }
    const until = performance.now() + LOOK_MS;
    do if (work.next().done) { work = null; return; } while (performance.now() < until);
  };
  return mesh;
}
