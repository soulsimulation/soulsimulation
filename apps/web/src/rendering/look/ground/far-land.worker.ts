/// <reference lib="webworker" />
// #9942: works out the far land beside the page. {id, plain | side} -> {id, out}: the arrays are handed over, not copied.
import { farBuffers, farShape, type FarAsk } from './far-shapes.ts';

self.onmessage = (ev: MessageEvent<{ id: number; ask: FarAsk }>) => {
  const { id, ask } = ev.data, post = (out: unknown, give: Transferable[]) => (self as unknown as Worker).postMessage({ id, out }, give);
  try {
    const work = farShape(ask); let r = work.next(); while (!r.done) r = work.next();
    post(r.value, farBuffers(r.value));
  } catch { post(null, []); }
};
