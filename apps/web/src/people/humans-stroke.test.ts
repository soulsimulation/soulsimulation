import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { CHARACTER_WIRE, CHARACTER_CLIPS } from './character-wire.ts';
import { templateFromGltf, type Template } from './people.ts';
import { HumanViews, setHumanGround, strokeReady, type SampledHuman } from './humans.ts';

import { STROKE_CONTACT } from './stroke-contact.ts';

const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
/** One of the page's own bodies, as tall as a composed look says (people.ts bodyScaleOf). */
async function template(name: 'casual' | 'punk' | 'woman', height: number): Promise<Template> {
  const wire = CHARACTER_WIRE[name], load = async (file: string) => { const b = await readFile(rigDir + '/' + file); return new GLTFLoader().parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const mesh = await load(wire.mesh); mesh.animations = (await load(wire.clips)).animations; assert.ok(CHARACTER_CLIPS[wire.clips]);
  mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}

await strokeReady();
test('stroke: the strings cross the contact at the recorded time with both feet planted', async t => {
  setHumanGround(() => 0);
  try {
    for (const name of ['casual', 'woman', 'punk'] as const) for (const height of [1.45, 1.75, 2]) {
      const views = new HumanViews();
      views.setTemplates([await template(name, height)]);
      try {
        const draw = (seconds?: number, active = true) => {
          const f: SampledHuman = { id: 'player', p: [2, 0, 3], yaw: 1.35, walk: 0, walkDist: 0, activity: 'idle', activityAge: 9, stroke: active ? { seconds } : undefined };
          views.setFrame([f], 9 + (seconds ?? 0));
          views.render(1);
          return views.bodyObject('player')!;
        };
        const h = draw();
        const hoop = h.getObjectByProperty('type', 'LineSegments')!.parent!;
        const feet = () => ['FootL', 'FootR'].map(id => h.getObjectByName(id)!.getWorldPosition(new THREE.Vector3()));
        const fixed = feet();
        let drift = 0, gap = 0, speed = 0;
        const centre = () => h.worldToLocal(hoop.children.find(c => (c as THREE.Mesh).geometry.type === 'TorusGeometry')!.getWorldPosition(new THREE.Vector3()));
        const ready = centre();
        let prev = ready;
        for (let i = -33; i <= 45; i++) {
          draw(i / 60);
          const now = centre();
          if (i === 0) gap = now.distanceTo(new THREE.Vector3(...STROKE_CONTACT));
          if (i === 1) speed = (now.x - prev.x) * 60;
          feet().forEach((p, j) => { drift = Math.max(drift, p.distanceTo(fixed[j])); });
          prev = now;
        }
        assert.ok(drift < .0001, 'feet fixed on the floor');
        assert.ok(gap < .001, 'centre of the strings at contact');
        assert.ok(speed > 4, 'drives forward through the ball');
        assert.ok(centre().distanceTo(ready) < .001, 'settles back into the ready pose');
        draw(0);
        assert.ok(centre().distanceTo(new THREE.Vector3(...STROKE_CONTACT)) < .001, 'seeking back to contact');
        t.diagnostic(`${name} ${height}: drift ${drift} gap ${gap} speed ${speed}`);
        draw(0, false);
        assert.equal(hoop.visible, false);
      } finally { views.clear(); }
    }
  } finally { setHumanGround(null); }
});
