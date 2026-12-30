/// <reference lib="webworker" />
// Lane W1: a building's geometry (building-buffers.ts buildingBuffers) off the main thread during a world's first build.
// Messages: {id, job} -> {id, out} (out's float arrays transferred), out null when it failed (the page builds it itself).
import { buildingBuffers, type BuildingJob } from './building-buffers.ts';
import { packRaw } from './building-kit.ts';

self.onmessage = (ev: MessageEvent<{ id: number; job: BuildingJob }>) => {
  const { id, job } = ev.data;
  try {
    const made = buildingBuffers(job), out = { ...made, raw: packRaw(made.raw) };   // packed here, so the page has nothing left to turn
    (self as unknown as Worker).postMessage({ id, out }, out.raw.flatMap((r) => [r.p.buffer, r.n.buffer, r.c.buffer]));
  } catch {
    (self as unknown as Worker).postMessage({ id, out: null });
  }
};
