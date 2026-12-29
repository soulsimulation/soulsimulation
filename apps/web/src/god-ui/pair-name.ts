// The name a person gives a new Soul on the world page's approval card (V2PairDialog.tsx). It goes to the directory
// within the approval (#10314; #7897), so the agent, which asks for its answer all the while, never sees the Soul
// approved and still without its name. An approval of a Soul that exists already never carries one.

type Asked = { code: string; soul: string | null; former: string | null; name?: string | null };
type Post = (path: string, body: Record<string, unknown>) => Promise<Pick<Response, 'ok' | 'status' | 'json'> | null>;
export type ApproveAnswer = { approved?: boolean; soul?: string; refused?: string; device?: string };

/** The name an approval of `request` carries: what the person typed for a new Soul, '' for none or an existing Soul. */
export const newSoulName = (request: Asked, typed: string) => (request.soul || request.former ? '' : typed.replace(/\s+/g, ' ').trim());

/** Approves `request`, a new Soul under the name `typed`. `status` 0: nobody is signed in. A refused name leaves the
 *  request waiting: the same card can be approved again. */
export async function approvePair(post: Post, request: Asked, typed: string): Promise<{ ok: boolean; status: number; body: ApproveAnswer }> {
  const name = newSoulName(request, typed);
  const r = await post('/v1/pair/approve', { code: request.code, confirm: true, ...(name ? { name } : {}) });
  const body = await r?.json().catch(() => null) as ApproveAnswer | null | undefined;
  return { ok: r?.ok === true, status: r?.status ?? 0, body: body ?? {} };
}

/** The card's line when the directory refused the approval for its name, or null for any other refusal. */
export function nameAgainLine(refused: string | null | undefined, name: string): string | null {
  const or = 'Choose another, or clear it and its agent can choose one.';
  if (refused === 'name-taken') return `Another Soul in this world is called ${name}. ${or}`;
  if (refused === 'name') return `That is not a name this world takes. ${or}`;
  return null;
}

/** After an approval: whether the new Soul `soul` has the name it was given. A directory from before #7897 passes the
 *  approval's name over, and the Soul then has none or the one its agent asked for: only then is the name written on its
 *  own, so a name somebody changed since is never put back. Returns the card's line when the name was not kept. */
export async function keepNewName(post: Post, request: Asked, soul: string, typed: string): Promise<string | null> {
  const name = newSoulName(request, typed); if (!name) return null;
  const list = await post('/v1/account/souls', {}).then((r) => (r?.ok ? r.json() : null)).catch(() => null) as { souls?: unknown } | null;
  const row = Array.isArray(list?.souls) ? list.souls.find((s: { soul?: unknown } | null) => s?.soul === soul) as { name?: unknown } | undefined : undefined;
  if (!row) return null;   // not known: the approval carried the name
  const has = typeof row.name === 'string' ? row.name.trim() : '', asked = (request.name ?? '').trim();
  if (has === name || (has && has !== asked)) return null;
  try {
    const n = await post('/v1/account/souls/profile', { soul, name });
    if (n?.ok) return null;
    return nameRefusedLine((await n?.json().catch(() => null) as { refused?: string } | null | undefined)?.refused);
  } catch { return nameRefusedLine(null); }
}

/** The approval card's line when an approved Soul did not keep the name the person gave it (first day, 28 Nov):
 *  another Soul in this world has it (directoryd `set_profile` refuses `name-taken`), or it is not a name the world
 *  takes (`name`). The Soul arrives either way; its agent can name it with `profile name`. */
export function nameRefusedLine(refused: string | null | undefined): string {
  if (refused === 'name-taken') return 'That name is taken in this world; its agent can choose another.';
  if (refused === 'name') return 'That is not a name this world takes; its agent can choose another.';
  return 'The name was not kept; its agent can set one.';
}
