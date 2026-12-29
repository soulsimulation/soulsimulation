// The order a page's worker is asked in: every glaze coarse before the first fine one, so that no body waits for the others' fine pictures.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { DataTexture, LOD, Mesh, MeshStandardMaterial } from 'three';
import { make as makeHere, type Ask } from './made.ts';

test('bodies are there with their own glaze as soon as the coarse pictures are, and get the fine ones later', async () => {
  const asked: { size: number; name: string }[] = [], held: (() => void)[] = [];
  (globalThis as { Worker?: unknown }).Worker = class {
    onmessage?: (e: { data: unknown }) => void;
    terminate() {}
    postMessage({ id, ask }: { id: number; ask: Ask }) {
      if ('paint' in ask) asked.push({ size: ask.size, name: ask.paint });
      // A fine picture is only as large as asked for, not painted: what is looked at here is the order and what lies on the body.
      const made = 'paint' in ask ? { size: ask.size, colour: new Uint8Array(4 * ask.size ** 2), relief: new Uint8Array(4 * ask.size ** 2), shine: new Uint8Array(4 * ask.size ** 2) } : makeHere(ask);
      const give = () => this.onmessage?.({ data: { id, made } });
      if ('paint' in ask && ask.size === 1024) held.push(give); else setImmediate(give);
    }
  };
  const { make } = await import('./make.ts'), names = ['amber', 'violet', 'lemon', 'rose', 'moss'], bodies = names.map((colouring, i) => make(i, { colouring }));
  await Promise.all(bodies.map((b) => b.ready));
  const map = (i: number) => ((bodies[i].object as LOD).levels[0].object as Mesh<never, MeshStandardMaterial>).material.map as DataTexture;
  assert.deepEqual(names.map((_, i) => map(i).image.width), [256, 256, 256, 256, 256]);
  await new Promise((r) => setTimeout(r, 20));
  assert.deepEqual(asked.map((a) => a.size), [256, 256, 256, 256, 256, 1024, 1024, 1024, 1024, 1024]);
  assert.deepEqual(asked.slice(5).map((a) => a.name), names);
  let given = 0; map(0).addEventListener('dispose', () => given++);
  held.forEach((give) => give()); await new Promise((r) => setTimeout(r, 20));
  assert.deepEqual(names.map((_, i) => map(i).image.width), [1024, 1024, 1024, 1024, 1024]);
  assert.equal(given, 1, 'the coarse picture gives its room on the card back');
  for (const b of bodies) b.dispose();
});
