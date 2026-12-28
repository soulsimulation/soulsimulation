/// <reference lib="webworker" />
// #10723: the corners of painted soft grounds (soft-ground.ts laySoft) off the main thread during a world's first build.
// Messages: {ground} once, the land they lie on; {id, lay} -> {id, out} (its arrays transferred), out null when it failed
// (the page lays it itself). The heights come from the same recipe as the page's, so the corners are the same to the bit.
import { Terrain } from '../../../../packages/ground/src/tiles.ts';
import type { Ground } from '../../../../packages/ground/src/types.ts';
import { cornersOf, laySoft, type SoftLay } from './soft-ground.ts';

let land: Terrain | null = null;
self.onmessage = (ev: MessageEvent<{ ground: Ground } | { id: number; lay: SoftLay }>) => {
  if ('ground' in ev.data) { land = new Terrain(ev.data.ground); return; }
  const { id, lay } = ev.data, post = (m: unknown, t: Transferable[] = []) => (self as unknown as Worker).postMessage(m, t);
  try {
    const steps = laySoft(lay, (x, z) => land!.sample(x, z)); let r = steps.next(); while (!r.done) r = steps.next();
    const out = cornersOf(r.value.made()); post({ id, out }, out ? [out.position.buffer, out.normal.buffer, out.color.buffer, ...(out.index ? [out.index.buffer] : [])] : []);
  } catch { post({ id, out: null }); }
};
