/// <reference lib="webworker" />
// Where the nearest of what holds the panes is, for each vertex of a glazed shape, off the page's thread (#9607, shapes.ts).
// Messages: an Ask (beside.ts) -> { id, out } (out transferred; null where it failed: the page then works it out itself).
import { answered, type Ask } from './beside.ts';

self.onmessage = ({ data }: MessageEvent<Ask>) => {
  let out: Int16Array | null = null; try { out = answered(data); } catch { /* the page does it */ }
  (self as unknown as Worker).postMessage({ id: data.id, out }, out ? [out.buffer] : []);
};
