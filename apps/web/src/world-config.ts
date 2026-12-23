// The settings a world's page opens with (/v1/config, main.tsx WorldRoot): asked for until they come (#9882).
import { WorldBootstrapError } from './world-discovery.ts';

/** How long one try has, as the list of worlds, and when it is let go; the wait before the next, for the first so many,
 *  and after those; and when the page says that none came. */
export const TRY_MS = 5000, DROP_MS = 30_000, BETWEEN_MS = 3000, TRIES = 20, SLOW_MS = 15_000, SAY_MS = 10_000;

/** `first` is the answer the page carries or asked for as it was entered, if any; `ask` asks afresh. The settings go to
 *  `got`, once. `said` is called at most once: after 10 s without them, while the tries go on (after the first 20 slower,
 *  and only while the page is `visible`), or at once when the answer is that there is no such world, which ends them. A
 *  try past its time is followed by the next and still counts when its answer comes, so a slow line gets its settings too;
 *  after 30 s it is let go, so that requests that hang never take all the connections a browser has for one host. */
export function worldConfig<T>({ first, ask, read, got, said, visible = () => document.visibilityState !== 'hidden' }: { first: () => Promise<Response> | null;
  ask: (signal: AbortSignal) => Promise<Response>; read: (answer: Response) => Promise<T>; got: (settings: T) => void; said: (why: unknown) => void; visible?: () => boolean }): void {
  const open = new Set<AbortController>(); let tries = 0, done = false, told = false, why: unknown = new Error('no answer');
  const tell = () => { if (!told) { told = true; said(why); } }, sentence = setTimeout(tell, SAY_MS);
  const end = () => { done = true; clearTimeout(sentence); for (const one of open) one.abort(); };
  const go = () => {
    if (done) return;
    if (tries >= TRIES && !visible()) { setTimeout(go, SLOW_MS); return; }
    const one = new AbortController(), drop = setTimeout(() => one.abort(), DROP_MS); let passed = false; open.add(one);
    const next = (e: unknown) => {
      if (done || passed && !(e instanceof WorldBootstrapError)) return;
      passed = true; why = e; tries++;
      if (e instanceof WorldBootstrapError) { tell(); end(); } else setTimeout(go, tries < TRIES ? BETWEEN_MS : SLOW_MS);
    };
    const limit = setTimeout(() => next(new Error(`no answer within ${TRY_MS / 1000} s`)), TRY_MS);
    ((tries === 0 ? first() : null) ?? ask(one.signal)).then(read).finally(() => { clearTimeout(limit); clearTimeout(drop); open.delete(one); })
      .then((settings) => { if (!done) { end(); got(settings); } }, next);
  };
  go();
}
