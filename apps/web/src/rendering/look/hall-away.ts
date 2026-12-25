// #10597: what the light in a hall needs before it can be shown: which cells lie inside its shell (shell-mask.ts), the plan of the hall
// (hall-light.ts) and the light of its lamps (light-volume.ts). It is up to half a second of plain arithmetic, and a frame spares two
// milliseconds: so a worker does it (hall.worker.ts), beside the page and before its cover goes. Here the shell's arrays are copied, a little
// at a time, and what comes back is taken in. Without a worker, or if it fails, the same is worked out here as ever, with the same result.
import { copied, type Plain } from './ceramic/beside.ts';
import { sliced } from './ceramic/curvature.ts';
import { lampsFill, shellPart, type FillAsk, type Filled, type FillOptions, type HallPart, type ShellAsk } from './hall-work.ts';
import { volumeGrid, type ToHalf, type VolumeBox, type VolumeLamp } from './light-volume.ts';
import { ShellMask, type KnownShell } from './shell-mask.ts';
import { seat } from './worker-seats.ts';

/** A piece of work: `step(ms)` until it returns true, then `value`. `end` lets go of it, done or not. */
export type Job<T> = { step(ms: number): boolean; readonly value: T | null; end(): void };

const ownWorker = (): Worker | null => { try { return typeof Worker === 'undefined' || typeof document === 'undefined' ? null : new Worker(new URL('./hall.worker.ts', import.meta.url), { type: 'module' }); } catch { return null; } };

/** Which cells lie inside, and the plan of the hall. `now`: a still picture, here and at once. */
export function shellJob(box: VolumeBox, cell: number, parts: readonly HallPart[], seal: number, now = false, make = ownWorker): Job<ShellMask> {
  const grid = volumeGrid(box, cell), here = (): Job<ShellMask> => { const value = new ShellMask(box, grid, parts.map((p) => shellPart(p.points, p.by)), seal); return { step: (ms) => value.step(ms), value, end() {} }; };
  if (now) return here();
  const copy = sliced(function* () {
    const once = new Map<object, Plain>(), all: Plain[] = []; // the copies of one mesh share its arrays
    for (const { points, raw, by } of parts) { let own = once.get(points); if (!own) once.set(points, own = yield* copied(points, raw)); all.push({ at: own.at, index: own.index, by: [...by] }); }
    return all;
  }());
  return away<ShellAsk, KnownShell, ShellMask>((ms) => copy(ms) ? { ask: { what: 'shell', box, cell, seal, parts: copy.value! }, give: [...new Set(copy.value!.flatMap((p) => [p.at.buffer, p.index.buffer]))] } : null,
    (known) => new ShellMask(box, grid, [], seal, known), here, make);
}
/** The light of the lamps, dark outside `shell`. */
export function fillJob(box: VolumeBox, lamps: readonly VolumeLamp[], { cell, reach, soft, limit, houses }: FillOptions, shell: ShellMask | null, seal: number, toHalf: ToHalf, now = false, make = ownWorker): Job<Filled> {
  const options = { cell, reach, soft, limit, houses }, here = (): Job<Filled> => { const value = lampsFill(box, lamps, options, shell, toHalf); return { step: (ms) => value.step(ms), value, end() {} }; };
  if (now) return here();
  return away<FillAsk, Filled, Filled>(() => ({ ask: { what: 'fill', box, lamps, options, seal, shell: shell && { cells: shell.cells, closed: shell.closed, plan: null } }, give: [] }), (filled) => filled, here, make);
}

/** `ready` gives what is asked, once it is there, and the arrays that go away with it; `here` does the same work on the page. */
function away<Ask, Answer, T>(ready: (ms: number) => { ask: Ask; give: ArrayBufferLike[] } | null, taken: (answer: Answer) => T, here: () => Job<T>, make: () => Worker | null): Job<T> {
  let value: T | null = null, own: Job<T> | null = null, sent = false, ended = false, worker: Worker | null = null, leave = () => {}, giveUp = () => {};
  const rest = () => { worker?.terminate(); worker = null; giveUp(); leave(); }, fail = () => { rest(); if (!ended && value === null) own ??= here(); };
  return {
    step(ms) {
      if (ended) return false; if (own) return own.step(ms); if (sent) return value !== null;
      const all = ready(ms); if (!all) return false; sent = true;
      giveUp = seat((free) => {
        leave = free; if (!(worker = make())) { fail(); return; }
        worker.onmessage = ({ data }: MessageEvent<Answer | null>) => { try { if (data) value = taken(data); } catch { /* then here */ } if (value === null) fail(); else rest(); };
        worker.onerror = worker.onmessageerror = fail;
        try { worker.postMessage(all.ask, all.give as Transferable[]); } catch { fail(); }
      }, 0);
      return false;
    },
    get value() { return own ? own.value : value; },
    end() { ended = true; rest(); own?.end(); },
  };
}
