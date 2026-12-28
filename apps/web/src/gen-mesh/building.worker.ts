/// <reference lib="webworker" />
// Lane W1: a building's geometry (building-buffers.ts buildingBuffers) off the main thread during a world's first build.
// Messages: {id, job} -> {id, out} (out's float arrays transferred), out null when it failed (the page builds it itself).
// #10723: and, in workers of their own from this same file, a painted soft ground's (soft-lay.ts laidBeside): {hello} -> {ready};
// {id, lay, tiles} -> {id, out}, likewise.
import { buildingBuffers, type BuildingJob } from './building-buffers.ts';
import { laidBeside, type LandTiles, type SoftLay } from './soft-lay.ts';

const land = new Map<string, Float32Array>(), post = (m: unknown, t: Transferable[] = []) => (self as unknown as Worker).postMessage(m, t);
self.onmessage = (ev: MessageEvent<{ id: number; job: BuildingJob } | { id: number; lay: SoftLay; tiles: LandTiles } | { hello: true }>) => {
  const m = ev.data; if ('hello' in m) { post({ ready: true }); return; }
  try {
    if ('lay' in m) { const out = laidBeside(m.lay, m.tiles, land); post({ id: m.id, out }, out ? [out.position.buffer, out.normal.buffer, out.color.buffer, ...(out.index ? [out.index.buffer] : [])] : []); return; }
    const out = buildingBuffers(m.job);
    post({ id: m.id, out }, out.raw.flatMap((r) => [r.p.buffer, r.n.buffer, r.c.buffer] as Transferable[]));
  } catch {
    post({ id: m.id, out: null });
  }
};
