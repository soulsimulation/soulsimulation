// The settings a world's page opens with (/v1/config, main.tsx WorldRoot): asked for until they come (#9882).
import { WorldBootstrapError } from './world-discovery.ts';

/** How long one try has, as the list of worlds; the wait before the next; how many; and when the page says that none came. */
export const TRY_MS = 5000, BETWEEN_MS = 3000, TRIES = 20, SAY_MS = 10_000;

/** `first` is the answer the page carries or asked for as it was entered, if any; `ask` asks afresh. The settings go to
 *  `got`, once. `said` is called at most once: after 10 s without them, while the tries go on, or at once when the answer
 *  is that there is no such world, which ends them. A try past its time is followed by the next and still counts when its
 *  answer comes, so a slow line gets its settings too; what is still open at the end is let go. */
export function worldConfig<T>({ first, ask, read, got, said }: { first: () => Promise<Response> | null; ask: (signal: AbortSignal) => Promise<Response>;
  read: (answer: Response) => Promise<T>; got: (settings: T) => void; said: (why: unknown) => void }): void {
  const open = new AbortController(); let tries = 0, done = false, told = false, why: unknown = new Error('no answer');
  const tell = () => { if (!told) { told = true; said(why); } }, sentence = setTimeout(tell, SAY_MS);
  const end = () => { done = true; clearTimeout(sentence); open.abort(); };
  const go = () => {
    if (done) return;
    let passed = false;
    const next = (e: unknown) => {
      clearTimeout(limit);
      if (done || passed && !(e instanceof WorldBootstrapError)) return;
      passed = true; why = e;
      if (e instanceof WorldBootstrapError || ++tries >= TRIES) { tell(); end(); } else setTimeout(go, BETWEEN_MS);
    };
    const limit = setTimeout(() => next(new Error(`no answer within ${TRY_MS / 1000} s`)), TRY_MS);
    ((tries === 0 ? first() : null) ?? ask(open.signal)).then(read).then((settings) => { clearTimeout(limit); if (!done) { end(); got(settings); } }, next);
  };
  go();
}
