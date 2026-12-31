// #12244: the line a Soul's agent sets for everybody (`now "<line>"`), on that Soul's card. The site's directory keeps
// it, never the world, and gives it to anyone who asks (`POST /v1/account/now`, v2/crates/directoryd/src/accounts/now.rs),
// signed in or not. Asked for the one Soul whose card is open, while it is open, and never in a look back.
import { useEffect, useState } from 'react';
import { eitherSignal } from '../start/either-signal.ts';
import { v2MailboxPlace, whenVisible } from './owner-mailbox.ts';

/** How often an open card asks again. */
export const LINE_MS = 20_000;
/** How long a read may take: a directory that takes it and never answers must not end the asking. */
export const ANSWER_MS = 5_000;
/** The directory's name of the Soul with this page's id (bridge.ts `soulIdOf`, the other way), or null. */
export const grantOf = (id: string): string | null => /^s_[0-9a-f]{32}-\d+$/.test(id) ? `soul-${id.slice(2)}` : null;

/** The Soul's line as the card reads it (soul-state.ts `readNow`: `at` in ms); null: it has none. Throws when the
 *  directory did not say. */
export async function readLine(directory: string, grant: string, post: typeof fetch = fetch, signal?: AbortSignal): Promise<{ text: unknown; at: number } | null> {
  const late = AbortSignal.timeout(ANSWER_MS);
  const r = await post(`${directory}/v1/account/now`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ souls: [grant] }),
    signal: signal ? eitherSignal(signal, late) : late, cache: 'no-store', credentials: 'omit', referrerPolicy: 'no-referrer' });
  if (!r.ok) throw Error(`now ${r.status}`);
  const line = (await r.json() as { now?: Record<string, { text?: unknown; at?: unknown }> } | null)?.now?.[grant];
  return line ? { text: line.text, at: Number(line.at) * 1000 } : null;
}

/** The line of the Soul `id`, asked while its card is open; null: none, not known, or `off`. While the directory does
 *  not answer the last one stays, with its own age. */
export function useSoulLine(id: string, off: boolean): unknown {
  const [held, setHeld] = useState<{ id: string; line: unknown }>({ id, line: null });
  useEffect(() => {
    const place = off ? null : v2MailboxPlace(), grant = grantOf(id);
    if (!place || !grant) return;
    const gone = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    const ask = async () => {
      try {
        const line = await readLine(place.directory, grant, fetch, gone.signal);
        if (!gone.signal.aborted) setHeld({ id, line });
      } catch { /* the card is as it was */ }
      if (!gone.signal.aborted) timer = setTimeout(() => whenVisible(() => { if (!gone.signal.aborted) void ask(); }), LINE_MS);
    };
    void ask();
    return () => { gone.abort(); clearTimeout(timer); };
  }, [id, off]);
  return held.id === id && !off ? held.line : null;
}
