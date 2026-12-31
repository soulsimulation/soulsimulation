// node --test apps/web/src/start/ended-once.test.ts — #12010: on a phone, the opening after one that the browser ended builds nothing and says why.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { entryPrefetchScript } from './snapshot-prefetch.ts';
import { phasedLoaderScript } from './phased-entry.ts';

const html = readFileSync(new URL('../../index.html', import.meta.url), 'utf8');
const code = /<script id="ended-once">([\s\S]*?)<\/script>/.exec(html)![1];
type Listeners = Record<string, (() => void)[]>;
const WORLDS = { worlds: [{ key: 'verdelis-eden', state: 'running', url: '/w/verdelis-eden/', name: 'Verdelis Eden' }] };

/** One tab of a browser: its store lives on from opening to opening, its clock is ours. */
class Tab {
  store = new Map<string, string>(); now = 1_000_000;
  coarse: boolean; screen: { width: number; height: number };
  constructor({ coarse = true, screen = { width: 390, height: 844 } } = {}) { this.coarse = coarse; this.screen = screen; }
  open(href = 'https://soul.game/w/eden/', things = 14_000) {
    const u = new URL(href), at: Listeners = {}, tab = this; let tick: (() => void) | null = null, reloads = 0;
    const parts: Record<string, any> = { p: {}, button: { addEventListener: (_: string, f: () => void) => { parts.button.press = f; } }, a: {} }, shown: any[] = [];
    const on = (n: string, f: () => void) => { (at[n] ??= []).push(f); };
    const document = { visibilityState: 'visible', addEventListener: on, body: { appendChild: (x: unknown) => shown.push(x) },
      querySelector: () => ({ content: 'https://soul.game/__sim/thumbs/eden/a.jpg' }), createElement: () => ({ style: {}, setAttribute() {}, querySelector: (s: string) => parts[s] }) };
    const sessionStorage = { getItem: (k: string) => tab.store.get(k) ?? null, setItem: (k: string, v: string) => { tab.store.set(k, v); }, removeItem: (k: string) => { tab.store.delete(k); } };
    const window: Record<string, any> = { sessionStorage, addEventListener: on, matchMedia: () => ({ matches: tab.coarse }), __simConfig: { worldName: 'Eden 2026' }, __soulsEntity: { layer: { entityCount: things } },
      fetch: async () => ({ json: async () => WORLDS }) };
    vm.runInNewContext(code, { window, document, screen: tab.screen, Date: { now: () => tab.now }, location: { pathname: u.pathname, search: u.search, hash: u.hash, reload: () => { reloads++; } },
      setInterval: (f: () => void) => { tick = f; return 1; }, clearInterval: () => { tick = null; } });
    const say = (n: string) => (at[n] ?? []).forEach((f) => f());
    say('DOMContentLoaded');
    return { held: window.__soulsHeld === true, shown, parts, reloads: () => reloads,
      /** Open and in front for this long. */
      lives(seconds: number) { for (let i = 0; i < seconds; i += 2) { tab.now += 2000; tick?.(); } },
      hides() { document.visibilityState = 'hidden'; say('visibilitychange'); }, shows() { document.visibilityState = 'visible'; say('visibilitychange'); },
      leaves() { say('pagehide'); tick?.(); }, comesBack() { say('pageshow'); } };
  }
}
/** A tab whose page ended without a word a second ago. */
const ended = (o?: ConstructorParameters<typeof Tab>[0], href?: string, things?: number) => { const t = new Tab(o); t.open(href, things).lives(40); t.now += 1000; return t; };

