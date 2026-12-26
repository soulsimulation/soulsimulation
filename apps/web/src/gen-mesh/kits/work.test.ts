// A work kept as text, drawn as it was saved: every row of a drawing in its place, words as a caption, nobody's markup.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { forgetAllText, forgetText, textHeld } from './slide.ts';
import { drawWork, layWork, marksOf, workRows } from './work.ts';

const FLOWERS = '🟡\n　　　　🟡🟤🟡\n　🟣　　　🟡　　　🟠\n🟣🟡🟣　　🟩　　🟠🟡🟠\n　🟣　🩷　🟩　⚪　🟠\n🍃🟩🩷🟡🩷🟩⚪🟡⚪🟩🍃\n　🍃🟩🩷🟩🟩🟩⚪🟩🍃\n　　🟫🟧🟧🟧🟧🟧🟫\n　　　🟧🟧🟧🟫🟫\n　　　🟧🟧🟧🟫🟫\n　　　　🟫🟫🟫';
/** A letter is half as wide as it is high here, a picture as wide. */
const measure = (t: string, px: number) => [...t].reduce((w, c) => w + (/\p{Emoji_Presentation}/u.test(c) ? px : px / 2), 0);
const S = 768;

test('a drawing of eleven rows is all there, each mark in the cell it was put in', () => {
  const m = marksOf(FLOWERS)!;
  assert.deepEqual([m.rows, m.cols], [11, 22]);
  assert.equal(m.marks.length, [...FLOWERS].filter((c) => c.trim()).length, 'no mark is lost, and no gap is one');
  const at = (row: number) => m.marks.filter((x) => x.row === row).map((x) => `${x.text}${x.col}`).join(' ');
  assert.equal(at(1), '🟡8 🟤10 🟡12');
  assert.equal(at(10), '🟫8 🟫10 🟫12', 'the last row, the foot of the pot');
  const laid = layWork(FLOWERS, 'Five Flowers in a Pot', S, S, measure), { cell, x, y } = laid.marks!;
  for (const k of m.marks) assert.ok(x + k.col * cell >= 0 && x + (k.col + k.wide) * cell <= S && y + k.row * 2 * cell >= 0 && y + (k.row + 1) * 2 * cell <= laid.title!.top, 'on the canvas, above the title');
  assert.deepEqual(laid.title!.rows, ['Five Flowers in a Pot']);
});

test('letters set as a drawing keep their columns, whatever they are made of', () => {
  const m = marksOf(' /\\_/\\\n( o.o )\n > ^ <')!;
  assert.deepEqual(m.marks.filter((x) => x.row === 0).map((x) => x.col), [1, 2, 3, 4, 5]);
  assert.equal(m.cols, 7);
  const same = (rows: string) => marksOf(rows)!.marks.map((x) => x.col); // a family is one picture, a flag too
  assert.deepEqual(same('👨‍👩‍👧🟦\n🇫🇷🟦'), [0, 2, 0, 2]);
});

test('words are a caption: whole while they fit, ended with an ellipsis when they do not, broken only between words', () => {
  const all = (t: { rows: string[] }) => t.rows.join(' ');
  assert.equal(marksOf('One red square on a black field'), null);
  assert.equal(marksOf('Roses are red,\nviolets are blue.'), null, 'a verse is words');
  assert.equal(marksOf('池のほとり\n春の朝'), null, 'in any writing');
  for (const words of ['One red square on a black field', 'ein Großstadtbahnhofsvorplatz im Regen', 'пруд на рассвете, туман над водой']) {
    const t = layWork(words, 'Signal', S, S, measure).words!;
    assert.equal(all(t), words);
    for (const r of t.rows) assert.ok(measure(r, t.size) <= S * 0.9 + 1);
  }
  const long = 'a pond at dawn with mist over the water and '.repeat(90), t = layWork(long, '', S, S, measure).words!;
  assert.ok(all(t).endsWith('…') && t.size >= S / 24, 'never smaller than can be read');
  assert.ok(t.top >= 0 && t.top + t.rows.length * t.size * 1.2 <= S + 1);
});

test('a long title takes two rows at most and leaves the work its room', () => {
  const t = layWork(FLOWERS, 'The Afternoon We All Walked Out to the Lake and Nobody Remembered the Bread, a Study in Yellow '.repeat(3), S, S, measure);
  assert.equal(t.title!.rows.length, 2); assert.ok(t.title!.rows[1]!.endsWith('…'));
  assert.equal(t.marks!.marks.length, marksOf(FLOWERS)!.marks.length);
  assert.equal(layWork(FLOWERS, '', S, S, measure).title, undefined);
});

