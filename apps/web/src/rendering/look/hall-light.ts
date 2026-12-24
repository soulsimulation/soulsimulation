// Light inside a closed hall (#9945): what its own walls send back. Under a shell of pale ribs and tinted panes most of the
// light on a rib has met another rib before, or has come through a pane; only a part comes straight from the floor.
//
//   plan    where the hall is and how high, a value a column, from the shell's own mask (shell-mask.ts)
//   seen    the shell once from the middle of the hall, in one even white light: how much of it is frame and how much pane,
//           the frame's own colour, and the colour a pane gives to what comes through it
//   sent    one light for the whole hall, some times a second: the sky through the panes, and the frame's share of what the
//           floor and the lamps throw at it, the times it goes to and fro added up
//
// ground-light.ts draws, and gives the result to the floor, to the grid's rays that meet a wall and to what looks up.
import * as THREE from 'three';
import type { ShellMask } from './shell-mask.ts';

export type HallPlan = { nx: number; nz: number; /** two numbers a column: 1 inside, and the height of the hall there over the box's foot */ data: Float32Array; /** in the hall, not on its floor */ middle: THREE.Vector3; /** m² */ floor: number; /** the highest place, metres over the floor */ high: number };

/** Null: nothing is inside. */
export function hallPlan(mask: Pick<ShellMask, 'at' | 'box' | 'grid'>): HallPlan | null {
  const { box, grid: { nx, ny, nz, dx, dy, dz } } = mask, data = new Float32Array(nx * nz * 2), columns: { x: number; z: number; low: number; top: number }[] = [];
  for (let k = 0; k < nz; k++) for (let i = 0; i < nx; i++) {
    const x = box[0] + (i + 0.5) * dx, z = box[2] + (k + 0.5) * dz; let low = -1, top = 0;
    for (let j = 0; j < ny; j++) if (mask.at(x, box[1] + (j + 0.5) * dy, z)) { if (low < 0) low = j * dy; top = (j + 1) * dy; }
    if (low < 0) continue;
    data[(k * nx + i) * 2] = 1; data[(k * nx + i) * 2 + 1] = top; columns.push({ x, z, low, top });
  }
  if (!columns.length) return null;
  const mean = (of: (c: (typeof columns)[number]) => number) => columns.reduce((s, c) => s + of(c), 0) / columns.length, x = mean((c) => c.x), z = mean((c) => c.z);
  const at = columns.reduce((a, b) => (Math.hypot(b.x - x, b.z - z) < Math.hypot(a.x - x, a.z - z) ? b : a));
  return { nx, nz, data, middle: new THREE.Vector3(at.x, box[1] + at.low + 0.3 * (at.top - at.low), at.z), floor: columns.length * dx * dz, high: Math.max(...columns.map((c) => c.top - c.low)) };
}

/** Pixels along a side of each of the six pictures; first six of the frame, then six of the panes, in rows of six. */
export const SEEN = 48;
/** The directions they look in, and what is up in them. */
export const LOOKS: readonly (readonly [number, number, number])[] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0], [0, -1, 0]];
export const upFor = (n: number): readonly [number, number, number] => (n < 4 ? [0, 1, 0] : [0, 0, 1]);

