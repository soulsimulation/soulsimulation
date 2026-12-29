// The fields of soft patches that lie over the land, in the page's shader and here alike.
// The realism ground shader's lush / sun-dried macro field (WorldEdenRealism.ts edenHash / edenNoise), so a blade takes
// the tone of the turf it stands in.
const fr = Math.fround, fract = (v: number) => v - Math.floor(v);
function edenHash(x: number, y: number) { let px = fract(fr(x * 123.34)), py = fract(fr(y * 456.21)); const d = px * (px + 45.32) + py * (py + 45.32); px = fr(px + d); py = fr(py + d); return fract(fr(px * py)); }
export function edenNoise(x: number, y: number) {
  const ix = Math.floor(x), iy = Math.floor(y); let fx = x - ix, fy = y - iy; fx = fx * fx * (3 - 2 * fx); fy = fy * fy * (3 - 2 * fy);
  const a = edenHash(ix, iy), b = edenHash(ix + 1, iy), c = edenHash(ix, iy + 1), d = edenHash(ix + 1, iy + 1);
  return a + (b - a) * fx + (c + (d - c) * fx - (a + (b - a) * fx)) * fy;
}
export const realismMacro = (x: number, z: number) => edenNoise(x * 0.045, z * 0.045) * 0.65 + edenNoise(x * 0.14 + 7.3, z * 0.14 + 7.3) * 0.35;
