import { local } from '../start/browser-storage.ts';
import { notifyAccountChanged } from '../account/account-refresh.ts';
// X2 (0.134): the pairing card's script; the page is apps/web/pair.html.
import { browserSession, localTestSignIn, sessionRequest, type BrowserSession } from './signin.ts';
import { alreadyLine, answeredLine, askedAgo, askedHere, chatHost, deviceName, doneHref, FAULT_LINE, isChatApp, isFault, loginWords, oneRefused, pairWords, refusedLine, returnOf, SOUL_IS, stillWaiting, suggestSoulName } from './words.ts';
import { NOT_OFFERED } from './not-offered.ts';
import { newSoulWords, seeHref, SIGNED_IN, SIGNED_OUT } from './new-soul.ts';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const params = new URLSearchParams(location.search);
const code = params.get('code') ?? '', request = params.get('request');
let session: BrowserSession | null = null, generation = 0;
/** #7891: the way back to a chat app's sign-in, and whether this browser is the one that asked (its cookie): then the
 *  page is the one screen, and anything else is the card with the code to match. */
const back = request ? null : returnOf(params.get('return'), location.href);
const here = !!back && askedHere(document.cookie, code, localTestSignIn(location.href));
let worldLabel = back?.world ?? '';
/** The card's words for the request shown: a Soul's until a creator's request is shown (#5006 row 4). */
let words = pairWords('soul');
/** The card on screen says that this login acts as an operator of the site: only then does Approve send that it did. */
let operator = false;
/** The world a Soul's request names, its key and its public name, and the Soul's name: where the way to it leads. */
let asked: { world: string; worldName: string; name: string | null } | null = null;
/** Puts `words` on the card: its heading, its warning (`calm`: an explanation, not in the warning's colour) and the row
 *  that says what is asked. */
