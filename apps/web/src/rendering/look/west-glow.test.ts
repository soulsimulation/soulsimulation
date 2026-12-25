import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';

(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
const { setWestGlow, westGlowPatch, westGlowUniforms, westShare } = await import('./west-glow.ts');
const { lookFrames } = await import('./registry.ts');
await import('./index.ts');
const { Daylight } = await import('../../daylight.ts');
const { resolveLook } = await import('./record.ts');
const { WORLD_LOOKS } = await import('./worlds.ts');
const { setEquatorSun } = await import('../../sun-site.ts');

const luma = (c: THREE.Color) => c.r * 0.2126 + c.g * 0.7152 + c.b * 0.0722;
const toward = (x: number, y: number, z: number, d: THREE.Vector3) => westShare(new THREE.Vector3(x, y, z).normalize().dot(d));

void test('what faces the sunset gets eight times what level ground gets, what is turned away nothing', () => {
  const light = { sun: new THREE.DirectionalLight(0xffffff, 0), baked: new THREE.DirectionalLight() }; light.sun.position.set(-10, 0.5, 0);
  setWestGlow(0.1, light); const { uWestDir: { value: d }, uWestGlow: { value: g } } = westGlowUniforms;
  assert.ok(Math.abs(d.length() - 1) < 1e-9 && d.x < -0.98 && d.y > 0);
  assert.ok(Math.abs(g.r * toward(0, 1, 0, d) - 0.1) < 1e-3, 'level ground gets what it is owed');
  const ground = toward(0, 1, 0, d); assert.ok(toward(-1, 0, 0, d) > 8 * ground); assert.equal(toward(1, 0, 0, d), 0); assert.ok(toward(0, 0, 1, d) < ground, 'and little on what looks along it');
  setWestGlow(0); assert.equal(luma(g), 0);
});

void test('through the whole evening open ground stays as bright; with no shadow map yet that light comes from the whole sky', () => {
  setEquatorSun(true);
  try {
    const world = resolveLook('full', Object.values(WORLD_LOOKS).find((w) => (w.light?.sunsetWest ?? 0) > 0)!), frame = lookFrames().find((f) => f.id === 'light')!.frame!;
    const scene = new THREE.Scene(), light = new Daylight(scene); light.setNightLighting(true);
    const at = (minutes: number, from: unknown, ready: boolean) => {
      const time = `2026-06-21T${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, '0')}:00`, lights = new Proxy(light, { get: (o, k) => k === 'baked' ? Object.assign(new THREE.DirectionalLight(), { userData: { stillShadow: { ready } } }) : typeof Reflect.get(o, k) === 'function' ? (Reflect.get(o, k) as () => void).bind(o) : Reflect.get(o, k) });
      for (let i = 0; i < 3; i++) { light.update(time); frame({ scene, light: lights, daylight: light.daylight, tier: 'full', record: { ...world, light: { ...world.light, sunsetFrom: from } } } as never); } light.update(time);
      const up = light.sun.position.clone().sub(light.sun.target.position).normalize().y, { uWestGlow, uWestDir } = westGlowUniforms, glow = luma(uWestGlow.value);
      return { glow, flat: luma(light.sun.color) * light.sun.intensity * up + luma(light.hemi.color) * light.hemi.intensity + glow * westShare(uWestDir.value.y) };
    };
    for (let m = 17 * 60; m <= 18 * 60 + 40; m += 10) {
      const now = at(m, world.light.sunsetFrom, true), none = at(m, world.light.sunsetFrom, false), before = at(m, 0, true);
      assert.ok(Math.abs(now.flat / before.flat - 1) < 0.01, `${m}: ${now.flat} against ${before.flat}`); assert.ok(Math.abs(none.flat / before.flat - 1) < 0.01); assert.equal(none.glow, 0); assert.equal(now.glow > 0, m > 17 * 60 + 14, String(m));
    }
  } finally { setWestGlow(0); setEquatorSun(false); }
});

void test('only on computers, only with the map of all still things, never on panes; and no world has it unasked', () => {
  const record = resolveLook('full', Object.values(WORLD_LOOKS).find((w) => (w.light?.sunsetWest ?? 0) > 0)!), clay = new THREE.MeshStandardMaterial(), mesh = new THREE.Mesh();
  assert.equal(westGlowPatch.applies(clay, mesh, record, 'full'), true); assert.equal(westGlowPatch.applies(clay, mesh, record, 'phone'), false);
  assert.equal(westGlowPatch.applies(clay, mesh, { ...record, light: { ...record.light, wholeShadows: false } }, 'full'), false);
  assert.equal(resolveLook('full').light.sunsetWest, 0);
});
