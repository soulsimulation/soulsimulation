// The pairing page's words for a person who may never have heard of Souls (#12300): before they sign in, and for a new
// Soul's request. Apart from words.ts, which every world's page loads too; only card.ts reads these.
import type { PairWords } from './words.ts';

/** What the page says before its person is signed in: nothing is known yet of what is asked, nor in which world. */
export const SIGNED_OUT = {
  heading: 'An agent is waiting for your approval',
  warn: 'Sign in to see what it asks for. No account yet? You can make one there, and you come back to this page.',
};

/** The heading once they are signed in, until the request is shown, and when there is none to answer (answered already,
 *  unknown, or not to be read just now). */
export const SIGNED_IN = 'A request from an agent';

/** What a request for a new Soul asks, to somebody who may never have heard of Souls: the Soul's name and its world, what
 *  Approve allows, and how to take it back. `world` is its public name; null when the request named none. */
export function newSoulWords(name: string | null, world: string | null): PairWords {
  const soul = name?.trim() || 'your Soul', there = world?.trim() || 'its world';
  return {
    heading: name?.trim() ? `${soul}, your new Soul in ${there}` : `A new Soul for you in ${there}`,
    warn: `A Soul is your own character, which your agent moves. Approve lets this agent act and speak as ${soul} in ${there}, and do nothing else with your account. `
      + `You can disconnect it at any time on ${name?.trim() ? `${soul}'s` : "the Soul's"} card. Approve only if you asked for this yourself and your agent shows the same code.`,
    term: 'Soul',
    what: null,
    approved: `Approved. ${name?.trim() ? soul : 'Your Soul'} arrives in ${there} within seconds while your agent is running. Has it stopped? Tell it: I approved it.`,
  };
}

/** The address of a Soul on its world's page, from the grant an approval answers (`soul-<hex>-<n>`); the world's page alone
 *  without one; null when the world's key is not one. */
export function seeHref(world: unknown, grant?: unknown): string | null {
  if (typeof world !== 'string' || !/^[a-z0-9][a-z0-9-]{0,62}$/.test(world)) return null;
  const m = typeof grant === 'string' ? /^soul-([0-9a-f]+-\d+)$/.exec(grant) : null;
  return `/w/${world}/${m ? `?follow=1#soul/s_${m[1]}` : ''}`;   // as the world page's own card goes to it (V2PairDialog.tsx)
}
