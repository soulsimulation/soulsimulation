type Scheduler = { postTask?: (f: () => void, o: { priority: string; delay?: number }) => Promise<void> };

/** How long a background step waits for a quiet moment before it takes its turn among the others. */
export const STARVED_MS = 30;

/** Continue after every other queued task: at background priority where the browser has a task scheduler (Chrome: the
 *  socket's large join messages are read in many small tasks, each needing a turn), else after one message task.
 *  #8116: a page that is never quiet (200 Souls' stream and poses fill the main thread) ran no background task but about
 *  one a second, and the world's first build, 50 ms a step, was not done after five minutes: after `STARVED_MS` the step
 *  goes before everything still queued, so it waits for the task under way and never for the length of the queue, which
 *  grows with the crowd. Resolves to how long it waited, ms. */
export async function nextTask(priority: 'background' | 'user-visible' = 'background'): Promise<number> {
  const from = performance.now();
  await turn(priority);
  return performance.now() - from;
}
/** How long the next step of a build behind the arrival card may run after it waited `waited` ms: as long as it waited, so
 *  the build has at least half of the page's time whatever the crowd does (at most 500 ms at once: a tab in the
 *  background waits for minutes). */
export const buildSliceMs = (waited: number): number => Math.min(500, Math.max(50, waited));

function turn(priority: 'background' | 'user-visible'): Promise<void> {
  const sched = (globalThis as { scheduler?: Scheduler }).scheduler, nothing = () => {};
  if (sched?.postTask) return priority !== 'background' ? sched.postTask(nothing, { priority })
    : Promise.race([sched.postTask(nothing, { priority }), sched.postTask(nothing, { priority: 'user-blocking', delay: STARVED_MS })]);
  if (typeof MessageChannel === 'undefined') return new Promise((r) => setTimeout(r, 0));
  return new Promise((r) => { const ch = new MessageChannel(); ch.port1.onmessage = () => { ch.port1.close(); r(); }; ch.port2.postMessage(0); });
}
