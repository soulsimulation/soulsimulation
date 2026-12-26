// Mounts the app in index.html's #root, once. The page's loader (phased-entry.ts) adds the entry from the head as an async
// module, so it can run before the parser has reached #root: the inline script after main.css holds the parser until that
// style is in, and nothing holds the entry. Then the mount waits for the parsed page. A #root that is there already is
// mounted at once.
// #11010: except that the world's stream reader is let start first. A browser starts a worker with a step on the page's own thread, and
// what the mount sets off holds that for 0.7 s on a computer: a worker whose file came a few ms too late started after it, and the
// world's first figures came 1 to 3 s later.
import { readerRuns } from './v2-engine/reader-runs.ts';

/** At most this long: a worker that does not start must not hold the page. */
export const READER_WAIT_MS = 120;

/** `mount(#root)`, now when it exists, else once the page being parsed has been read. */
export function mountRoot(mount: (root: HTMLElement) => void, doc: Pick<Document, 'getElementById' | 'readyState' | 'addEventListener'> = document, runs = readerRuns): void {
  const root = doc.getElementById('root'), reader = root && runs();
  if (root && reader) {
    let timer: ReturnType<typeof setTimeout> | undefined, mounted = false;
    const now = () => { if (mounted) return; mounted = true; clearTimeout(timer); mount(root); };
    timer = setTimeout(now, READER_WAIT_MS); void reader.then(now);
  } else if (root) mount(root);
  else if (doc.readyState === 'loading') doc.addEventListener('DOMContentLoaded', () => mountRoot(mount, doc, runs), { once: true });
  else throw new Error('index.html has no #root: the app cannot mount');
}
