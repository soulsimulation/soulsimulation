// #5006 row 4: the pairing card's words for what the agent asks. A creator's agent (`souls-god pair --creator`, the
// directory's `scope: "creator"`) asks to build the world as its creator, not to act as a Soul, and the card says so.
export type PairWords = {
  /** The card's heading. */
  heading: string;
  /** The warning under it. */
  warn: string;
  /** The term of the row that says what is asked ("Soul" for a Soul's request). */
  term: string;
  /** That row's value, or null for a Soul's (the card names the Soul). */
  what: string | null;
  /** What the card says once approved. */
  approved: string;
};

const CHECK = 'Approve only if you started this yourself, on a machine you control, and the code below matches the code on your own screen.';

/** The hosted connector identifies its Soul pairing requests with this label. */
export const isChatApp = (scope: unknown, label: unknown) => scope !== 'creator' && label === 'chat app';

/** A connector's internal redirect address is not a device name for the approval page. */
export const deviceName = (device: string) => device.startsWith('chat: ') ? 'a chat app' : device;

export function askedAgo(seconds: number): string {
  const [n, unit] = seconds < 90 ? [Math.floor(seconds), 'second'] : seconds < 5400 ? [Math.round(seconds / 60), 'minute']
    : seconds < 129600 ? [Math.round(seconds / 3600), 'hour'] : [Math.round(seconds / 86400), 'day'];
  return `${n} ${unit}${n === 1 ? '' : 's'} ago`;
}

/** An answered request's tombstone, as the directory's `/v1/pair/show` answers for a day after its answer (#5914). */
export type Answered = {
  state: 'approved' | 'declined' | 'refused';
  refusal?: string | null;
  device?: string;
  label?: string;
  scope?: string;
  name?: string | null;
  connected?: boolean;
  /** When it was answered, in seconds since the epoch. */
  at: number;
};

const when = (at: number) => new Date(at * 1000).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });

/** What the card says for a code already answered (#5914), in place of "Nothing to approve: unknown-code".
 *  `device: false` leaves out the computer's name (the world page never shows it). */
export function answeredLine(a: Answered, { device = true }: { device?: boolean } = {}): string {
  if (a.state === 'declined') return `Already declined, ${when(a.at)}. Nothing joined the world; to connect, ask the agent for a new code.`;
  // #6304 A3: a newer request from the same agent's folder replaced it
  if (a.state === 'refused' && a.refusal === 'superseded') return `Replaced, ${when(a.at)}: the agent asked again with a new code. Approve the newer request instead (it shows on the world page, or open its new link).`;
  if (a.state === 'refused' && a.refusal === 'soul-connected') return `Not approved, ${when(a.at)}: ${CONNECTED_FIX}`;
  if (a.state === 'refused') return `Already answered: refused (${a.refusal ?? 'no reason given'}), ${when(a.at)}. To try again, ask the agent for a new code.`;
  const who = `${a.label || 'The agent'}${device && a.device && !isChatApp(a.scope, a.label) ? ` on ${deviceName(a.device)}` : ''}`;
  const as = a.scope === 'creator' ? "this world's creator" : a.name ? a.name : 'your Soul';
  return a.connected
    ? `Already approved: ${who} is connected as ${as} since ${when(a.at)}.`
    : `Already approved, ${when(a.at)}: ${who} connects as ${as} when it next asks.`;
}

/** What an older directory's `soul-connected` means (#6304 G2: a current one moves the seat on approval instead). */
const CONNECTED_FIX = 'it was connected on another computer. Ask the agent to pair again; approving the new request moves it.';

