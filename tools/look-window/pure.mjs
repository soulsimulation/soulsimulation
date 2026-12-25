// The parts that need no browser. Tested by pure.test.mjs.

/** The page picks its light's hour in two places, `{cut:…}),shotHour??visitorPreviewHour())`. This puts the window's own hour in front, in
 *  the released files and in the new build alike. Two places or nothing: a page that has changed is left as it is. */
const HOUR = /(\{cut:[^{}]*\}\),)([\w$]+\?\?[\w$]+\(\)\))/g;
export function withHour(js) {
  const places = js.match(HOUR)?.length ?? 0;
  return places === 2 ? { js: js.replace(HOUR, (_, before, own) => `${before}window.__tryMinute??${own}`), done: true } : { js, done: false };
}
/** The commit the served page was built from, or null. */
export const buildOf = (html) => /"build":"we-([0-9a-f]{7,40})"/.exec(html)?.[1] ?? null;
export const releaseLine = (build, known) => !build ? 'the page did not say which release it is' : known[build] ? `release ${known[build]} (${build})` : `build ${build}, newer than this window`;

/** The address of a world for one of the three pictures. `hour` only for a page that would not take the window's hour. */
export function address(world, mode, eye, at, hour = null) {
  const u = new URL(world); u.search = new URLSearchParams({ look: mode === 'before' ? 'off' : 'next', appcdn: '0', eye: eye.join(','), at: at.join(','), ...(hour === null ? {} : { hour: clock(hour) }) }); return String(u);
}
export const clock = (minute) => `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`;
/** Where the camera stands and a point it looks at, both to a tenth of a millimetre. */
export function stand(position, direction, target) {
  const far = Math.max(2, target ? Math.hypot(...position.map((v, i) => v - target[i])) : 25), r = (v) => +v.toFixed(4);
  return { eye: position.map(r), at: position.map((v, i) => r(v + direction[i] * far)) };
}
/** What Space and B do. B off the new picture shows the glow at once. */
export const next = (s, key) => key === 'Space' ? { ...s, mode: s.mode === 'before' ? 'after' : 'before' } : key === 'KeyB' ? (s.mode === 'before' ? { mode: 'after', bloom: true } : { ...s, bloom: !s.bloom }) : s;
export const reloads = (a, b) => a.mode !== b.mode;
export const title = ({ mode, bloom }) => mode === 'before' ? 'BEFORE: the world as it is live now' : `AFTER: the new look${bloom ? ', with a glow on the lamps' : ''}`;

export const HOURS = { Digit1: ['noon', 720], Digit2: ['low sun', 1030], Digit3: ['dusk', 1095], Digit4: ['night', 1350], Digit5: ["the world's own hour", null] };
export const PLACE_KEYS = ['Digit6', 'Digit7', 'Digit8', 'Digit9', 'Digit0'];
export function keyList(world) {
  const row = (k, t) => `  ${k.padEnd(9)}${t}`;
  return [row('SPACE', 'before / after, at the same place, angle and hour (the page opens again)'), row('B', `after, with or without a subtle glow on the lamps${world.glowCost ? ` (it costs ${world.glowCost} ms a frame)` : ''}`), '',
    ...Object.entries(HOURS).map(([k, [n, m]]) => row(k.slice(5), m === null ? n : `${n}, ${clock(m)}`)), '', ...world.places.map((p, i) => row(PLACE_KEYS[i].slice(5), p.name)), '',
    row('U', "the page's own buttons, shown or hidden (its sound is switched there)"),
    '  Mouse: drag turns, right drag looks, wheel zooms. W A S D walk, Q E down and up, Shift faster.', '  Cmd+Q, or closing the window, ends it.'].join('\n');
}

/** The glow for judging: only what gives light by itself, never what mirrors it. The look's own bloom also takes the sun's and the lamps'
 *  mirror images on opaque things and, by day, on panes; here those are out, and the plain bright bodies of Eden's hanging lamps are in.
 *  Changes the text of look/groups/bloom.ts while it is built; the file stays as it is. */
export function bloomOfLampsOnly(code) {
  const swap = (from, to) => { if (code.split(from).length !== 2) throw Error(`bloom.ts has changed: ${from.slice(0, 60)}`); code = code.replace(from, () => to); };
  swap('vec3 given = reflectedLight.directSpecular + totalEmissiveRadiance;', 'vec3 given = totalEmissiveRadiance;');
  swap('\t#ifdef USE_CLEARCOAT\n\tgiven += clearcoatSpecularDirect * material.clearcoat;\n\t#endif\n', '');
  swap('m.blendAlpha = 1 + k.panes;', 'm.blendAlpha = 1 + k.panes * dark;');
  // The share of bounced light is taken off the same channel first: at night a bulb's own light was less than that and said nothing.
  // A body that gives light by itself now says it in full, and by night as much as a lamp of glass.
  swap("'gl_FragColor.a += bloomLight;'", "'if ( bloomLight > 0.0 ) gl_FragColor.a = 1.0 + max( bloomLight, uBloomPlain * smoothstep( 0.0, 0.4, bloomLight ) );'");
  swap('uniform vec2 uBloomSays; float bloomLight', 'uniform vec2 uBloomSays; uniform float uBloomPlain; float bloomLight');
  swap('uniforms: { uBloomSays: says },', 'uniforms: { uBloomSays: says, uBloomPlain: plain },');
  swap('const says = {', 'const plain = { value: 0 }, says = {');
  swap("registerLookFrame({ id: 'bloom',", `const plainOnes = new WeakSet<THREE.Material>();
registerLookPatch({
  id: 'bloom-plain', order: 995, uniforms: { uBloomPlain: plain },
  applies: (m, object, record, tier) => {
    if ('isMeshBasicMaterial' in m && !m.transparent && / glow( merged)?$/.test(object?.name ?? '')) plainOnes.add(m);
    return on(record, tier) && plainOnes.has(m); // asked again after its mesh has gone
  },
  patch: (shader) => {
    if (!insertShaderText(shader, 'fragmentShader', '#include <common>', 'uniform float uBloomPlain;')) return false;
    endWith(shader, 'bloomDrawn', 'gl_FragColor.a += uBloomPlain;');
  },
});
registerLookFrame({ id: 'bloom',`);
  swap('says.value.set(k.from, k.brightest);', 'says.value.set(k.from, k.brightest); plain.value = k.lamps * dark;');
  return code;
}
/** The look's switch on an ordinary page: until now only the pages for pictures have it. */
export function withSwitch(code) {
  const from = 'if(shotMode)(window as unknown as {__soulsLookNext?:unknown}).__soulsLookNext=lookNext.probe();';
  if (code.split(from).length !== 2) throw Error('LiveWorld.tsx has changed');
  return code.replace(from, () => from.replace('if(shotMode)', ''));
}
