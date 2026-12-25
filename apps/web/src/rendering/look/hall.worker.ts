/// <reference lib="webworker" />
// #10597: which cells lie inside a hall's shell, the plan of the hall, and the light of its lamps, beside the page (hall-away.ts).
// One question, one answer, its arrays given away; null if it failed: then the page works it out itself.
import { DataUtils } from 'three/src/extras/DataUtils.js';   // alone: with all of three round it, this file was 94 KB
import { answered, type FillAsk, type Filled, type ShellAsk } from './hall-work.ts';
import type { KnownShell } from './shell-mask.ts';

self.onmessage = ({ data }: MessageEvent<ShellAsk | FillAsk>) => {
  let out: KnownShell | Filled | null = null; try { out = answered(data, DataUtils.toHalfFloat); } catch { /* the page does it */ }
  const arrays = !out ? [] : 'grid' in out ? [out.cells, out.half] : [out.cells, out.plan?.data];
  (self as unknown as Worker).postMessage(out, arrays.flatMap((a) => a ? [a.buffer as ArrayBuffer] : []));
};