/** #6304 G3: an approval's refusal in one plain sentence, with what fixes it. */
export function refusedLine(refused: unknown): string {
  const already = alreadyLine(refused);
  if (already) return already;
  if (isFault(refused)) return `Not approved yet. ${FAULT_LINE}`;
  if (refused === 'soul-connected') return `Not approved: ${CONNECTED_FIX}`;
  if (refused === 'not-the-creator') return 'Not approved: only this world\'s creator, signed in, can approve its agent.';
  if (refused === 'unknown-code') return 'Not approved: this code is no longer waiting. Ask the agent for a new code.';
  if (refused === 'too-many') return TOO_MANY;
  if (refused === 'not-an-operator') return 'Not approved yet: this account is not an operator of this site. Whoever administers the site can give it the role; then approve this again.';
  if (refused === 'operator-confirm') return 'Not approved: this page did not say what an operator may do. Reload it, read the request again and then approve it.';
  if (refused === 'soul-retired') return 'Not approved: this Soul was retired for good and cannot come back. The agent can ask again with a new Soul.';
  if (refused === 'not-yours') return 'Not approved: this Soul belongs to another account. Sign in with that account, then ask the agent for a new code.';
  if (refused === 'unknown-soul') return 'Not approved: the Soul it asks for is not known here. The agent can ask again with a new Soul.';
  return `Not approved: ${String(refused ?? 'refused')}. Ask the agent for a new code.`;
}

/** #9902: the account is full. The request stays waiting (`stillWaiting`), so no new code is needed. It names no number: each
 *  site's directory has its own (`soul_cap`), and the refusal doesn't carry it. */
const TOO_MANY = `Not approved yet: you already have as many Souls as one account can have here. Retire one to make room, then approve this again. `
  + "A Soul is retired from its card on its world's page or, if its world is archived, under My Souls on the home page.";
/** Whether a refused approval left the request waiting, so the same click may be made again. */
export const stillWaiting = (refused: unknown) => refused === 'too-many' || refused === 'not-an-operator' || isFault(refused);

/** Whether a refusal is a fault on the directory's side (`accounts/session.rs` `fault`), the request as good as before
 *  (#9850): the same click may be made again, and no new code is needed. */
export const isFault = (refused: unknown) => typeof refused === 'string'
  && /^(keys-unavailable|store|store-unreachable|store-error|contended|tokens-file|souls-file|world-authority-unavailable)$/.test(refused);
export const FAULT_LINE = 'This could not be checked just now. Try again in a few seconds.';

/** The line for an approval or decline refused because the code was answered already (#5914), or null for another
 *  refusal. */
export function alreadyLine(refused: unknown): string | null {
  if (refused === 'already-approved') return 'Already approved. Nothing more to do here.';
  if (refused === 'already-declined') return 'Already declined. To connect, ask the agent for a new code.';
  if (refused === 'already-refused') return 'Already answered. To try again, ask the agent for a new code.';
  return null;
}

/** #6304 G1 (Gene, 6 Dec): what a creator's request says, on the /pair page and the world page's card alike, and
 *  nothing more: this heading, then Code, Device and Asked, then Approve this device and Decline. */
export const godHeading = (world?: string | null) => `An agent is asking for godmode in ${world?.trim() || 'your world'}`;
export const GOD_APPROVED = 'Approved. The agent now has godmode in your world.';

/** The card's words for a request of `scope` (the directory's `/v1/pair/show` answer); `world`, the world's name. */
export function pairWords(scope: unknown, world?: string | null, label?: unknown): PairWords {
  if (scope === 'creator') {
    // #6304 G1: no warning, no "Asks for" row
    return { heading: godHeading(world), warn: '', term: '', what: null, approved: GOD_APPROVED };
  }
  if (isChatApp(scope, label)) return {
    heading: 'A chat app is asking to act as your Soul',
    warn: 'Approve only if you started this yourself in your chat app and the code below matches the code on its authorization page. Anyone who sent you this link can be asking for your Soul.',
    term: 'Soul',
    what: null,
    approved: 'Approved. The chat app can now act as your Soul.',
  };
  return {
    heading: 'A device is asking to act as your Soul',
    warn: `${CHECK} Anyone who sent you this link can be asking for your Soul.`,
    term: 'Soul',
    what: null,
    approved: 'Approved. The device now holds your Soul.',
  };
}

/** What the page says before its person is signed in: nothing is known yet of what is asked, nor in which world. */
export const SIGNED_OUT = {
  heading: 'An agent is waiting for your approval',
  warn: 'Sign in to see what it asks for. No account yet? You can make one there, and you come back to this page.',
};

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

/** What an account's approval of a computer's login lets it do (`/pair?request=`). An operator's login (`login --operator`)
 *  is another kind: the directory takes its approval only from a page that said what it grants, so the card shows these
 *  words before it sends that it did. The world page's card says the same (`god-ui/ApprovalDialog.tsx`). */
