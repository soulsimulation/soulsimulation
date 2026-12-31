// What a creator's `look` at the inside of a house asks of the drawn page (#11663): rays through what is drawn, and the shot's camera held with
// its lens and its cut (LiveWorld's `__shotCamera`, the near plane of depth-fit.ts). The choice of the pictures is v2-engine/rooms.ts.
import * as THREE from 'three';
import { layerId } from '../v2-engine/entity-id.ts';
import { placedOf } from '../v2-engine/world-state.ts';
import type { CaptureNode, RoomKit } from '../v2-engine/capture.ts';
import { counted, insideOf, type InsideAim, type RoomPage } from '../v2-engine/rooms.ts';

type Model = { entities: ReadonlyMap<string, { def: string; s?: number }>; resolvedDef(ref: string): { size?: { box?: readonly number[] } } | null | undefined };
/** A thing smaller than this across, or lower, has no room in it, m. */
const ROOMY = 2.4, HIGH = 2.2;
/** A ray to a thing ends this far before it, m: what it meets there is the thing itself. */
const SHORT = 0.6;

export function shotRooms({ camera, controls, roots, model, nodes, lens }: { camera: THREE.PerspectiveCamera; controls: { target: THREE.Vector3 };
  roots: () => readonly THREE.Object3D[]; model: () => unknown; nodes: () => unknown; lens: (fov: number) => void }): RoomKit {
  const ray = new THREE.Raycaster(), DOWN = new THREE.Vector3(0, -1, 0), UP = new THREE.Vector3(0, 1, 0), host = globalThis as { __shotCamera?: unknown };
  const met = (from: THREE.Vector3, way: THREE.Vector3, far: number) => { ray.set(from, way); ray.near = 0; ray.far = far; ray.camera = camera; return ray.intersectObjects(roots() as THREE.Object3D[], true).filter((h) => (h.object as THREE.Mesh).isMesh); };
  const page: RoomPage = {
    aspect: () => camera.aspect,
    clear(a, b) { const from = new THREE.Vector3(...a), way = new THREE.Vector3(...b).sub(from), far = way.length() - SHORT; return far <= 0.05 || !met(from, way.normalize(), far).length; },
    drawn(id) {
      const all = nodes() as ReadonlyMap<string, CaptureNode> | null, n = all?.get(id), m = model() as Model | null, e = n && m?.entities.get(layerId(n)), box = e && m!.resolvedDef(e.def)?.size?.box, w = box && placedOf(all!, id);
      if (!w || !box) return null;
      const [bx, by, bz] = box.map((v) => v * (e!.s ?? 1)) as [number, number, number], c = Math.cos(w.yaw), s = Math.sin(w.yaw);
      if (Math.min(bx, bz) < ROOMY || by < HIGH) return null;
      const ring = ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(([u, v]): [number, number] => [w.p[0] + (c * u * bx + s * v * bz) / 2, w.p[2] + (c * v * bz - s * u * bx) / 2]);
      return { ring, down: (x, z) => met(new THREE.Vector3(x, w.p[1] + by + 1, z), DOWN, by + 1.5).map((h) => h.point.y), up: (x, y, z) => met(new THREE.Vector3(x, y, z), UP, 13)[0]?.distance ?? Infinity };
    },
    hold(aim: InsideAim | null) {
      if (!aim) { delete host.__shotCamera; lens(45); return; }
      camera.position.fromArray(aim.eye); controls.target.fromArray(aim.target); camera.up.set(0, 1, 0); camera.lookAt(controls.target);
      host.__shotCamera = { eye: aim.eye, at: aim.target, lifted: 0, closer: 0, raised: 0, fov: aim.fov, ...(aim.cut === undefined ? {} : { cut: aim.cut }) };
    },
  };
  return { page, insideOf, counted };
}
