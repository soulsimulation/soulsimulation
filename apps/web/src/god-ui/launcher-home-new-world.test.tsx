// #6420: a new world in one click: the New world dialog opens ready (a name, a starter template, Create enabled), and
// the new world opens at #god, which opens God Mode for its owner only.
import test from 'node:test'; import assert from 'node:assert/strict';
import { renderToStaticMarkup } from 'react-dom/server';
import { publishSession } from '../account/auth-session.ts';
import { defaultTemplate, godArrival, NewWorldDialog, suggestName, type LauncherTemplate } from './LauncherHome.tsx';
import { ASKING_AGAIN, askForWorld, CANT_TELL, CANT_TELL_OLD, notYetMade, wishFor, type WorldWish } from './make-world.ts';
import { opensGodOnArrival } from './GodButton.tsx';

Object.assign(globalThis, { location: { origin: 'https://sim.example', pathname: '/', search: '?new=1', hash: '', href: 'https://sim.example/?new=1' } });
const t = (id: string, name = id): LauncherTemplate => ({ id, name, description: '', batches: 0 });
const SOUL_GAME = [t('empty', 'Empty plain'), t('eden', 'Eden village'), t('mars', 'Mars camp')];

test('the dialog opens ready: a two-word name and its address, the sign-in name as god, a starter, Create enabled', () => {
  publishSession({ mode: 'clerk', ready: true, authed: true, label: 'kim', avatarUrl: null, getToken: async () => null, login() {}, logout() {} });
  const html = renderToStaticMarkup(<NewWorldDialog templates={[...SOUL_GAME, t('starter', 'Starter')]} onClose={() => {}}/>);
  const name = /<input id="lh-name"[^>]* value="([^"]*)"/.exec(html)?.[1] ?? '';
  assert.match(name, /^[A-Z][a-z]+ [A-Z][a-z]+$/, 'a generated two-word name');
  assert.match(html, new RegExp(`/w/${name.toLowerCase().replace(' ', '-')}</code>`), 'the address preview under it');
  assert.match(html, /<input id="lh-god"[^>]* value="kim"/, 'the sign-in name as god');
  assert.match(html, /data-template="starter"><input type="radio" name="template" checked=""/, 'the starter chosen');
  const create = /<button type="submit"[^>]*data-create="1"[^>]*>/.exec(html)?.[0] ?? '';
  assert.ok(create && !/disabled/.test(create), 'Create world enabled at once');
  assert.doesNotMatch(html, /validated edits|Soul/, 'no validated edits, nothing about Souls');
});

test('a generated name comes from the short lists, never the account', () => {
  assert.equal(suggestName(() => 0), 'Willow Hollow');
  assert.equal(suggestName(() => 0.9999), 'Juniper Rise');
  for (let i = 0; i < 50; i++) assert.match(suggestName(), /^[A-Z][a-z]+ [A-Z][a-z]+$/);
});

test('the default template: starter, else hello-hamlet, else the first that is not empty, else empty', () => {
  assert.equal(defaultTemplate([...SOUL_GAME, t('hello-hamlet'), t('starter')]), 'starter');
  assert.equal(defaultTemplate([...SOUL_GAME, t('hello-hamlet')]), 'hello-hamlet');
  assert.equal(defaultTemplate(SOUL_GAME), 'eden', "soul.game's list of 6 Dec: Eden village, not Empty plain");
  assert.equal(defaultTemplate([t('empty')]), 'empty');
  assert.equal(defaultTemplate([]), 'empty');
});

test('after Create the page goes to the new world at #god', () => {
  assert.equal(godArrival('/w/willow-hollow/', 'https://sim.example/?new=1'), 'https://sim.example/w/willow-hollow/#god');
  assert.equal(godArrival('https://soul.example/w/a/#watch', 'https://sim.example/'), 'https://soul.example/w/a/#god');
});

test('#god opens God Mode for the world\'s owner; a visitor gets nothing from it', () => {
  assert.equal(opensGodOnArrival('#god', true), true);
  assert.equal(opensGodOnArrival('#god', false), false, 'a visitor, or before the world has answered');
  assert.equal(opensGodOnArrival('#watch', true), false);
  assert.equal(opensGodOnArrival('', true), false);
});

test('#9694: after five minutes with the machine that makes worlds down, the dialog says no world was made; one begun is still starting', () => {
  assert.deepEqual(notYetMade('worlds.machine-unreachable', false), { phase: 'error', message: 'The machine that makes new worlds does not answer, so your world was not made. Try again in a few minutes.' });
  for (const [code, begun] of [['worlds.machine-unreachable', true], ['directory.unreachable', false], ['world.starting', true]] as const) assert.equal(notYetMade(code, begun).phase, 'starting', `${code} ${begun}`);
});

/** A launcher in a few lines: a world per key, `keyed` false as before #9899 (it makes the key itself). `lose` counts the
 *  next answers lost after their request arrived; `starting` the 202s before a world is made. */
