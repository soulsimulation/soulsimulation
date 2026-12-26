// #11010: whether the page's early stream reader (early-stream.ts) still has to start, for the mount (../mount-root.ts), which gives it a
// moment. A file of its own because the mount needs nothing else of the reader.
let running: Promise<void> | null = null;
/** Settles once the early reader's worker runs, or has failed; null where there is nothing to wait for (no stream, or it runs). */
export const readerRuns = (): Promise<void> | null => running;
/** A reader is being made: call what this returns when its worker runs or has failed. */
export function readerStarts(): () => void {
  let tell = () => {};
  const mine = running = new Promise<void>((done) => { tell = done; });
  return () => { if (running === mine) running = null; tell(); };
}
