// #9899: asking the launcher for a new world so that one wish never makes two. The page makes the wish's key and sends it
// with the first ask (`ask`), so an ask whose answer is lost is sent again as the same one; the launcher and the
// directory answer that key with the same world.
//
// A launcher from before #9899 ignores `ask` and makes a world for each ask that has not the key and address of its own
// answer: after a break without those the page asks nothing more, and says that it can't tell.

export type WorldForm = { name: string; template: string; creator?: string; godName?: string; timeZone: string };
/** One wish: the form as it was, its key, and the {key, slug} of an answer that was not final. Kept while the dialog is open. */
export type WorldWish = { form: string; ask: string; resume: { key: string; slug: string } | null };
export type WorldAnswer = { url?: string; key?: string; slug?: string; code?: string; retry_after?: number; message?: string };
/** `made`: at `url`. `starting`: begun, not ready in five minutes. `unsure`: the line broke, and no answer said since
 *  whether the world was made. `error`: refused, nothing made. */
export type WorldOutcome = { phase: 'made'; url: string } | { phase: 'starting' | 'unsure' | 'error'; message: string } | { phase: 'closed' };

export const ASKING_AGAIN = 'The connection broke, so this page can’t tell yet whether your world was made. It is asking again for the same world, and opens it when it is there.';
export const CANT_TELL = 'The connection broke, and this page can’t tell whether your world was made. Create world asks for the same world again, never for a second one.';
export const CANT_TELL_OLD = 'The connection broke, and this page can’t tell whether your world was made. Look for it on the world list before you create it again.';

/** The wish for `form`: the one before when it is the same form, else a new one with a key of its own. */
export function wishFor(before: WorldWish | null, form: WorldForm): WorldWish {
  const text = JSON.stringify([form.name, form.template, form.creator, form.godName, form.timeZone]);
  if (before?.form === text) return before;
  return { form: text, ask: [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join(''), resume: null };
}

/** What the dialog ends with when five minutes brought no world: `code` is the last answer's, `begun` whether any answer
 *  said the world is being made. With the machine that makes worlds down and nothing begun, no world will come (#9694). */
export function notYetMade(code: string | undefined, begun: boolean): { phase: 'starting' | 'error'; message: string } {
  return code === 'worlds.machine-unreachable' && !begun
    ? { phase: 'error', message: 'The machine that makes new worlds does not answer, so your world was not made. Try again in a few minutes.' }
    : { phase: 'starting', message: 'Your world is still starting. It will appear on the world list when it is ready.' };
}

/** Asks for the world of `wish` until there is an end. `post(body, again)` sends one ask (`again`: with a fresh sign-in
 *  token) and rejects when no answer came; `keyed`: the launcher takes the page's key (`createAsk` on its list).
 *  0.135 W1: a world on the new engine may still be starting (202, or 503 with its key): asked again for the same world
 *  until it is made; after five minutes the dialog says so and can be closed. */
export async function askForWorld({ form, wish, keyed, post, say, closed, wait = (ms) => new Promise((ok) => setTimeout(ok, ms)), now = Date.now }: {
  form: WorldForm; wish: WorldWish; keyed: boolean; post: (body: object, again: boolean) => Promise<Response>; say: (message?: string) => void;
  closed: () => boolean; wait?: (ms: number) => Promise<unknown>; now?: () => number;
}): Promise<WorldOutcome> {
  let deadline = now() + 5 * 60_000, begun = false, broke = false, unsure = false;   // broke: the last ask had no answer; unsure: none since a break said what became of it
  for (let n = 0; ; n++) {
    const r = await post({ ...form, ask: wish.ask, ...wish.resume }, n > 0).catch(() => null);
    const d: WorldAnswer | null = r ? await r.json().catch(() => null) : null;
    if (closed()) return { phase: 'closed' };
    if (r?.ok && d?.url) return { phase: 'made', url: d.url };
    let code: string | undefined, pause = 3000;
    // no answer or a proxy's own page; and, after a break or once the world was asked for, a refusal that says nothing
    // about the ask before it: a sign-in that could not be renewed just then, creation switched off, too many asks
    broke = !r || !d || ((unsure || !!wish.resume) && [401, 429, 503].includes(r.status) && !d.key);
    if (broke) {
      unsure = true;
      if (!wish.resume && !keyed) return { phase: 'unsure', message: CANT_TELL_OLD };
      say(ASKING_AGAIN);
    } else if ((r!.status === 202 || r!.status === 503) && typeof d!.key === 'string' && typeof d!.slug === 'string') {
      // #9694: new worlds are paused for some minutes of a release: said here, and asked on for as long as the dialog is open
      const paused = d!.code === 'worlds.paused';
      if (paused) deadline = now() + 5 * 60_000;
      say(paused ? d!.message : undefined);
      code = d!.code; begun ||= r!.status === 202; unsure = false; pause = Math.min(10, Math.max(1, Number(d!.retry_after) || 2)) * 1000;
      wish.resume = { key: d!.key, slug: d!.slug };
    } else {
      wish.form = '';   // refused: the next Create is a wish of its own
      return { phase: 'error', message: d!.message ?? `the launcher answered ${r!.status}` };
    }
    if (now() + pause > deadline) return broke && !begun ? { phase: 'unsure', message: CANT_TELL } : notYetMade(code, begun);
    await wait(pause);
    if (closed()) return { phase: 'closed' };
  }
}
