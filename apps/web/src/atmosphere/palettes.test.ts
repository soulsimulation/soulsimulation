// #11318: every sky palette a creator is offered (content/sky/palettes.json, the one list, which the creator client
// carries) changes the sky one sees, and every look the page has is on offer.
//   node --test apps/web/src/atmosphere/palettes.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import OFFERED from '../../../../content/sky/palettes.json' with { type: 'json' };
import { SKY_LOOKS } from './palettes.ts';

(globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
const { createWorldAtmosphere } = await import('../light/WorldAtmosphere.ts');

/** The sky's colours overhead and at the horizon as the page draws them at noon under `palette`; with `then`, those of the
 *  next frame once the world names that one, the page still open. */
function noon(palette: string, then?: string) {
  const scene = new THREE.Scene(), root = new THREE.Group(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 600);
  scene.background = new THREE.Color('#78b2d5'); root.userData.edenSkyPalette = palette;
  const sun = new THREE.DirectionalLight('#fff5dd', 2); scene.add(root, sun, sun.target, new THREE.HemisphereLight('#ffffff', '#888888', 1));
  const atmosphere = createWorldAtmosphere(scene);
  const draw = (seconds: number) => atmosphere.update({ seconds, dt: 1 / 60, daylight: 1, camera, eden: true, profile: 'world', reducedMotion: false, clock: '2026-06-05T12:00:00', indoors: () => false,
    weather: { kind: 'clear', clouds: 0, rain: 0, wind: 0, fog: 0, intensity: 1 } } as Parameters<typeof atmosphere.update>[0]);
  draw(0); if (then) { root.userData.edenSkyPalette = then; draw(1 / 60); }
  let seen: string[] = [];
  scene.traverse((o) => {
    const u = ((o as THREE.Mesh).material as THREE.ShaderMaterial | undefined)?.uniforms;
    if (u?.uZenith && u.uHorizon) seen = [u.uZenith, u.uHorizon].map((c) => (c.value as THREE.Color).getHexString());
  });
  atmosphere.dispose();
  return seen;
}

test('#11318: each sky palette on offer draws a noon sky no other does', () => {
  const drawn = new Map<string, string>();
  for (const p of OFFERED) {
    const [zenith, horizon] = noon(p);
    assert.ok(zenith && horizon, `${p}: the sky was not found`);
    const same = drawn.get(`${zenith} ${horizon}`);
    assert.equal(same, undefined, `${p} looks just like ${same}`);
    drawn.set(`${zenith} ${horizon}`, p);
  }
  assert.equal(noon('dusk').join(' '), noon('clear-day').join(' '), 'an hour\'s name is no colour: it is not on the list');
});

test('#11318: every look the page has is on offer', () => {
  assert.deepEqual(Object.keys(SKY_LOOKS).filter((p) => !OFFERED.includes(p)), []);
});

test('#11318: a palette set while the page is open is drawn in the next frame', () => {
  assert.deepEqual(noon('clear-day', 'mars-desert'), noon('mars-desert'));
  assert.deepEqual(noon('mars-desert', 'clear-day'), noon('clear-day'));
});
