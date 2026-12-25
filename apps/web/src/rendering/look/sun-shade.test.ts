import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { bakedSunShadowChunk } from '../WorldLook.ts';
import { resolveLook, type LookRecord } from './record.ts';
import { plantSurface } from './plant-surface.ts';
import { sunShadePatch, sunShadeUniforms, tellSunRim } from './sun-shade.ts';

const record = (placedReads: boolean) => { const r = resolveLook('full'); return { ...r, light: { ...r.light, placedReads } } as LookRecord; };
const patched = (material: THREE.Material, placed = true) => {
  const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} }; assert.equal(sunShadePatch.patch!(shader as never, { material, record: record(placed), tier: 'full' } as never), true); return shader.fragmentShader;
};

void test('the light loop asks the cheaper way only in a surface that carries it; all others ask as before', () => {
  const chunk = bakedSunShadowChunk(THREE.ShaderChunk.lights_fragment_begin), at = chunk.indexOf('#ifdef LOOK_SUN_SHADE'), other = chunk.indexOf('#else', at);
  assert.ok(at > 0 && chunk.slice(at, other).includes('directLight.color *= ( directLight.visible && receiveShadow ) ? LOOK_SUN_SHADE : 1.0;')); assert.ok(chunk.slice(other).includes('min( getShadow( directionalShadowMap[ i ]'));
  assert.ok(!THREE.ShaderLib.standard.fragmentShader.includes('LOOK_SUN_SHADE'));
});

const reads = (text: string, name: string) => { const from = text.indexOf(`float ${name}(`); assert.ok(from >= 0, name); return text.slice(from, text.indexOf('\n}', from)); };
/** The shader's own text for one kind of read, run here: a map of light and dark texels, read as a card reads it (four texels, weighed, compared first). */
function read(name: 'sunFour' | 'sunMany', radius: number, map: (x: number, y: number) => number, at: readonly [number, number]) {
  type V = number[]; const each = (f: (a: number, b: number) => number) => (a: V | number, b: V | number): V | number => typeof a === 'number' && typeof b === 'number' ? f(a, b) : [0, 1].map((i) => f(typeof a === 'number' ? a : a[i], typeof b === 'number' ? b : b[i]));
  const card = ([x, y]: V) => { const u = x * 64 - 0.5, v = y * 64 - 0.5, i = Math.floor(u), j = Math.floor(v), f = u - i, g = v - j; return (map(i, j) * (1 - f) + map(i + 1, j) * f) * (1 - g) + (map(i, j + 1) * (1 - f) + map(i + 1, j + 1) * f) * g; };
  const ops: Record<string, (a: V | number, b: V | number) => V | number> = { '+': each((a, b) => a + b), '-': each((a, b) => a - b), '*': each((a, b) => a * b), '/': each((a, b) => a / b) }, known: Record<string, V | number> = { size: [64, 64], radius };
  const calls: Record<string, (...a: (V | number)[]) => V | number> = { floor: (a) => (a as V).map(Math.floor), max: each(Math.max), vec3: (...a) => a.flat().slice(0, 2), texture: (_map, p) => card(p as V), sunWeight: (off, r) => { const wide = Math.min(3, Math.max(1, (r as number) + 0.4)); return (off as V).map((o) => Math.max(0, 1 - o * o / (wide * wide))); } };
  const run = (text: string): V | number => {
    const parts = text.match(/[\d.]+e-\d+|[A-Za-z_]\w*(?:\.[xyz]+)?|\d+\.\d+|[-+*/(),]/g)!; let k = 0;
    const one = (): V | number => {
      const t = parts[k++]; if (t === '(') { const v = sum(); k++; return v; } if (/^\d/.test(t)) return Number(t);
      if (parts[k] === '(') { k++; const a: (V | number)[] = []; while (parts[k] !== ')') { a.push(sum()); if (parts[k] === ',') k++; } k++; return calls[t](...a); }
      const [n, of] = t.split('.'); if (n === 'map' || t === 'at.z') return 0; if (t === 'at.xy') return [...at]; const v = known[n]; assert.ok(v !== undefined, t); return of ? (v as V)['xy'.indexOf(of)] : v;
    };
    const times = () => { let v = one(); while (parts[k] === '*' || parts[k] === '/') { const o = parts[k++]; v = ops[o](v, one()); } return v; };
    const sum = (): V | number => { let v = times(); while (parts[k] === '+' || parts[k] === '-') { const o = parts[k++]; v = ops[o](v, times()); } return v; };
    return sum();
  };
  const body = reads(patched(new THREE.MeshStandardMaterial()), name).split('return 1.0;')[1]; let depth = 0;
  for (const line of body.split(';').map((l) => l.trim()).filter(Boolean)) {
    if (line.startsWith('return ')) return run(line.slice(7)) as number;
    let from = 5; for (let i = 5; i <= line.length; i++) { if (line[i] === '(') depth++; if (line[i] === ')') depth--; if (i === line.length || (line[i] === ',' && !depth)) { const [n, v] = line.slice(from, i).split(' = '); known[n.trim()] = run(v); from = i + 1; } }
  }
  throw Error('it returns nothing');
}

