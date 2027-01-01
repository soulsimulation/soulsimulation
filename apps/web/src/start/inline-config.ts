// Lane W1: the world server writes the page's /v1/config into <head> (apps/server/src/inline-config.ts), so the app
// mounts without waiting for that GET (~0.5 s of a warm live arrival: one round trip, behind the snapshot).
export const INLINE_CONFIG_GLOBAL = '__simConfig';

/** What the site says of this world's new look, without a release (tools/world-launcher/look-switch.mjs); null: nothing. Any
 *  other word counts as nothing. Kept as this file loads, with the page's first code: the config is gone after its first read.
 *  It is heard only here: a page without its config in the HTML follows the world's own entry. */
export const saidOfLook = (config: unknown): 'on' | 'off' | null => { const look = (config as { look?: unknown } | null | undefined)?.look; return look === 'on' || look === 'off' ? look : null; };
const atLoad = typeof window === 'undefined' ? undefined : (window as unknown as Record<string, { worldId?: unknown; look?: unknown } | undefined>)[INLINE_CONFIG_GLOBAL];
export const siteLook = saidOfLook(atLoad);
/** This page's world, kept at load for the same reason. */
export const pageWorldId: string | null = typeof atLoad?.worldId === 'string' ? atLoad.worldId : null;
/** Whether this page draws its world from the new engine's stream (kept from load: the config itself is taken once). */
export const pageStreams: boolean = typeof (atLoad as { v2Stream?: unknown } | null | undefined)?.v2Stream === 'string';

/** The page's inline config as the response /v1/config would have given, at most once per page (a retry fetches). */
export function takeInlineConfig(): Promise<Response> | null {
  const w = (typeof window === 'undefined' ? null : window) as unknown as Record<string, unknown> | null;
  const c = w?.[INLINE_CONFIG_GLOBAL];
  if (!w || c === null || typeof c !== 'object') return null;
  delete w[INLINE_CONFIG_GLOBAL];
  return Promise.resolve(new Response(JSON.stringify(c), { status: 200, headers: { 'content-type': 'application/json' } }));
}
