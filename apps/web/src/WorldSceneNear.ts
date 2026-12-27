import * as THREE from 'three';
import { WorldRenderedVisibility } from './WorldRenderedVisibility.ts';

/** #11356: the part of the drawn scene one look at a shot can meet: what comes within `radius` m of the lens, or within
 *  `beside` m of a line from it to one of `ends`. The scene is walked in pieces, each ending by a given time, so a look
 *  over a whole town costs a slow device a few milliseconds a picture, over some pictures. Matrices are those of the
 *  frame last drawn; what is asked of `seen` then meets the listed things alone. */
export class SceneNear {
  readonly seen = new WorldRenderedVisibility();
  private roots: readonly THREE.Object3D[] = []; private stack: THREE.Object3D[] = [];
  private near: THREE.Object3D[] = []; private all: THREE.Object3D[] = [];
  private eye = new THREE.Vector3(); private lines: THREE.Line3[] = []; private radius = 0; private beside = 0;
  private ball = new THREE.Sphere(); private at = new THREE.Vector3();
  private listed = false; private found = false; private ends: readonly (readonly number[])[] = [];

  begin(roots: readonly THREE.Object3D[], eye: readonly number[], radius: number, ends: readonly (readonly number[])[], beside: number): void {
    this.roots = roots; this.eye.fromArray(eye); this.radius = radius; this.beside = beside; this.ends = ends;
    this.lines = ends.map((e) => new THREE.Line3(this.eye.clone(), new THREE.Vector3().fromArray(e)));
    this.near = []; this.all = []; this.listed = this.found = false;
    this.stack = [...new Set(roots)].filter((r) => { for (let p = r.parent; p; p = p.parent) if (!p.visible) return false; return true; }).reverse();
  }
  /** Another look at what was found last: nothing is walked again (false: there is nothing yet). */
  again(): boolean { if (!this.found) return false; this.seen.list(this.roots, this.near); return true; }
  /** Goes on with the walk, and with what the first rays would make in one go, until `until` (performance.now()), at least
   *  one piece of it; true: all is ready. */
  ready(until: number): boolean {
    while (this.stack.length) {
      for (let n = 0; n < 64 && this.stack.length; n++) {
        const o = this.stack.pop()!; if (!o.visible) continue;
        if ((o as THREE.Mesh).isMesh && o.userData.cameraTransparent !== true) { this.all.push(o); if (this.meets(o as THREE.Mesh)) this.near.push(o); }
        for (let k = o.children.length - 1; k >= 0; k--) this.stack.push(o.children[k]);
      }
      // (what comes next is one piece: it gets a picture of its own)
      if (!this.stack.length || performance.now() >= until) return false;
    }
    if (!this.listed) { this.seen.list(this.roots, this.near, this.all); this.listed = true; this.all = []; return false; }
    const eye = this.eye.toArray();
    return this.found = this.seen.warm(this.ends.length ? this.ends.map((e) => ({ near: [eye], eye, target: e })) : [{ near: [eye], eye, target: eye }], this.radius, until);
  }
  private meets(o: THREE.Mesh): boolean {
    const own = (o as THREE.InstancedMesh).isInstancedMesh ? (o as THREE.InstancedMesh).boundingSphere : o.geometry.boundingSphere;
    if (!own) return true;
    const { center, radius } = this.ball.copy(own).applyMatrix4(o.matrixWorld);
    if (!(center.distanceTo(this.eye) > radius + this.radius)) return true;
    return this.lines.some((l) => l.closestPointToPoint(center, true, this.at).distanceTo(center) <= radius + this.beside);
  }
  reset(): void { this.seen.reset(); this.roots = []; this.stack = []; this.near = []; this.all = []; this.lines = []; this.found = false; }
}
