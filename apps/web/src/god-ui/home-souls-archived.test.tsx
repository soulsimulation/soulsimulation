// node --import ./tools/test-harness/web-loader.mjs --test apps/web/src/god-ui/home-souls-archived.test.tsx
// #9693: the home's My Souls says why a Soul is offline when its world is archived; any other Soul reads as before.
import test from 'node:test';
import assert from 'node:assert/strict';
import { renderToStaticMarkup } from 'react-dom/server';
import HomeSoulCards, { SoulModal } from './HomeSoulCards.tsx';
import type { HomeSoul, HomeWorld } from './HomeSouls.tsx';

Object.assign(globalThis, { location: { origin: 'https://sim.example', pathname: '/', search: '', hash: '' } });
const soul = (name: string, world: HomeWorld): HomeSoul => ({ id: `s_${name}`, name, description: '', bornAt: null, photoUrl: null, body: null, worlds: [world] });
const gale = soul('Gale', { slug: 'orchard', name: 'The Orchard', url: null, archived: true });
const fern = soul('Fern', { slug: 'fresh', name: 'Fresh Fields', url: '/w/fresh/' });
const modal = (s: HomeSoul) => renderToStaticMarkup(<SoulModal soul={s} onClose={() => {}}/>).replaceAll('&#x27;', "'");

test('a Soul whose world is archived: its card says so, and its details say why it is offline, what is kept and whom to ask', () => {
  const [first, second] = renderToStaticMarkup(<HomeSoulCards souls={[gale, fern]}/>).split('data-home-soul="s_Fern"');
  assert.match(first, /World archived/);
  assert.doesNotMatch(second, /archived/i, 'the other Soul\'s card is as before');
  const html = modal(gale);
  assert.ok(html.includes("This world is archived: it was taken down on purpose, and nothing is broken. Gale is not retired, and nothing of it is lost. It can go on there if the world is restored: ask the world's creator, or the site's operator, who can restore it."));
  assert.match(html, /The Orchard/);
  assert.doesNotMatch(html, /<a |Follow/, 'no link to a world that does not answer');
  assert.match(modal({ ...gale, name: 'Unnamed Soul' }), /Your Soul is not retired/);
});

test('a Soul in any other world reads as before, whether or not it is connected', () => {
  const html = modal(fern);
  assert.match(html, /<li><a href="\/w\/fresh\/\?follow=1#soul\/s_Fern" data-follow-world="fresh"><span>Fresh Fields<\/span><span class="hs-go">Follow Fern →<\/span><\/a><\/li>/);
  assert.doesNotMatch(html, /archived/i);
});
