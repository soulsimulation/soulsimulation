// A page module may set a long timer that no test waits for: the arrival card's 30 s, a worker's idle minute. In a test it
// kept the process alive after the last test: six files stood still for 30 to 60 s each (29 Dec 2026). A timer of 10 s or
// more does not keep a test's process alive. node --test-force-exit is no way to do this: it ends the process before a
// test that is registered after an await, and reads as a pass.
export const IDLE_MS = 10_000;
const real = globalThis.setTimeout;
globalThis.setTimeout = Object.assign((run, ms, ...args) => {
  const timer = real(run, ms, ...args);
  if (ms >= IDLE_MS) timer.unref();
  return timer;
}, real);