export type ShellSeen = { /** How much of what is seen over the floor is frame. */ share: number; /** Its own colour, times that share. */ frame: THREE.Color; /** The share of the light behind the panes that comes through, times theirs. */ pane: THREE.Color; /** What thick panes give, inside, of the light that falls on them from without, times their share. */ glow?: THREE.Color };
/** Sums up those pictures: four numbers a pixel, own colour and cover. */
export function sumShell(data: ArrayLike<number>): ShellSeen {
  const eye = new THREE.PerspectiveCamera(90, 1), dir = new THREE.Vector3(), frame = new THREE.Color(0, 0, 0), pane = new THREE.Color(0, 0, 0); let all = 0, share = 0;
  for (let n = 0; n < 6; n++) {
    eye.up.set(...upFor(n)); eye.lookAt(...LOOKS[n]); eye.updateMatrixWorld();
    for (let j = 0; j < SEEN; j++) for (let i = 0; i < SEEN; i++) {
      const u = (i + 0.5) / SEEN * 2 - 1, v = (j + 0.5) / SEEN * 2 - 1, w = (1 + u * u + v * v) ** -1.5;
      if (dir.set(u, v, -1).normalize().applyQuaternion(eye.quaternion).y < 0) continue;   // the floor's half
      const f = (j * SEEN * 6 + n * SEEN + i) * 4, p = f + SEEN * SEEN * 6 * 4, cover = Math.min(1, data[f + 3]), veil = Math.min(1, data[p + 3]), through = w * (1 - cover);
      all += w; share += w * cover;
      frame.r += w * cover * data[f]; frame.g += w * cover * data[f + 1]; frame.b += w * cover * data[f + 2];
      pane.r += through * (1 - veil + veil * data[p]); pane.g += through * (1 - veil + veil * data[p + 1]); pane.b += through * (1 - veil + veil * data[p + 2]);
    }
  }
  return { share: share / all, frame: frame.multiplyScalar(1 / all), pane: pane.multiplyScalar(1 / all) };
}
type Glass = { thickness?: number; body?: number };
/** Thick coloured panes, each corner with its glass's metres in `_pane` and its colour (the record's `glass`): what they leave
 *  of light that comes through, and what glows in them of light that falls on them. Null: there are none, they are a film. */
export function thickPanes(meshes: readonly THREE.Mesh[], { thickness = 0, body = 0 }: Glass): { through: THREE.Color; glow: THREE.Color } | null {
  const through = new THREE.Color(0, 0, 0), glow = new THREE.Color(0, 0, 0), c = new THREE.Color(); let n = 0;
  if (thickness > 0) for (const { geometry: { attributes: { color, _pane: pane } }, material } of meshes) {
    if (!color || !pane) continue;
    const own = (material as THREE.MeshStandardMaterial).color;
    for (let i = 0, step = Math.max(1, Math.floor(color.count / 512)); i < color.count; i += step) {
      const way = (pane.getX(i) || thickness) / thickness, left = (v: number) => Math.max(v, 0.002) ** way;
      c.setRGB(left(color.getX(i) * own.r), left(color.getY(i) * own.g), left(color.getZ(i) * own.b)); through.add(c); n++;
      const deep = body * (Math.max(c.r, c.g, c.b) - Math.min(c.r, c.g, c.b));
      glow.r += deep * c.r ** 1.5; glow.g += deep * c.g ** 1.5; glow.b += deep * c.b ** 1.5;
    }
  }
  return n ? { through: through.multiplyScalar(0.92 / n), glow: glow.multiplyScalar(1 / n) } : null;
}
/** The same shell with panes like that. */
export const withThickPanes = (seen: ShellSeen, panes: ReturnType<typeof thickPanes>): ShellSeen => panes
  ? { ...seen, pane: panes.through.clone().multiplyScalar(1 - seen.share), glow: panes.glow.clone().multiplyScalar(1 - seen.share) } : seen;
/** What clean glass throws back of light from all sides. */
const GLASS_BACK = 0.09;
/** The light the shell sends to a side that sees nothing but the shell, for one of each light that comes to it: `floor`, what the
 *  floor sends up; `lamps`, what the lamps throw on the shell; `sky`, what is behind the panes; all as light on a flat side; and
 *  `sun`, its light on the panes, the mean of all of them. The hall's light is the sum of these times what is there. */
export function hallGives({ share, frame, pane, glow }: ShellSeen, { floor, high }: Pick<HallPlan, 'floor' | 'high'>): Record<'floor' | 'lamps' | 'sky' | 'sun', THREE.Color> {
  const sees = 1 / (1 + (high * high * Math.PI) / floor);   // the floor's part of what the shell looks at, for a cap of that height over it
  const out = { floor: new THREE.Color(), lamps: new THREE.Color(), sky: new THREE.Color(), sun: new THREE.Color() };
  for (const c of ['r', 'g', 'b'] as const) { const back = frame[c] + GLASS_BACK * (1 - share), all = 1 - back * (1 - sees), glows = glow?.[c] ?? 0; out.floor[c] = back * sees / all; out.lamps[c] = back / all; out.sky[c] = (pane[c] + glows) / all; out.sun[c] = glows / all; }
  return out;
}
/** The mean over the panes of a dome of the sun's light on them; `up`: the sine of its height. */
export const onDome = (up: number) => Math.max(0, 1 + up) / 4;