const say = (calm = false) => {
  $('heading').textContent = words.heading; $('warn').textContent = words.warn; $('warn').className = calm ? '' : 'warn'; $('soul-label').textContent = words.term;
};
/** No request on screen: signed in and not shown yet, or nothing (more) to answer. */
const noRequest = () => { $('heading').textContent = SIGNED_IN; $('warn').hidden = true; $('card').hidden = true; };
/** The way to the Soul just approved, or to its world. */
function way(grant?: unknown) {
  const href = seeHref(asked?.world, grant);
  if (!asked || !href) return;
  const a = $<HTMLAnchorElement>('see');
  a.href = href; a.textContent = grant ? `See ${asked.name ?? 'your Soul'} in ${asked.worldName}` : `Open ${asked.worldName}`; a.hidden = false;
}
let unsubscribe: (() => void) | undefined;
/** The Name row (its term and its value), shown only for a request that asked for a name. */
const nameShown = (shown: boolean) => { $('name-row-label').hidden = !shown; $('name').hidden = !shown; };
/** The Now on row: hidden for a Soul no device holds (a new one), where "no device" only puzzled a newcomer. */
const connectedShown = (shown: boolean) => { $('connected-label').hidden = !shown; $('connected').hidden = !shown; };
const person = () => $<HTMLInputElement>('person').value.trim();
function invalidate() {
  generation++; session = null; unsubscribe?.(); unsubscribe = undefined;
  $('card').hidden = true; $('signin').hidden = false;
  $('who').hidden = !localTestSignIn(location.href);
  $<HTMLButtonElement>('approve').disabled = true; $('approve').hidden = false; $('decline').hidden = true;
  for (const id of ['code', 'device', 'label', 'name', 'soul', 'age', 'connected']) $(id).textContent = '';
  nameShown(false); connectedShown(true); $('asked-code').hidden = false;
  for (const id of ['warn', 'label-row-label', 'label', 'soul-label', 'soul']) $(id).hidden = false;
  words = { ...pairWords('soul'), ...SIGNED_OUT }; say(true); operator = false; asked = null; $('see').hidden = true;
  document.title = 'Approve a device'; $('approve').textContent = 'Approve this device';
  $('device-label').hidden = false; $('device').hidden = false;
}
async function post(path: string, body: Record<string, unknown>) {
  const owned = session, attempt = generation;
  if (!owned) throw new Error('Sign in again.');
  const init = await sessionRequest(owned, 'account', body);
  if (session !== owned || attempt !== generation) throw new Error('Account changed. Sign in again.');
  const r = await fetch(path, init), answer = await r.json();
  if (session !== owned || attempt !== generation) throw new Error('Account changed. Sign in again.');
  return { status: r.status, body: answer };
}
const accountPath = `/v1/account/requests/${encodeURIComponent(request ?? '')}`;
/** #6304 G1: the world's name for a creator's card (its page's public `/v1/config`), else its key, else null. */
async function worldName(world: unknown): Promise<string | null> {
  if (typeof world !== 'string' || !/^[a-z0-9][a-z0-9-]{0,62}$/.test(world)) return null;
  try {
    const r = await fetch(`/w/${world}/v1/config`, { credentials: 'omit', cache: 'no-store', signal: AbortSignal.timeout(3000) });
    const n = r.ok ? (await r.json())?.worldName : null;
    return typeof n === 'string' && n.trim() ? n.trim().slice(0, 60) : world;
  } catch { return world; }
}
async function show() {
  const attempt = generation; // an account that changes while a world's name is asked for: this answer is not its own
  const { status, body } = await post(request ? accountPath : '/v1/pair/show', { code });
  // #5914: a code answered in the last day says how it was answered, with no Approve button
  if (status === 410 && body.answered) {
    if (here) { document.body.classList.remove('one'); $('one').hidden = true; }
    if (isChatApp(body.answered.scope, body.answered.label)) document.title = 'Approve a chat app';
    $('said').textContent = answeredLine(body.answered);
    const a = body.answered, name = a.scope !== 'creator' && a.state === 'approved' ? await worldName(a.world) : null;
    if (name && attempt === generation) { asked = { world: a.world, worldName: name, name: a.name ?? null }; way(); }
    return;
  }
  if (status !== 200) { $('said').textContent = isFault(body.refused) ? 'This could not be checked just now. Reload this page in a few seconds.' : body.refused === 'not-offered' ? NOT_OFFERED : `Nothing to approve: ${body.refused}`; return; }
  if (request) {
    const r = body.request;
    words = loginWords(r.operator === true); say(); $('warn').hidden = false;
    $('code').textContent = r.confirm; $('device').textContent = r.device.name; $('label').textContent = r.agentLabel;
    $('soul').textContent = words.what ?? '';
    operator = r.operator === true;
    const seconds = Math.max(0, (Date.now() - r.createdAt) / 1000);
    $('age').textContent = `${askedAgo(seconds)}${seconds > 86400 ? ' — an older request; check carefully that you started it' : ''}`;
    $('connected').textContent = r.status === 'pending' ? 'Waiting for your approval. You can disconnect this agent on your account page.' : r.status;
    $<HTMLButtonElement>('approve').disabled = r.status !== 'pending';
    $('card').hidden = r.status !== 'pending';
    $('cancel').hidden = r.status !== 'pending';
    if (r.status !== 'pending') $('said').textContent = `Request ${r.status}.`;
  } else if (here && isChatApp(body.scope, body.label) && !body.soul && !body.former) {
    await one(body); $('who').hidden = true; return;
  } else {
    if (here) { document.body.classList.remove('one'); $('one').hidden = true; }
    const chat = isChatApp(body.scope, body.label);
    $('code').textContent = body.code; $('device').textContent = chat ? '' : deviceName(body.device); $('label').textContent = body.label;
    $('device-label').hidden = chat; $('device').hidden = chat;
    document.title = chat ? 'Approve a chat app' : 'Approve a device';
    $('approve').textContent = chat ? 'Approve this chat app' : 'Approve this device';
    // trial of 0.137: the name the agent asked for (`souls.mjs pair --name`), for a new Soul
    $('name').textContent = typeof body.name === 'string' ? body.name : ''; nameShown(typeof body.name === 'string');
    const god = body.scope === 'creator', world = await worldName(body.world);
    if (attempt !== generation) return;
    const fresh = !god && !chat && !body.soul && !body.former;
    words = fresh ? newSoulWords(typeof body.name === 'string' ? body.name : null, world) : pairWords(body.scope, god ? world : null, body.label); say(fresh);
    if (fresh) $('approve').textContent = 'Approve';
    asked = !god && world ? { world: body.world, worldName: world, name: typeof body.name === 'string' ? body.name : null } : null;
    $('soul').textContent = words.what ?? body.soul ?? (body.former ? `${body.former}, brought over from today's client` : 'a new Soul');
    $('age').textContent = askedAgo(body.age);
    // #6304 G2: approving moves it from the device that holds it now
    $('connected').textContent = body.connected ? `${deviceName(body.connected)} (approving moves it to this ${chat ? 'chat app' : 'device'})` : '';
    connectedShown(!!body.connected && !god);
    // #6304 G1: a creator's request shows Code, Device and Asked, and nothing more
    $('warn').hidden = god; $('label-row-label').hidden = god; $('label').hidden = god;
    $('soul-label').hidden = god; $('soul').hidden = god;
    // #6304: Approve is one click; the code stays shown to compare, with no box to tick first
    $('card').hidden = false; $('decline').hidden = false; $<HTMLButtonElement>('approve').disabled = false;
  }
  // First day (26 Nov): the card's Code row (the world's own copy) replaces the one read from the link, so it shows once
  if (!$('card').hidden) $('asked-code').hidden = true;
  $('who').hidden = true;
}
/** #7891: the world as the home lists it (its name and picture), else its page's name, else its key. */
async function worldCard(world: string): Promise<{ name: string; picture: string | null }> {
  try {
    const r = await fetch('/__sim/worlds.json', { credentials: 'omit', cache: 'no-store', signal: AbortSignal.timeout(3000) });
    const list: unknown = r.ok ? (await r.json())?.worlds : null;
    const w = Array.isArray(list) ? list.find((x) => x?.slug === world) : null;
    if (w && typeof w.name === 'string' && w.name.trim()) {
      const pic = typeof w.thumbnail === 'string' && /^(\/(?!\/)|https:\/\/)/.test(w.thumbnail) ? w.thumbnail : null;
      return { name: w.name.trim().slice(0, 60), picture: pic };
    }
  } catch { /* the name below */ }
  return { name: (await worldName(world)) ?? world, picture: null };
}
function showWorld(w: { name: string; picture: string | null }) {
  worldLabel = w.name;
  document.title = `Add your Soul to ${w.name}`;
  $('one-heading').textContent = `Add your Soul to ${w.name}`;
  $('one-line').textContent = `${w.name} is a world on soul.game.`;
  $('one-soul').textContent = SOUL_IS;
  const img = $<HTMLImageElement>('one-picture');
  if (w.picture) { img.onerror = () => { img.hidden = true; }; img.src = w.picture; img.alt = `A view of ${w.name}`; img.hidden = false; }
}
/** One choice of the one screen: one of the owner's Souls by its grant, or `new`. */
function choice(value: string, words: string, checked: boolean) {
  const label = document.createElement('label'), input = document.createElement('input');
  input.type = 'radio'; input.name = 'one-choice'; input.value = value; input.checked = checked;
  label.append(input, words);
  return label;
}
/** #7891: the one screen for a chat app's new-Soul request: the world, the owner's Souls there offered first, a new
 *  one's name filled in, and one button. */