test('a phone\'s page that ended without a word: the next opening builds nothing and says why', async () => {
  const p = ended().open(); assert.ok(p.held); assert.equal(p.shown.length, 1);
  assert.equal(p.parts.p.textContent, 'Eden 2026 is probably too large for this phone\u2019s browser. It runs on a computer.');
  assert.match(p.shown[0].style.backgroundImage, /thumbs\/eden\/a\.jpg/);
  assert.equal(p.parts.a.href, '/', 'until the site has answered: its other worlds');
  await new Promise((r) => setImmediate(r));
  assert.deepEqual([p.parts.a.href, p.parts.a.textContent], ['/w/verdelis-eden/', 'Visit Verdelis Eden']);
});
test('held, no script of the head asks for the world; not held, they do', () => {
  const asks = (held: boolean) => { const out: string[] = [], window: Record<string, unknown> = { __soulsHeld: held, __simConfig: { worldEngine: true } }, document = { createElement: () => ({}), head: { appendChild: (l: { src?: string; href?: string }) => out.push(l.src ?? l.href!) } };
    const g = { window, document, location: { pathname: '/w/eden/', search: '', hash: '' }, setTimeout: () => 0, fetch: (u: string) => { out.push(u); return Promise.resolve({ headers: { get: () => null } }); }, matchMedia: () => ({ matches: true }), screen: { width: 390, height: 844 }, navigator: {} };
    vm.runInNewContext(entryPrefetchScript(''), g); vm.runInNewContext(phasedLoaderScript({ entry: '/e.js', preloads: [] }, { entry: '/m.js', preloads: [] }), g); return out; };
  assert.deepEqual(asks(true), []); assert.ok(asks(false).length >= 3);
  for (const s of [/<script id="clerk-presync">\(function\(\)\{try\{if\(window\.__soulsHeld\)return;/, /if\(window\.__soulsHeld\|\|!\/\\\/w[^\n]*b\.id='boot-arrival'/]) assert.match(html, s);
  assert.ok(html.indexOf('id="ended-once"') < html.indexOf('id="clerk-presync"'), 'before the first of them');
});
test('Try again really tries again: the world opens, and only another ending brings the words back', () => {
  const t = ended(), p = t.open(); p.parts.button.press(); assert.equal(p.reloads(), 1); p.leaves();
  t.now += 500; const again = t.open(); assert.equal(again.held, false); assert.equal(again.shown.length, 0);
  again.lives(20); t.now += 1000; assert.ok(t.open().held);
});
test('never on a computer, whatever quality its address asks for, nor on a tablet', () => {
  assert.equal(ended({ coarse: false, screen: { width: 1440, height: 900 } }).open().held, false);
  assert.equal(ended({ coarse: false, screen: { width: 1440, height: 900 } }, 'https://soul.game/w/eden/?quality=phone').open('https://soul.game/w/eden/?quality=phone').held, false);
  assert.equal(ended({ screen: { width: 820, height: 1180 } }).open().held, false);
});
test('closed or reloaded by the person, or left for another page: no words', () => {
  const t = new Tab(), p = t.open(); p.lives(40); p.leaves(); t.now += 500; assert.equal(t.open().held, false);
  const b = new Tab(), q = b.open(); q.lives(10); q.leaves(); q.comesBack(); q.lives(10); b.now += 500; assert.ok(b.open().held, 'back from the browser\'s own store of pages, it counts again');
});
test('ended while another tab or app was in front, or the phone was locked: no words', () => {
  const t = new Tab(), p = t.open(); p.lives(40); p.hides(); p.lives(10); t.now += 1000; assert.equal(t.open().held, false);
  const u = new Tab(), q = u.open(); q.lives(10); q.hides(); q.shows(); q.lives(10); u.now += 1000; assert.ok(u.open().held, 'in front again, it counts again');
});
test('battery empty or phone turned off: no words, the last sign of life is too old', () => {
  const t = new Tab(); t.open().lives(40); t.now += 31_000; assert.equal(t.open().held, false);
});
test('a world that is not large, another world, an ending before the world was in: no words', () => {
  assert.equal(ended(undefined, undefined, 4_999).open(undefined, 4_999).held, false);
  assert.equal(ended().open('https://soul.game/w/rna-studio/').held, false);
  assert.equal(ended(undefined, undefined, 0).open().held, false);
});
test('a pairing, a sign-in step and a picture page always open', () => {
  for (const x of ['#approve/AB12', '#godpair/ABCD-EFGH', '#join', '?__clerk_synced=true', '?shot=1']) assert.equal(ended().open('https://soul.game/w/eden/' + x).held, false, x);
  assert.ok(ended().open('https://soul.game/w/eden/#soul/s_Avery').held);
});
test('a browser that keeps nothing: the page opens as ever', () => {
  const t = ended(); t.store.get = () => { throw Error('no store'); }; assert.equal(t.open().held, false);
});