export function loginWords(operator: boolean): PairWords {
  if (operator) return {
    heading: 'A computer is asking to act as an operator of this site for you',
    warn: `${CHECK} Anyone who sent you this link can be asking for your operator's rights.`,
    term: 'Allows',
    what: "For 30 days it will be able to edit every world of this site as its operator: build, undo, and upload and remove files. Each world's creator sees what it changed.",
    approved: 'Approved. This computer can now act as an operator of this site for 30 days.',
  };
  return { ...pairWords('soul'), heading: 'Connect this computer to your account',
    what: 'Your account: this agent may list and adopt your Souls without another code.',
    approved: 'Approved. This computer can now connect to your account.' };
}

// --- #7891: the one screen. A chat app's sign-in sends the browser that asked here with the way back (`return`) and
// a cookie naming the request's code; that browser adds its Soul with one click. Any other browser shows the card above.

/** The way back to the chat app's sign-in that a `/pair?return=` names, when it is this page's own origin and a
 *  sign-in's waiting address (`/w/<world>/oauth/authorize?wait=<id>`); anything else is null and never followed. */
export function returnOf(asked: string | null, here: string): { href: string; world: string } | null {
  if (!asked) return null;
  try {
    const u = new URL(asked, here), m = /^\/w\/([a-z0-9][a-z0-9-]{0,62})\/oauth\/authorize$/.exec(u.pathname);
    const keys = [...u.searchParams.keys()];
    if (u.origin !== new URL(here).origin || !m || u.hash || keys.length !== 1 || !/^[A-Za-z0-9_-]{1,64}$/.test(u.searchParams.get('wait') ?? '')) return null;
    return { href: u.href, world: m[1] };
  } catch { return null; }
}

/** The way back once approved: the sign-in's page that goes on to the app at once (`done=1`). */
export const doneHref = (back: string) => { const u = new URL(back); u.searchParams.set('done', '1'); return u.href; };

/** Whether this browser is the one that asked for `code`: the sign-in's cookie, `__Host-souls-pair-<code>` (only a
 *  Secure page on this host can set it), or on http loopback `souls-pair-<code>`. */
export function askedHere(cookies: string, code: string, loopback: boolean): boolean {
  if (!/^[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(code)) return false;
  const names = cookies.split(';').map((c) => c.trim().split('=')[0]);
  return names.includes(`__Host-souls-pair-${code}`) || (loopback && names.includes(`souls-pair-${code}`));
}

/** The chat app's address, as its request's device names it (`chat: <host>`), or null. */
export const chatHost = (device: unknown) => typeof device === 'string' && device.startsWith('chat: ') ? device.slice(6) : null;

/** One sentence on what a Soul is, for someone who has never seen one. */
export const SOUL_IS = 'A Soul is your own person in this world. Your chat app speaks and acts for it when you ask; it waits there between your chats.';

/** A new Soul's name, filled in for the person to keep or change. */
const SOUL_NAMES = ['Ash', 'Wren', 'Rowan', 'Sage', 'Juniper', 'Hazel', 'Milo', 'Iris', 'Otto', 'Nova', 'Ember', 'Pip', 'Clover', 'Arlo',
  'Luna', 'Fern', 'Jasper', 'Tess', 'Basil', 'Indigo', 'Marlow', 'Quill', 'Robin', 'Skye', 'Tobin', 'Vesper', 'Willa', 'Yara', 'Zephyr', 'Bram',
  'Cleo', 'Dune', 'Elio', 'Faye', 'Gale', 'Huxley', 'Ines', 'Kit', 'Linden', 'Moss', 'Nell', 'Orrin', 'Pia', 'Reed', 'Sol', 'Teo', 'Umber', 'Vale'];
export function suggestSoulName(random: () => number = Math.random): string {
  return SOUL_NAMES[Math.min(SOUL_NAMES.length - 1, Math.floor(random() * SOUL_NAMES.length))];
}

/** The one screen's line for a refused choice or approval. */
export function oneRefused(refused: unknown, world: string, name: string): string {
  if (refused === 'name-taken') return `Another Soul in ${world} is called ${name}. Choose another name.`;
  if (refused === 'name') return 'Give your Soul a name (up to 64 letters).';
  return refusedLine(refused);
}
