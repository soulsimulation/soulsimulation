// The look's multipliers and the weather share the page's lights: whichever changes, the sun that is drawn has both (#10198).
// A frame as LiveWorld.tsx runs it: the clock's light, the weather over it, then the look's scale, then the picture.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';

(globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
const { Daylight } = await import('./daylight.ts');
const { ScaledNumber } = await import('./atmosphere/lighting.ts');
const { setEquatorSun } = await import('./sun-site.ts');

const at = (hour: number, ms = 0) => new Date(Date.UTC(2026, 5, 21, 0, 0, 0) + Math.round(hour * 3600_000) + ms).toISOString().slice(0, 23);
const page = (cloud: number) => {
  const light = new Daylight(new THREE.Scene()); light.setNightLighting(true);
  const sun = new ScaledNumber(() => light.sun.intensity, (v) => { light.sun.intensity = v; }), hemi = new ScaledNumber(() => light.hemi.intensity, (v) => { light.hemi.intensity = v; });
  return { light, frame: (clock: string, scale?: (l: InstanceType<typeof Daylight>) => [number, number, number]) => { light.update(clock); sun.apply(1 - 0.72 * cloud); hemi.apply(1 - 0.1 * cloud); if (scale) light.setLookScale(...scale(light)); } };
};
const equator = (run: () => void) => { setEquatorSun(true); try { run(); } finally { setEquatorSun(false); } };

void test('a look that goes with the daylight leaves the weather on the sun, in every frame of a dusk', () => equator(() => {
  for (const cloud of [0.15, 1]) {
    const p = page(cloud), plain = page(cloud), scale = (l: { daylight: number | null }): [number, number, number] => [1.45 * (l.daylight ?? 1), 1 - 0.28 * (l.daylight ?? 1), 1];
    let seen = 0, before: [number, number, number] | null = null;
    for (let i = 0; i < 600; i++) {
      p.frame(at(17.5, i * 33), scale); plain.frame(at(17.5, i * 33));
      if (before) { seen++; assert.ok(Math.abs(p.light.sun.intensity / (plain.light.sun.intensity * before[0]) - 1) < 1e-9, `sun, frame ${i}`); assert.ok(Math.abs(p.light.hemi.intensity / (plain.light.hemi.intensity * before[1]) - 1) < 1e-9, `sky, frame ${i}`); }
      before = scale(p.light);
    }
    assert.equal(seen, 599);
  }
}));

void test('with the look off the lights are, to the last bit, what they are without it, all day', () => equator(() => {
  const never = page(0.4), off = page(0.4), all = (l: InstanceType<typeof Daylight>) => [l.sun.intensity, l.hemi.intensity, l.fill.intensity, ...l.sun.color.toArray(), ...l.hemi.color.toArray(), l.daylight, l.elevation];
  for (let h = 0; h < 24; h += 0.05) { never.frame(at(h)); off.frame(at(h), () => [1, 1, 1]); assert.deepEqual(all(off.light), all(never.light), at(h)); }
}));

void test('a look switched off gives the page its own light back with the next frame, also while the clock stands', () => equator(() => {
  const p = page(0.4), plain = page(0.4), noon = at(12), look = (): [number, number, number] => [1.45, 0.72, 1];
  p.frame(noon, look); p.frame(noon, look); plain.frame(noon); assert.ok(Math.abs(p.light.sun.intensity / plain.light.sun.intensity - 1.45) < 1e-9);
  p.light.setLookScale(1, 1, 1); p.frame(noon); p.frame(noon); assert.equal(p.light.sun.intensity, plain.light.sun.intensity); assert.equal(p.light.hemi.intensity, plain.light.hemi.intensity);
}));

void test('a share of the sky that stays the same is written once: the weather keeps its hold while the daylight goes', () => equator(() => {
  const p = page(0.4), plain = page(0.4), share = (l: InstanceType<typeof Daylight>): [number, number, number] => { l.setSkyShare(0.12); return [1, 1, 1]; };
  for (let i = 0; i < 300; i++) { p.frame(at(17.5, i * 33), share); plain.frame(at(17.5, i * 33)); if (i) { assert.equal(p.light.sun.intensity, plain.light.sun.intensity, `sun, frame ${i}`); assert.ok(Math.abs(p.light.hemi.intensity / plain.light.hemi.intensity - 0.12) < 1e-9, `sky, frame ${i}`); } }
}));

void test('the look asks for soft ends of the sun\'s shadows where it dresses the scene, and never on a phone, which keeps no second map (#10212)', async () => {
  const { SOFT_RIM } = await import('./rendering/WorldLook.ts'), { dressedByName } = await import('./rendering/look/first-load.ts');
  const eye = new THREE.Vector3(0, 2, 9), mid = new THREE.Vector3();
  for (const bakedShadow of [true, false]) {
    const scene = new THREE.Scene(), light = new Daylight(scene, { bakedShadow }), ask = () => { light.follow(mid, eye); return light.sun.shadow.intensity; };
    assert.equal(ask(), 1); dressedByName.set(scene, () => false); assert.equal(ask(), bakedShadow ? SOFT_RIM : 1); dressedByName.delete(scene); assert.equal(ask(), 1);
    light.dispose();
  }
});
