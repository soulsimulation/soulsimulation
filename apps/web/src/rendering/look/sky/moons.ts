// The turning sky (#9997): the axis it turns about, the stars on it, and two small moons for a sky of Mars. Both moons go
// round over the equator: the near one overtakes the turning ground and crosses from west to east in some four hours, the
// far one hardly moves. All of it is a plain function of the world's clock.
import * as THREE from 'three';
import { drawnPart } from '../../../start/drawn-part.ts';

type Astro = typeof import('../../../atmosphere/astro.ts');
/** The page's own sun model. Asked for when a sky first needs it: it reads the page's address as it loads. */
let astro: Astro | null = null, asked: Promise<void> | null = null;
export const loadTurning = () => (asked ??= drawnPart('Turning sky', () => import('../../../atmosphere/astro.ts')).then((m) => { astro = m; }));

const TURN = Math.PI * 2, STARS = 24 / 23.9345;   // turns of the stars in a day
/** Hours each takes to come back over the same place, and where it stands at the clock's zero. */
const NEAR = { hours: -11.12, from: -0.17 }, FAR = { hours: 131.4, from: 2.08 };
export type Turning = { pole: THREE.Vector3; hour: number; near: THREE.Vector3; far: THREE.Vector3 };
export const turning = (): Turning => ({ pole: new THREE.Vector3(), hour: NaN, near: new THREE.Vector3(), far: new THREE.Vector3() });
const a = new THREE.Vector3(), b = new THREE.Vector3(), level = new THREE.Vector3(), whole = new THREE.Matrix4();

/** Everything at this time (ms of the world's clock), the stars into `stars`; false while it cannot be told. */
export function turnSky(ms: number, out: Turning, stars: THREE.Matrix3): boolean {
  if (!astro) { void loadTurning(); return false; }
  const hours = ms / 3600e3, { civilIso, skyBodies } = astro;
  if (out.hour !== Math.floor(hours)) {
    // the sun goes round on a circle, and the axis stands upright on the plane of it: three places of the sun give it
    const [p, q, r] = [0, 6, 12].map((h) => skyBodies(civilIso(ms + h * 3600e3))?.sun); if (!p || !q || !r) return false;
    out.pole.copy(a.copy(q).sub(p)).cross(b.copy(r).sub(q)).normalize(); out.hour = Math.floor(hours);
  }
  level.set(-out.pole.z, 0, out.pole.x); if (level.lengthSq() < 1e-6) level.set(1, 0, 0);   // where the moons' path meets the horizon
  for (const [to, m] of [[out.near, NEAR], [out.far, FAR]] as const) to.copy(level).normalize().applyAxisAngle(out.pole, ((hours / m.hours) % 1) * TURN + m.from);
  stars.setFromMatrix4(whole.makeRotationAxis(out.pole, -((hours / 24 * STARS) % 1) * TURN));
  return true;
}
