/// <reference lib="webworker" />
// #10212: a kind of plant grown beside the page, so that it stands there before the arrival card goes and no frame waits for
// it. {args, rule, levels} -> {plants}: null when it failed (then the page grows it itself).
import { packed, type GrownKind, type Packed } from './plan.ts';

self.onmessage = (ev: MessageEvent<{ args: unknown; rule: GrownKind; levels: readonly number[] }>) => {
  const { args, rule, levels } = ev.data; let plants: Packed[][] | null = null;
  try { plants = packed(args, rule, levels); } catch { /* the page tries itself */ }
  const all = (plants ?? []).flatMap((p) => p.flatMap((g) => g.levels.flatMap((l) => [l.index, ...Object.values(l.parts).map((a) => a.array)])));
  (self as unknown as Worker).postMessage({ plants }, [...new Set(all.map((a) => a.buffer as ArrayBuffer))]);
};
