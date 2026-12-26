import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { buildSliceMs, nextTask, STARVED_MS } from './next-task.ts';

const g = globalThis as { scheduler?: unknown }, was = g.scheduler;
afterEach(() => { g.scheduler = was; });
type Post = { priority: string; delay?: number };

test('#8116: a background step on a page that is never quiet still runs, before what is queued', async () => {
  const asked: Post[] = [];
  // a busy page: a background task never runs, one that goes first runs after its delay
  g.scheduler = { postTask: (f: () => void, o: Post) => { asked.push(o); return o.priority === 'background' ? new Promise<void>(() => {}) : new Promise<void>((r) => setTimeout(() => { f(); r(); }, o.delay ?? 0)); } };
  let done = false; const limit = new Promise<void>((r) => setTimeout(r, 1000));
  await Promise.race([nextTask().then(() => { done = true; }), limit]);
  assert.equal(done, true, 'the step ran');
  assert.deepEqual(asked, [{ priority: 'background' }, { priority: 'user-blocking', delay: STARVED_MS }]);
});

test('on a quiet page the step runs at background priority, without the wait', async () => {
  g.scheduler = { postTask: (f: () => void, o: Post) => new Promise<void>((r) => { if (o.priority === 'background') setTimeout(() => { f(); r(); }, 0); }) };
  await nextTask();
});

test('an ordinary step asks once; a browser without a scheduler uses a message task', async () => {
  const asked: Post[] = [];
  g.scheduler = { postTask: (f: () => void, o: Post) => { asked.push(o); f(); return Promise.resolve(); } };
  await nextTask('user-visible'); assert.deepEqual(asked, [{ priority: 'user-visible' }]);
  g.scheduler = undefined; await nextTask();
});

test("#8116: a build's step runs as long as it waited: 50 ms on a quiet page, at most 500", () => {
  for (const [waited, ms] of [[0, 50], [12, 50], [90, 90], [350, 350], [5000, 500]]) assert.equal(buildSliceMs(waited!), ms);
});

test('#8116: the build has at least half of the time, however many tasks a crowd queues', async () => {
  // a page's main thread as a queue in a pretend clock: `load` ordinary tasks of 60 ms are always waiting
  for (const load of [1, 10, 100]) {
    let clock = 0, others = 0, built = 0, dueAt = 0, go = () => {};
    g.scheduler = { postTask: (_f: () => void, o: Post) => new Promise<void>((r) => { if (o.priority === 'user-blocking') { dueAt = clock + (o.delay ?? 0); go = r; } }) };
    const real = performance.now; performance.now = () => clock;
    try {
      let waited = 0;
      for (let step = 0; step < 50; step++) {
        const ms = buildSliceMs(waited); clock += ms; built += ms;
        const turn = nextTask();
        let queued = load;
        while (clock < dueAt) { clock += 60; others += 60; queued--; }   // the ordinary tasks under way until the step is due
        assert.ok(load < 10 || queued > 0, 'the queue is not waited for');
        go(); waited = await turn;
      }
      assert.ok(built / (built + others) >= 0.45, `${load} waiting: the build has ${(100 * built / (built + others)).toFixed(0)} %`);
    } finally { performance.now = real; }
  }
});