void test('the reads are placed and weighed by the texels: each says exactly the weighed mean of the texels it covers, wherever it is asked', () => {
  const spots = (x: number, y: number) => (x * 7 + y * 13 + x * y) % 3 ? 1 : 0;
  for (const [name, half, radius] of [['sunFour', 2, 2.6], ['sunMany', 3, 2.6], ['sunMany', 3, 9], ['sunMany', 1.65, 1.25]] as const) for (let k = 0; k < 40; k++) {
    const x = 20 + 0.377 * k, y = 41 - 0.291 * k; let sum = 0, all = 0;
    for (let i = Math.floor(x) - 4; i <= x + 4; i++) for (let j = Math.floor(y) - 4; j <= y + 4; j++) { const w = Math.max(0, 1 - ((i + 0.5 - x) / half) ** 2) * Math.max(0, 1 - ((j + 0.5 - y) / half) ** 2); sum += w * spots(i, j); all += w; }
    assert.ok(Math.abs(read(name, radius, spots, [x / 64, y / 64]) - sum / all) < 1e-6, `${name} ${radius} ${k}`);
  }
});

void test('nine reads near by and four farther off, always the same ones, without grain', () => {
  const text = patched(new THREE.MeshStandardMaterial()), count = (name: string) => reads(text, name).split('texture( map').length - 1; assert.match(text, /#define LOOK_SUN_SHADE lookSunShade\(\)/);
  assert.equal(count('sunMany'), 9); assert.equal(count('sunFour'), 4); const own = text.slice(text.indexOf('#define LOOK_SUN_SHADE'), text.indexOf('float lookSunShade()')); assert.ok(!/getShadow|interleaved|gl_FragCoord/.test(own));
});

void test('near by as the page reads it, far off by four reads that are always the same, each in a place of its own seen from either side', () => {
  assert.notEqual(sunShadePatch.variant!(record(true)), sunShadePatch.variant!(record(false)), 'light.placedReads off: a program of its own');
  const text = patched(new THREE.MeshStandardMaterial(), false); assert.match(text, /#define LOOK_SUN_SHADE lookSunShade\(\)/); assert.match(text, /#define sunMany\([^\n]*getShadow\( map,/); assert.match(text, /if \( far < 1\.0 \)[^;]*sunMany\( map,/);
  const four = text.slice(text.indexOf('float sunFour('), text.indexOf('float sunRead(')); assert.equal(four.split('texture( map').length - 1, 4); assert.ok(!/interleaved|gl_FragCoord/.test(four), 'no grain');
  const [x, y] = /radius \* vec2\( ([\d.]+), ([\d.]+) \)/.exec(four)!.slice(1).map(Number); assert.ok(x > 0 && y > x, 'turned');
});

void test('only where one map holds the whole space, on a computer', () => {
  const record = resolveLook('full'), box = [-1, -1, -1, 1, 1, 1] as never, asks = (whole: boolean, b: unknown, tier: 'full' | 'phone', m: THREE.Material = new THREE.MeshStandardMaterial()) =>
    sunShadePatch.applies(m, null, { ...record, light: { ...record.light, wholeShadows: whole }, subjects: { ...record.subjects, box: b } } as never, tier);
  assert.equal(asks(true, box, 'full'), true); assert.equal(asks(false, box, 'full'), false); assert.equal(asks(true, null, 'full'), false); assert.equal(asks(true, box, 'phone'), false);
  assert.equal(asks(true, box, 'full', new THREE.MeshBasicMaterial()), false);
});

void test('what the page\'s own square holds fades over its last five metres, however large it is, and is asked for no more often', () => {
  const text = patched(new THREE.MeshStandardMaterial()), all = text.slice(text.indexOf('float lookSunShade()')); assert.match(all, /smoothstep\( 0\.0, max\( uSunRim/); assert.equal(all.split('sunRead(').length - 1, 1); assert.ok(!/uSunRim/.test(text.slice(text.indexOf('float lookSunStill()'), text.indexOf('float lookSunShade()'))), 'the whole space\'s map has no rim');
  const { shadow } = new THREE.DirectionalLight(); for (const half of [24, 160]) { shadow.camera.left = -half; shadow.camera.right = half; tellSunRim(shadow); assert.ok(Math.abs(sunShadeUniforms.uSunRim.value * 2 * half - 5) < 1e-9); }
  tellSunRim(undefined); assert.equal(sunShadeUniforms.uSunRim.value, 0);
});

void test('the map of what moves is asked with four reads at any distance, so that a small body keeps its outline', () => {
  const own = (placed: boolean) => { const t = patched(new THREE.MeshStandardMaterial(), placed); return t.slice(t.indexOf('float lookSunShade()')); };
  assert.match(own(true), /sunRead\( directionalShadowMap\[ 0 \],[^;]*vDirectionalShadowCoord\[ 0 \], 1\.0 \)/); assert.match(own(false), /sunRead\( directionalShadowMap\[ 0 \],[^;]*sunFar\(\) \)/);
});

/** three's step for the places (shadowmap_vertex), then the patch's own text after it, run here for one point and one map: how deep in the map that point asks, against how deep it lies itself. */
const asksAt = (vertexShader: string, normal: THREE.Vector3, sun: THREE.Vector3, off: number) => {
  const camera = new THREE.OrthographicCamera(-50, 50, 50, -50, 1, 200); camera.position.copy(sun).multiplyScalar(100); camera.lookAt(0, 0, 0); camera.updateMatrixWorld(true);
  const m = new THREE.Matrix4().set(0.5, 0, 0, 0.5, 0, 0.5, 0, 0.5, 0, 0, 0.5, 0.5, 0, 0, 0, 1).multiply(camera.projectionMatrix).multiply(camera.matrixWorldInverse), e = m.elements, at = new THREE.Vector3(3, 2, 1);
  const own = vertexShader.slice(vertexShader.indexOf('#define SUNNY_SIDE( i )')).split('\n')[0], row = [...own.matchAll(/directionalShadowMatrix\[ i \]\[ (\d) \]\[ (\d) \]/g)].map(([, c, r]) => e[Number(c) * 4 + Number(r)]); assert.equal(row.length, 3);
  const [, over, times] = /> ([\d.]+) \) vDirectionalShadowCoord\[ i \] -= ([\d.]+) \*/.exec(own)!.map(Number), turns = normal.dot(new THREE.Vector3(...row)) > over;
  const place = at.clone().addScaledVector(normal, off); if (turns) place.addScaledVector(normal, -times * off); return { turns, nearer: at.clone().applyMatrix4(m).z - place.applyMatrix4(m).z };
};
void test('a thing of one skin asks from the side the sun is on, whichever side of it was made the outer one', () => {
  const shader = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} }; assert.equal(sunShadePatch.patch!(shader as never, { material: new THREE.MeshStandardMaterial(), record: record(true), tier: 'full' } as never), true);
  const sun = new THREE.Vector3(-0.86, 0.32, -0.39).normalize(), text = shader.vertexShader;
  for (const n of [sun, new THREE.Vector3(0, 1, 0), new THREE.Vector3(1, 0, 0), new THREE.Vector3(0.3, -0.5, 0.8).normalize()]) for (const side of [1, -1]) {
    const normal = n.clone().multiplyScalar(side), { turns, nearer } = asksAt(text, normal, sun, 0.1); assert.equal(turns, normal.dot(sun) < 0); assert.ok(Math.abs(nearer * 199 - 0.1 * Math.abs(normal.dot(sun))) < 1e-6, `${nearer * 199}`);
  }
  const at = text.indexOf('SUNNY_SIDE( 0 )'); assert.ok(at > text.indexOf('#include <shadowmap_vertex>'), 'after three has worked the places out');
  const own = text.slice(text.lastIndexOf('#if', at), at); assert.match(own, /defined\( DOUBLE_SIDED \)/, 'a closed body keeps its own'); assert.match(own, /NUM_DIR_LIGHT_SHADOWS == 2/);
  // what the text names is there: three's own names in three's own step
  const chunk = THREE.ShaderChunk.shadowmap_vertex; for (const name of ['vec3 shadowWorldNormal', 'shadowNormalBias', 'vDirectionalShadowCoord[ i ] = directionalShadowMatrix[ i ] * shadowWorldPosition']) assert.ok(chunk.includes(name), name);
});
void test('the side of a wall of one skin that is turned from the sun gets none of it, however its relief is bent; what lets light through keeps it', () => {
  const text = patched(new THREE.MeshStandardMaterial()), at = text.indexOf('#if defined( DOUBLE_SIDED ) && ! defined( LOOK_LIT_THROUGH )'); assert.ok(at > text.indexOf('float lookSunShade()'));
  const [one, other] = text.slice(at, text.indexOf('#endif', at)).split('#else'); assert.match(one, /#define LOOK_SUN_SHADE lookSunSeen\( dot\( nonPerturbedNormal, directLight\.direction \) \)/); assert.match(other, /#define LOOK_SUN_SHADE lookSunShade\(\)/);
  const [, from, a, b] = /side > (- [\d.]+) \? smoothstep\( (- [\d.]+), ([\d.]+), side \)/.exec(one)!.map((v) => Number(v.replace(' ', ''))), seen = (side: number) => side > from ? THREE.MathUtils.smoothstep(side, a, b) : 0;
  assert.equal(seen(-0.41), 0); assert.equal(seen(-0.21), 0); assert.ok(seen(-0.1) > 0.4 && seen(-0.1) < 0.6); for (const side of [0, 0.05, 1]) assert.equal(seen(side), 1, 'a side turned to the sun keeps all of it');
  // what the text names is there where the page's lights chunk uses it, and grown leaves say that light comes through them before it is read
  const { fragmentShader } = THREE.ShaderLib.standard; assert.ok(THREE.ShaderChunk.normal_fragment_begin.includes('vec3 nonPerturbedNormal')); for (const lib of ['standard', 'lambert', 'phong', 'toon'] as const) { const f = THREE.ShaderLib[lib].fragmentShader; assert.ok(f.indexOf('#include <normal_fragment_begin>') > 0 && f.indexOf('#include <normal_fragment_begin>') < f.indexOf('#include <lights_fragment_begin>'), lib); }
  const plant = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader, uniforms: {} }; assert.equal(plantSurface.patch!(plant as never, { material: new THREE.MeshStandardMaterial(), record: record(true), tier: 'full' } as never), true); assert.ok(plant.fragmentShader.includes('#define LOOK_LIT_THROUGH'));
  assert.ok(fragmentShader.indexOf('#include <lights_physical_pars_fragment>') < fragmentShader.indexOf('#include <shadowmap_pars_fragment>'));
});