function launcher({ keyed = true, lose = 0, starting = 0 } = {}) {
  const l = { lose, starting, asks: [] as Record<string, unknown>[], worlds: new Map<string, string>(), minted: 0 };
  const post = async (body: object): Promise<Response> => {
    const b = body as { key?: string; ask?: string }; l.asks.push(b as Record<string, unknown>);
    const key = b.key ?? (keyed ? b.ask : undefined) ?? `made-here-${++l.minted}`, slug = l.worlds.get(key) ?? (l.worlds.size ? `glen-${l.worlds.size + 1}` : 'glen');
    const ready = l.starting-- <= 0; if (ready) l.worlds.set(key, slug);
    if (l.lose-- > 0) throw new TypeError('Failed to fetch');
    return ready ? Response.json({ url: `/w/${slug}/` }, { status: 201 }) : Response.json({ code: 'world.starting', key, slug, retry_after: 2 }, { status: 202 });
  };
  return { l, post };
}
const FORM = { name: 'Glen', template: 'eden', timeZone: 'Etc/UTC' };
/** `askForWorld` on a clock of its own; → its end and what the dialog said on the way. */
async function make(post: (body: object, again: boolean) => Promise<Response>, wish: WorldWish, keyed = true) {
  let t = 0; const said: (string | undefined)[] = [];
  const end = await askForWorld({ form: FORM, wish, keyed, post, say: (m) => said.push(m), closed: () => false, wait: async (ms) => { t += ms; }, now: () => t });
  return { end, said, took: t };
}

test('#9899: the line breaks after the request arrived: the page says it cannot tell, asks again with its key, and opens the one world', async () => {
  const { l, post } = launcher({ lose: 2 }), wish = wishFor(null, FORM);
  assert.match(wish.ask, /^[0-9a-f]{32}$/, 'the key the directory takes');
  const { end, said } = await make(post, wish);
  assert.deepEqual(end, { phase: 'made', url: '/w/glen/' }); assert.deepEqual(said, [ASKING_AGAIN, ASKING_AGAIN]);
  assert.equal(l.worlds.size, 1); assert.deepEqual(l.asks.map((a) => a.ask), Array(3).fill(wish.ask));
});

test('#9899: a line down for five minutes ends in "can\'t tell"; Create again for the same world is the same wish, for another a new one', async () => {
  const { l, post } = launcher({ lose: Infinity }), wish = wishFor(null, FORM);
  const down = await make(post, wish);
  assert.deepEqual(down.end, { phase: 'unsure', message: CANT_TELL }); assert.ok(down.took >= 4.9 * 60_000);
  l.lose = 0;
  const same = wishFor(wish, { ...FORM }); assert.equal(same, wish);
  assert.deepEqual((await make(post, same)).end, { phase: 'made', url: '/w/glen/' }); assert.equal(l.worlds.size, 1);
  assert.notEqual(wishFor(wish, { ...FORM, name: 'Vale' }).ask, wish.ask);
});

test('#9899: a proxy\'s own page is no answer; a refusal is one, and the next Create after it is a new wish', async () => {
  let n = 0; const wish = wishFor(null, FORM), was = wish.ask;
  const { end, said } = await make(async () => (n++ ? Response.json({ code: 'label-taken', message: 'That name is taken.' }, { status: 409 }) : new Response('<html>502</html>', { status: 502 })), wish);
  assert.deepEqual([said, end], [[ASKING_AGAIN], { phase: 'error', message: 'That name is taken.' }]);
  assert.notEqual(wishFor(wish, FORM).ask, was);
});

test('#9899: with a launcher from before it: an unbroken create as ever; a break before its key: one ask, and the words say to look first; a break after it: the same world', async () => {
  const plain = launcher({ keyed: false, starting: 2 });
  assert.equal((await make(plain.post, wishFor(null, FORM), false)).end.phase, 'made'); assert.equal(plain.l.worlds.size, 1);
  const early = launcher({ keyed: false, lose: 1 });
  assert.deepEqual((await make(early.post, wishFor(null, FORM), false)).end, { phase: 'unsure', message: CANT_TELL_OLD }); assert.equal(early.l.asks.length, 1, 'never asked for a second world by itself');
  const late = launcher({ keyed: false, starting: 1 }), wish = wishFor(null, FORM); let sent = 0;
  const end = (await make((b) => { if (++sent === 2) late.l.lose = 1; return late.post(b); }, wish, false)).end;
  assert.equal(end.phase, 'made'); assert.equal(late.l.worlds.size, 1);
});

test('#9899: once the world is being made, one answer about something else (the sign-in, creation switched off) is asked past, and the wish stays', async () => {
  for (const status of [401, 429, 503]) {
    const { l, post } = launcher({ starting: 1 }), wish = wishFor(null, FORM), key = wish.ask; let n = 0;
    const { end } = await make(async (b) => (++n === 2 ? Response.json({ code: 'elsewhere', message: 'Nothing was made.' }, { status }) : post(b)), wish);
    assert.deepEqual([end.phase, l.worlds.size, wishFor(wish, FORM).ask], ['made', 1, key], String(status));
  }
  // for the whole five minutes: it was begun, so it is still starting
  const { post } = launcher({ starting: 1 }); let n = 0;
  assert.equal((await make(async (b) => (n++ ? Response.json({ code: 'signin-required' }, { status: 401 }) : post(b)), wishFor(null, FORM))).end.phase, 'starting');
});
