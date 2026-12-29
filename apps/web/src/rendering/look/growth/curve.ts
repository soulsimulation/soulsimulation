// The line through a stem's points (#10581): three's own open centripetal one, to the last bit, but what belongs to the stretch
// between two points is worked out once and not for every place asked for; a stem asks for some hundreds.
import * as THREE from 'three';

export class Curve extends THREE.CatmullRomCurve3 {
  /** Twelve numbers a stretch: for x, y and z what stands before 1, t, t² and t³. */
  private readonly by: Float64Array;
  /** `points` stay as they are from here on. */
  constructor(points: THREE.Vector3[]) {
    super(points); const last = points.length - 1; this.by = new Float64Array(12 * last);
    for (let n = 0; n < last; n++) {
      const p1 = points[n], p2 = points[n + 1], p0 = n ? points[n - 1] : new THREE.Vector3().subVectors(p1, p2).add(p1), p3 = n + 2 <= last ? points[n + 2] : new THREE.Vector3().subVectors(p2, p1).add(p2);
      let a = Math.pow(p0.distanceToSquared(p1), 0.25), b = Math.pow(p1.distanceToSquared(p2), 0.25), c = Math.pow(p2.distanceToSquared(p3), 0.25);
      if (b < 1e-4) b = 1; if (a < 1e-4) a = b; if (c < 1e-4) c = b; // points that lie on one another
      (['x', 'y', 'z'] as const).forEach((k, i) => {
        const x0 = p0[k], x1 = p1[k], x2 = p2[k], x3 = p3[k], from = ((x1 - x0) / a - (x2 - x0) / (a + b) + (x2 - x1) / b) * b, to = ((x2 - x1) / b - (x3 - x1) / (b + c) + (x3 - x2) / c) * b;
        this.by.set([x1, from, -3 * x1 + 3 * x2 - 2 * from - to, 2 * x1 - 2 * x2 + from + to], 12 * n + 4 * i);
      });
    }
  }
  override getPoint(t: number, out = new THREE.Vector3()): THREE.Vector3 {
    const last = this.points.length - 1, p = last * t; let n = Math.floor(p), w = p - n; if (w === 0 && n === last) { n = last - 1; w = 1; }
    const { by } = this, o = 12 * n, w2 = w * w, w3 = w2 * w;
    return out.set(by[o] + by[o + 1] * w + by[o + 2] * w2 + by[o + 3] * w3, by[o + 4] + by[o + 5] * w + by[o + 6] * w2 + by[o + 7] * w3, by[o + 8] + by[o + 9] * w + by[o + 10] * w2 + by[o + 11] * w3);
  }
}