async function one(body: { world?: unknown; device?: unknown }) {
  const world = typeof body.world === 'string' ? body.world : back!.world;
  showWorld(await worldCard(world));
  $('one-app').textContent = `For the chat app at ${chatHost(body.device) ?? 'an address it did not give'}: it will act as this Soul. It gets a key to this Soul alone; you can disconnect it at any time.`;
  type Mine = { soul?: unknown; name?: unknown; world?: unknown; device?: unknown };
  let mine: Mine[] = [];
  try {
    const r = await post('/v1/account/souls', {});
    if (r.status === 200 && Array.isArray(r.body?.souls)) mine = r.body.souls.filter((s: Mine) => s.world === world && typeof s.soul === 'string' && s.soul.startsWith('soul-'));
  } catch { /* a new Soul only */ }
  const box = $('one-choices'), name = document.createElement('input');
  box.textContent = '';
  name.id = 'one-name'; name.maxLength = 64; name.autocomplete = 'off'; name.value = suggestSoulName();
  name.dataset.suggested = '1';
  name.addEventListener('input', () => { delete name.dataset.suggested; });
  // never one of their own Souls' names
  for (let i = 0; i < 8 && mine.some((s) => typeof s.name === 'string' && s.name.toLowerCase() === name.value.toLowerCase()); i++) name.value = suggestSoulName();
  name.setAttribute('aria-label', 'Your new Soul\'s name');
  if (mine.length) {
    // listed first, never ticked for them: moving a Soul of theirs to this app is their own pick, never a default
    mine.forEach((s) => box.append(choice(String(s.soul), `Use ${typeof s.name === 'string' && s.name ? s.name : 'your Soul'}, already in ${worldLabel}${typeof s.device === 'string' ? ` (it moves here from ${deviceName(s.device)})` : ''}`, false)));
    const fresh = choice('new', 'A new Soul named', true);
    fresh.append(name); box.append(fresh);
    name.addEventListener('focus', () => { (fresh.firstChild as HTMLInputElement).checked = true; });
  } else {
    const label = document.createElement('label');
    label.append('Your Soul\'s name', name); box.append(label);
  }
  $('one-add').textContent = `Add my Soul to ${worldLabel}`;
  $('one-form').hidden = false; $('one-decline').hidden = false; $<HTMLButtonElement>('one-add').disabled = false;
}
$<HTMLFormElement>('one-form').onsubmit = async (e) => {
  e.preventDefault();
  if (!session || !back) return;
  const picked = document.querySelector<HTMLInputElement>('input[name="one-choice"]:checked')?.value ?? 'new';
  const field = $<HTMLInputElement>('one-name');
  let name = field.value.replace(/\s+/g, ' ').trim();
  if (picked === 'new' && !name) { $('said').textContent = oneRefused('name', worldLabel, name); return; }
  $<HTMLButtonElement>('one-add').disabled = true;
  try {
    let { status, body } = await post('/v1/pair/approve', { code, confirm: true, ...(picked === 'new' ? { name } : { soul: picked }) });
    // A name we filled in that another Soul of the world has: another of ours, still one click (one they typed is theirs)
    for (let i = 0; i < 6 && picked === 'new' && body?.refused === 'name-taken' && field.dataset.suggested === '1'; i++) {
      name = suggestSoulName(); field.value = name;
      ({ status, body } = await post('/v1/pair/approve', { code, confirm: true, name }));
    }
    if (status === 200) {
      notifyAccountChanged();
      $('said').textContent = 'Added. Going back to your chat app…';
      location.replace(doneHref(back.href));
      return;
    }
    $('said').textContent = oneRefused(body.refused, worldLabel, name);
  } catch (err) { $('said').textContent = (err as Error).message; }
  $<HTMLButtonElement>('one-add').disabled = false;
};
// #7891: "Not now" declines, and the sign-in tells the app; another device gets the sign-in's link and code to match
$('one-decline').onclick = async () => {
  if (!session || !back) return;
  try { await post('/v1/pair/decline', { code }); } catch { /* the sign-in's page says what it knows */ }
  location.replace(back.href);
};
$('one-elsewhere').onclick = () => { if (back) location.assign(back.href); };
$('approve').onclick = async () => {
  if (!session) return;
  const attempt = generation;
  // After a fault, or with no room for a Soul (#9902), nothing was decided: the same click can be tried again (#9850),
  // unless the account changed meanwhile
  const again = () => { if (attempt === generation) $<HTMLButtonElement>('approve').disabled = false; };
  $<HTMLButtonElement>('approve').disabled = true;
  try {
    const { status, body } = await post(request ? `${accountPath}/approve` : '/v1/pair/approve', { code, confirm: true, ...(operator ? { operator: true } : {}) });
    if (status === 200) notifyAccountChanged();
    if (status === 200 && asked) { $('card').hidden = true; $('warn').hidden = true; way(body.soul); }
    $('said').textContent = status === 200 ? words.approved
      : body.refused === 'not-offered' ? NOT_OFFERED : refusedLine(body.refused);
    if (status !== 200 && stillWaiting(body.refused)) again();
  } catch (e) { $('said').textContent = (e as Error).message; again(); }
};
// First day (28 Nov): a Soul's request is declined here too, and its agent's `start` ends with it at once.
$('decline').onclick = async () => {
  if (request || !session) return;
  $<HTMLButtonElement>('decline').disabled = true;
  try {
    const { status, body } = await post('/v1/pair/decline', { code });
    $('said').textContent = status === 200 ? 'Declined. Nothing joined the world.' : alreadyLine(body.refused) ?? (isFault(body.refused) ? FAULT_LINE : `Refused: ${body.refused}`);
    if (status === 200) noRequest();
  } catch (e) { $('said').textContent = (e as Error).message; } finally { $<HTMLButtonElement>('decline').disabled = false; }
};
$('cancel').onclick = async () => {
  if (!request || !session) return;
  try {
    const { status, body } = await post(`${accountPath}/cancel`, {});
    $('said').textContent = status === 200 ? 'Request refused.' : isFault(body.refused) ? FAULT_LINE : `Refused: ${body.refused}`;
    if (status === 200) $('card').hidden = true;
  } catch (e) { $('said').textContent = (e as Error).message; }
};
/** `silent`: the page's first look, signed in already or not; signed out, it opens nothing and says nothing. */
const signIn = async (silent = false) => {
  invalidate(); const attempt = generation;
  try {
    const next = await browserSession(person(), undefined, fetch, silent);
    if (attempt !== generation) return;
    session = next;
    if (next) {
      unsubscribe = next.subscribeIdentity?.(() => { invalidate(); $('said').textContent = 'Account changed. Sign in again.'; });
      if (session === next) { $('signin').hidden = true; noRequest(); await show(); }
      else { unsubscribe?.(); unsubscribe = undefined; }
    } else if (!silent) $('said').textContent = 'Finish signing in, then select Sign in again.';
  } catch (e) { if (!silent) $('said').textContent = (e as Error).message; }
};
$<HTMLFormElement>('who').onsubmit = (e) => { e.preventDefault(); rememberTestPerson(); void signIn(); };
$('who').hidden = !localTestSignIn(location.href);
/** Loopback only: the test person stands in for a provider session that stays signed in, so a local one screen opens
 *  signed in as soul.game's does. */
const TEST_PERSON = 'souls.pair.testPerson';
function rememberTestPerson() { if (localTestSignIn(location.href)) try { local()?.setItem(TEST_PERSON, person()); } catch { /* storage blocked */ } }
if (localTestSignIn(location.href)) try { $<HTMLInputElement>('person').value = local()?.getItem(TEST_PERSON) ?? ''; } catch { /* storage blocked */ }
if (here) {
  document.body.classList.add('one'); $('one').hidden = false; $('signin').textContent = 'Sign in to add your Soul';
  for (const id of ['signin', 'who']) $('one').insertBefore($(id), $('one-small'));
  void worldCard(back!.world).then((w) => { if ($('one-form').hidden) showWorld(w); });
}
$('signin').onclick = () => void signIn();
// trial of 0.137: the code to compare shows at once, and a person already signed in sees the request without a click
$('asked-code').textContent = code ? `Code ${code}` : '';
if (code && !request) void signIn(true);