test('what a work is made of is only ever characters on the canvas', () => {
  assert.deepEqual(workRows('\n\n\u202eevil\u0007\u200b\r\nb \n\n'), ['evil', 'b'], 'nothing that hides or turns a row');
  const said: string[] = [], g = { font: '', fillStyle: '', textAlign: '', textBaseline: '', fillRect() {}, measureText: (t: string) => ({ width: t.length * 12 }), fillText: (t: string) => { said.push(t); } };
  drawWork(g as unknown as CanvasRenderingContext2D, '<img src=https://elsewhere.example/x.png onerror=alert(1)>', '<b>T</b>', S, S, { bg: '#fff', ink: '#000' });
  assert.ok(said.join('').includes('onerror=alert(1)>') && said.includes('<b>T</b>'));
  drawWork(g as unknown as CanvasRenderingContext2D, '🟦'.repeat(5000) + '\n🟥', '', S, S, { bg: '#fff', ink: '#000' }); // far too much is cut, not a fault
});

test('the longest text the world lets through is laid out at once, also without one space in it', () => {
  // an act's frame holds 4,096 bytes: about 3,900 letters, or 1,300 characters of three bytes
  const kanji = Array.from({ length: 1300 }, (_, i) => String.fromCodePoint(0x4e00 + i)).join('');
  const texts = { letters: 'abcdefghij'.repeat(390), 'one letter': 'W'.repeat(3900), kanji, japanese: '池のほとり春の朝霧'.repeat(145), thai: 'กขคงจฉชซ'.repeat(162), 'letter by letter': 'a b '.repeat(975), pictures: '🟡🟣'.repeat(490) };
  for (const [name, text] of Object.entries(texts)) for (const [work, title] of [[text, ''], ['x', text]] as const) {
    let asked = 0; const t0 = performance.now();
    const t = layWork(work, title, S, S, (x, px) => { assert.ok(++asked < 100_000, `${name}: measured too often`); return measure(x, px); });
    assert.ok(performance.now() - t0 < 2000, `${name}: ${Math.round(performance.now() - t0)} ms`);
    const rows = (work === 'x' ? t.title : t.words)!.rows;
    assert.ok(rows.at(-1)!.endsWith('…'), name); assert.ok(rows.every((r) => measure(r, (work === 'x' ? t.title : t.words)!.size) <= S * 0.9 + 1), `${name}: within the canvas`);
  }
});

test('writing without spaces is broken between its characters, large; a word of letters is not', () => {
  const t = layWork('池のほとりで二羽の鷺が朝の光を待っている、霧はまだ水の上にある', '', S, S, measure).words!;
  assert.ok(t.rows.length > 1 && t.size > S / 12, `${t.size} px in ${t.rows.length} rows`);
  assert.equal(t.rows.join(''), '池のほとりで二羽の鷺が朝の光を待っている、霧はまだ水の上にある');
  assert.deepEqual(workRows('می\u200cخواهم'), ['می\u200cخواهم'], 'Persian keeps its joiner');
});

test('a work painted over lets go of its picture; a preview never takes the live one', async () => {
  const globals = globalThis as unknown as { document?: unknown }, before = globals.document;
  const g = { font: '', fillStyle: '', textAlign: '', textBaseline: '', fillRect() {}, beginPath() {}, arc() {}, fill() {}, moveTo() {}, quadraticCurveTo() {}, lineTo() {}, measureText: (t: string) => ({ width: t.length * 12 }), fillText() {} };
  globals.document = { createElement: () => ({ width: 0, height: 0, getContext: () => g }) };
  try {
    await import('../kit.mesh.ts'); await import('./sign.mesh.ts');
    const { CORE_KIT, WorldModel, applyBatch, coreRef } = await import('@souls/world-compiler'), { meshFor } = await import('../registry.ts'), { MaterialLib } = await import('../materials.ts');
    forgetAllText();
    const model = new WorldModel({ constants: { ground: 'land' }, seed: 'painted-over' }), def = model.defineDef(CORE_KIT.find((d) => d.name === 'core-easel' && d.version === 2)!, 'core', 0);
    applyBatch(model, { ops: [{ op: 'place', def: coreRef('easel', 2), name: 'easel', p: [0, 0] }] }, 'god', 1);
    const placed = [...model.entities.values()].find((e) => e.name === 'easel')!, materials = new MaterialLib(), gone: string[] = [];
    const build = (text: string, how: object = {}) => {
      const root = meshFor(def)!.build({ def, entity: { ...placed, state: { text } }, params: {}, args: def.make.kind === 'gen' ? def.make.args ?? {} : {}, baked: model.bake(def, {}, 1), model, materials, tint: (_k: string, c: string) => c, ...how } as never)!;
      const face = root.getObjectByName('sign-face') as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
      face.material.map!.addEventListener('dispose', () => gone.push(text)); return face;
    };
    build('first'); const ghost = build('ghost', { preview: true });
    assert.deepEqual(gone, []);
    build('second'); assert.deepEqual(gone, ['first']);
    ghost.geometry.dispose(); assert.deepEqual(gone, ['first', 'ghost']);
    build(''); assert.deepEqual(gone, ['first', 'ghost', 'second'], 'wiped');
    build('third'); forgetText(placed.id); assert.deepEqual(gone.slice(3), ['third'], 'its thing left the world');
    assert.equal(textHeld().faces, 0);
  } finally { globals.document = before; }
});
